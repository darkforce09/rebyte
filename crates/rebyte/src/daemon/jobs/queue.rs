//! Job submission, active counts, idle detection, and bounded status summaries.

use std::sync::{Arc, Mutex};

use rebyte_core::daemon_ipc::{JobSummary, ServerMsg};
use rebyte_core::db_access as store;
use rebyte_storage::{JobState, NewJob};
use serde_json::Value;
use tokio::sync::broadcast;

use super::{InFlightJob, JOB_EVENT_CAPACITY, JobManager, JobPhase, extra_worktree_for_job};
use crate::Error;
use crate::daemon::job_kinds::is_fast_or_readonly_kind;

const RECENT_TERMINAL_SUMMARY_LIMIT: usize = 20;

impl JobManager {
    /// Enqueues a new persistent job (`state = 'queued'`) and returns `(job_id, rx)` for
    /// streaming `JobState` / `Log` / `Progress` / `JobFinished` events.
    pub fn submit_job(
        &self,
        worktree: &str,
        kind: &str,
        params: Value,
    ) -> Result<(i64, broadcast::Receiver<ServerMsg>), Error> {
        if self.is_shutting_down() {
            return Err(Error::Service(
                "`rebyte daemon` is shutting down; retry once it restarts".to_string(),
            ));
        }
        let checkout = self.register_session(worktree)?;
        let heavy = !is_fast_or_readonly_kind(kind, &params);
        let extra_worktree = extra_worktree_for_job(kind, &params);
        let params_json = serde_json::to_string(&params)?;
        let wt_db = worktree.to_string();
        let wt_mem = worktree.to_string();
        let checkout_str = checkout.to_string_lossy().into_owned();
        let kind_str = kind.to_string();
        let now = store::unix_now();

        let table_arc = Arc::clone(&self.table);
        let registered_id: Arc<Mutex<Option<i64>>> = Arc::new(Mutex::new(None));
        let registered_id_tx = Arc::clone(&registered_id);

        // Register into `table.in_flight` while the `INSERT` is still uncommitted inside
        // `BEGIN IMMEDIATE` so neither the dispatcher nor shutdown can observe or finish the
        // row before the caller's broadcast receiver is subscribed.
        let write_res = self.writer.write_tx(move |db| {
            {
                let table = table_arc.lock().unwrap_or_else(|err| err.into_inner());
                if table.shutting_down {
                    return Ok(None);
                }
            }
            let job_id = db.jobs().insert(&NewJob {
                worktree: wt_db,
                checkout_path: checkout_str,
                kind: kind_str,
                state: JobState::Queued,
                params_json,
                created_at: now,
                app_pid: None,
            })?;
            let rx = {
                let mut table = table_arc.lock().unwrap_or_else(|err| err.into_inner());
                if table.shutting_down {
                    return Err(rebyte_storage::Error::InvalidArgument(
                        "daemon shutting down".to_string(),
                    ));
                }
                let entry = table.in_flight.entry(job_id).or_insert_with(|| {
                    let (tx, _) = broadcast::channel(JOB_EVENT_CAPACITY);
                    InFlightJob {
                        worktree: wt_mem,
                        extra_worktree,
                        heavy,
                        phase: JobPhase::Queued,
                        tx,
                    }
                });
                entry.tx.subscribe()
            };
            *registered_id_tx
                .lock()
                .unwrap_or_else(|err| err.into_inner()) = Some(job_id);
            Ok(Some((job_id, rx)))
        });

        let (job_id, rx) = match write_res {
            Ok(Some(pair)) => pair,
            Ok(None) => {
                return Err(Error::Service(
                    "`rebyte daemon` is shutting down; retry once it restarts".to_string(),
                ));
            }
            Err(err) => {
                let id_opt = *registered_id.lock().unwrap_or_else(|err| err.into_inner());
                if let Some(id) = id_opt {
                    let mut table = self.table.lock().unwrap_or_else(|err| err.into_inner());
                    if matches!(
                        table.in_flight.get(&id).map(|e| &e.phase),
                        Some(JobPhase::Queued)
                    ) {
                        table.in_flight.remove(&id);
                    }
                }
                if self.is_shutting_down() {
                    return Err(Error::Service(
                        "`rebyte daemon` is shutting down; retry once it restarts".to_string(),
                    ));
                }
                return Err(err.into());
            }
        };

        self.dispatch_notify.notify_one();
        self.notify_status();
        Ok((job_id, rx))
    }

    /// Counts `(running, queued, paused)` jobs currently in `rebyte.db` via read-only `idx_jobs_active`.
    pub fn job_counts(&self) -> (usize, usize, usize) {
        match self.read_db(|db| db.jobs().count_active()) {
            Ok(counts) => (counts.running, counts.queued, counts.paused),
            Err(_) => (0, 0, 0),
        }
    }

    /// Returns `true` if zero `running` and zero `queued` jobs exist (`paused` does not block idle).
    pub fn is_idle(&self) -> bool {
        let (running, queued, _) = self.job_counts();
        running == 0 && queued == 0
    }

    /// Builds bounded job summaries for `status_event` broadcasts (all active + up to 20 recent terminal).
    pub fn job_summaries(&self, filter_worktree: Option<&str>) -> Vec<JobSummary> {
        let Ok(rows) = self.read_db(|db| {
            db.jobs()
                .list_active_and_recent(filter_worktree, RECENT_TERMINAL_SUMMARY_LIMIT)
        }) else {
            return Vec::new();
        };
        rows.into_iter()
            .map(|r| JobSummary {
                id: r.id,
                worktree: r.worktree,
                kind: r.kind,
                state: r.state,
                created_at: r.created_at,
                started_at: r.started_at,
                finished_at: r.finished_at,
                summary: r.summary,
                error_text: r.error_text,
            })
            .collect()
    }
}
