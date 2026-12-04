//! Persistent SQLite-backed job queue, startup recovery, session tracking, and fair dispatch.

mod control;
mod crash_recovery;
mod dispatch;
mod git_head;
mod queue;
mod sessions;
mod worker;

#[cfg(test)]
mod tests;

pub use git_head::read_git_head_summary;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use rebyte_core::daemon_ipc::{ControlAction, ControlSpeed, ServerMsg};
use rebyte_core::job_context::JobHandle;
use rebyte_storage::{Database, WriterHandle};
use serde_json::Value;
use tokio::sync::{Notify, broadcast};

use crate::Error;
use crate::runtime::slot_scheduler::Scheduler;

/// Capacity of a job's broadcast event channel: how many events may wait for the slowest
/// receiver before the forwarder holds the next one back.
pub(super) const JOB_EVENT_CAPACITY: usize = 512;

/// Explicit lifecycle phase for an in-memory tracked job inside [`JobStateTable`].
pub(super) enum JobPhase {
    /// Queued in SQLite and awaiting reservation by the dispatcher.
    Queued,
    /// Reserved by the dispatcher; worker thread has not yet published its [`JobHandle`].
    Launching {
        pending_stop: Option<(ControlAction, ControlSpeed, String)>,
    },
    /// Executing on its OS worker thread with an active [`JobHandle`].
    Running { handle: JobHandle },
}

impl JobPhase {
    /// Returns `true` when this job currently holds a launching or running worker slot.
    pub(super) fn is_worker_active(&self) -> bool {
        matches!(self, Self::Launching { .. } | Self::Running { .. })
    }
}

/// Active in-memory tracking for a job currently queued, launching, or executing.
pub(super) struct InFlightJob {
    pub(super) worktree: String,
    pub(super) extra_worktree: Option<String>,
    pub(super) heavy: bool,
    pub(super) phase: JobPhase,
    pub(super) tx: broadcast::Sender<ServerMsg>,
}

pub(super) struct JobStateTable {
    pub(super) in_flight: HashMap<i64, InFlightJob>,
    /// Round-robin cursor over worktree names when picking the next queued heavy job.
    pub(super) rr_cursor: usize,
    pub(super) shutting_down: bool,
    pub(super) shutdown_speed: Option<ControlSpeed>,
}

enum RoDbState {
    Unopened,
    Open(Database),
    Closed,
}

/// Escalates a pending stop recorded during `JobPhase::Launching` (`Now` over `Graceful`,
/// `Cancel` over `Pause`) so stronger controls are never downgraded.
pub(super) fn escalate_pending_stop(
    existing: Option<(ControlAction, ControlSpeed, String)>,
    action: ControlAction,
    speed: ControlSpeed,
    reason: String,
) -> (ControlAction, ControlSpeed, String) {
    let Some((old_action, old_speed, old_reason)) = existing else {
        return (action, speed, reason);
    };
    let next_action = if old_action == ControlAction::Cancel || action == ControlAction::Cancel {
        ControlAction::Cancel
    } else {
        ControlAction::Pause
    };
    let next_speed = if old_speed == ControlSpeed::Now || speed == ControlSpeed::Now {
        ControlSpeed::Now
    } else {
        ControlSpeed::Graceful
    };
    let next_reason = if next_action == action && (next_speed == speed || old_action != action) {
        reason
    } else {
        old_reason
    };
    (next_action, next_speed, next_reason)
}

/// Extracts an auxiliary worktree locked by a job (e.g., `target_worktree` for `worktree_remove`).
pub(super) fn extra_worktree_for_job(kind: &str, params: &Value) -> Option<String> {
    if kind == "worktree_remove" {
        params
            .get("target_worktree")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    } else {
        None
    }
}

/// Manages persistent `jobs`, fair session dispatch, streaming channels, and 3x2 controls.
pub struct JobManager {
    main_checkout: PathBuf,
    db_path: PathBuf,
    writer: WriterHandle,
    ro_db: Mutex<RoDbState>,
    scheduler: Arc<Scheduler>,
    app_pid: u32,
    table: Arc<Mutex<JobStateTable>>,
    dispatch_notify: Notify,
    status_gen: Arc<AtomicU64>,
    status_notify: Arc<Notify>,
}

impl JobManager {
    /// Creates a new job manager bound to the main checkout, database paths/writer, scheduler,
    /// and generation-tracked status notification pair.
    pub fn new(
        main_checkout: PathBuf,
        db_path: PathBuf,
        writer: WriterHandle,
        scheduler: Arc<Scheduler>,
        status_gen: Arc<AtomicU64>,
        status_notify: Arc<Notify>,
    ) -> Self {
        Self {
            main_checkout,
            db_path,
            writer,
            ro_db: Mutex::new(RoDbState::Unopened),
            scheduler,
            app_pid: std::process::id(),
            table: Arc::new(Mutex::new(JobStateTable {
                in_flight: HashMap::new(),
                rr_cursor: 0,
                shutting_down: false,
                shutdown_speed: None,
            })),
            dispatch_notify: Notify::new(),
            status_gen,
            status_notify,
        }
    }

    /// Returns the OS process ID of the running daemon.
    pub fn app_pid(&self) -> u32 {
        self.app_pid
    }

    /// Returns the shared process-wide resource scheduler.
    pub fn scheduler(&self) -> &Arc<Scheduler> {
        &self.scheduler
    }

    /// Returns the SQLite writer handle used for persistent job and worktree updates.
    pub fn writer(&self) -> &WriterHandle {
        &self.writer
    }

    /// Drops the lazily opened read-only SQLite connection and blocks further RO opens so
    /// `PRAGMA wal_checkpoint(TRUNCATE)` completes with `busy == 0` during teardown.
    pub fn close_ro_db(&self) {
        let mut guard = self.ro_db.lock().unwrap_or_else(|err| err.into_inner());
        *guard = RoDbState::Closed;
    }

    /// Returns `true` if any worker thread is currently launching or running in memory.
    pub fn has_running_workers(&self) -> bool {
        let table = self.table.lock().unwrap_or_else(|err| err.into_inner());
        table
            .in_flight
            .values()
            .any(|entry| entry.phase.is_worker_active())
    }

    /// Returns `true` once daemon shutdown has been initiated.
    pub fn is_shutting_down(&self) -> bool {
        let table = self.table.lock().unwrap_or_else(|err| err.into_inner());
        table.shutting_down
    }

    /// Atomically verifies that the daemon has zero queued/launching/running jobs and, if idle,
    /// latches `shutting_down = true` so no concurrent `SubmitJob` can sneak in before restart.
    pub fn try_begin_idle_shutdown(&self) -> bool {
        {
            let table = self.table.lock().unwrap_or_else(|err| err.into_inner());
            if table.shutting_down {
                return true;
            }
            if !table.in_flight.is_empty() {
                return false;
            }
        }
        let Ok(counts) = self.read_db(|db| db.jobs().count_active()) else {
            return false;
        };
        if counts.running > 0 || counts.queued > 0 {
            return false;
        }
        let mut table = self.table.lock().unwrap_or_else(|err| err.into_inner());
        if table.shutting_down {
            return true;
        }
        if !table.in_flight.is_empty() {
            return false;
        }
        table.shutting_down = true;
        table.shutdown_speed = Some(ControlSpeed::Graceful);
        true
    }

    pub(super) fn notify_status(&self) {
        self.status_gen.fetch_add(1, Ordering::Release);
        self.status_notify.notify_one();
    }

    pub(super) fn read_db<T>(
        &self,
        f: impl FnOnce(&Database) -> rebyte_storage::Result<T>,
    ) -> Result<T, Error> {
        let mut guard = self.ro_db.lock().unwrap_or_else(|err| err.into_inner());
        if matches!(*guard, RoDbState::Closed) {
            return Err(Error::Service(
                "read-only database closed for shutdown".to_string(),
            ));
        }
        if matches!(*guard, RoDbState::Unopened) {
            let db = Database::open_ro(&self.db_path)?;
            *guard = RoDbState::Open(db);
        }
        match &*guard {
            RoDbState::Open(db) => f(db).map_err(Error::from),
            _ => Err(Error::Service("read-only database unavailable".to_string())),
        }
    }

    pub(super) fn remove_in_flight(&self, job_id: i64) -> Option<InFlightJob> {
        let mut table = self.table.lock().unwrap_or_else(|err| err.into_inner());
        table.in_flight.remove(&job_id)
    }

    pub(super) fn remove_launching_reservation(&self, job_id: i64) {
        let mut table = self.table.lock().unwrap_or_else(|err| err.into_inner());
        if matches!(
            table.in_flight.get(&job_id).map(|e| &e.phase),
            Some(JobPhase::Launching { .. })
        ) {
            table.in_flight.remove(&job_id);
        }
    }

    pub(super) fn emit_and_remove_in_flight(&self, job_id: i64, msg: ServerMsg) {
        if let Some(entry) = self.remove_in_flight(job_id) {
            let _ = entry.tx.send(msg);
        }
    }
}
