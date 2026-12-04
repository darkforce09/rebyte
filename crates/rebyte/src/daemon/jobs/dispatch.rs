//! Background fair round-robin dispatcher loop for queued jobs.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use rebyte_storage::{JobRecord, JobState};
use serde_json::Value;
use tokio::sync::broadcast;

use super::{InFlightJob, JOB_EVENT_CAPACITY, JobManager, JobPhase, extra_worktree_for_job};
use crate::daemon::job_kinds::is_fast_or_readonly_kind;

impl JobManager {
    /// Background Tokio loop dispatching queued jobs fairly across worktree sessions.
    pub async fn run_dispatcher(self: Arc<Self>) {
        let rt_handle = tokio::runtime::Handle::current();
        let mut last_pool_prune = std::time::Instant::now();
        loop {
            if self.is_shutting_down() {
                return;
            }
            let mgr = Arc::clone(&self);
            let handle = rt_handle.clone();
            let _ = tokio::task::spawn_blocking(move || {
                mgr.dispatch_ready_jobs(&handle);
            })
            .await;
            if last_pool_prune.elapsed() >= std::time::Duration::from_secs(15) {
                last_pool_prune = std::time::Instant::now();
                let _ = tokio::task::spawn_blocking(|| {
                    crate::engines::llm::providers::prune_idle_child_pools();
                })
                .await;
            }
            if self.is_shutting_down() {
                return;
            }
            tokio::select! {
                _ = self.dispatch_notify.notified() => {}
                _ = tokio::time::sleep(std::time::Duration::from_millis(500)) => {}
            }
        }
    }

    pub(super) fn dispatch_ready_jobs(self: &Arc<Self>, rt_handle: &tokio::runtime::Handle) {
        let queued = match self.read_db(|db| db.jobs().list(None, Some(JobState::Queued))) {
            Ok(rows) => rows,
            Err(_) => return,
        };
        if queued.is_empty() {
            return;
        }

        let mut to_launch: Vec<(JobRecord, bool, Option<String>)> = Vec::new();
        {
            let mut table = self.table.lock().unwrap_or_else(|err| err.into_inner());
            if table.shutting_down {
                return;
            }
            let mut busy_heavy_worktrees: HashSet<String> = HashSet::new();
            let mut already_active_ids: BTreeSet<i64> = BTreeSet::new();
            for (&id, entry) in &table.in_flight {
                if entry.phase.is_worker_active() {
                    already_active_ids.insert(id);
                    if entry.heavy {
                        busy_heavy_worktrees.insert(entry.worktree.clone());
                        if let Some(ref extra) = entry.extra_worktree {
                            busy_heavy_worktrees.insert(extra.clone());
                        }
                    }
                }
            }

            // 1. Launch all strictly read-only queued jobs immediately.
            let mut heavy_by_wt: BTreeMap<String, Vec<(JobRecord, Option<String>)>> =
                BTreeMap::new();
            for job in queued {
                if already_active_ids.contains(&job.id) {
                    continue;
                }
                let params: Value = serde_json::from_str(&job.params_json).unwrap_or(Value::Null);
                if is_fast_or_readonly_kind(&job.kind, &params) {
                    to_launch.push((job, false, None));
                } else {
                    let extra = extra_worktree_for_job(&job.kind, &params);
                    heavy_by_wt
                        .entry(job.worktree.clone())
                        .or_default()
                        .push((job, extra));
                }
            }

            // 2. Fair round-robin pick across worktrees with no active heavy job (reserving both
            // `job.worktree` and any `extra_worktree` such as `worktree_remove`'s target).
            let worktrees: Vec<String> = heavy_by_wt.keys().cloned().collect();
            if !worktrees.is_empty() {
                let n = worktrees.len();
                let start = table.rr_cursor % n;
                for offset in 0..n {
                    let wt = &worktrees[(start + offset) % n];
                    if busy_heavy_worktrees.contains(wt) {
                        continue;
                    }
                    if let Some(list) = heavy_by_wt.get_mut(wt)
                        && !list.is_empty()
                    {
                        let extra_busy = list[0]
                            .1
                            .as_ref()
                            .is_some_and(|target| busy_heavy_worktrees.contains(target));
                        if extra_busy {
                            continue;
                        }
                        let (job, extra) = list.remove(0);
                        busy_heavy_worktrees.insert(wt.clone());
                        if let Some(ref target) = extra {
                            busy_heavy_worktrees.insert(target.clone());
                        }
                        to_launch.push((job, true, extra));
                        table.rr_cursor = (start + offset + 1) % n;
                    }
                }
            }

            // 3. Reserve every chosen job in `JobPhase::Launching` BEFORE dropping the lock so
            // concurrent dispatch ticks cannot double-launch and `apply_control` sees `Launching`.
            for (job, heavy, extra_wt) in &to_launch {
                let entry = table.in_flight.entry(job.id).or_insert_with(|| {
                    let (tx, _) = broadcast::channel(JOB_EVENT_CAPACITY);
                    InFlightJob {
                        worktree: job.worktree.clone(),
                        extra_worktree: extra_wt.clone(),
                        heavy: *heavy,
                        phase: JobPhase::Queued,
                        tx,
                    }
                });
                entry.worktree = job.worktree.clone();
                entry.extra_worktree = extra_wt.clone();
                entry.heavy = *heavy;
                entry.phase = JobPhase::Launching { pending_stop: None };
            }
        }

        for (job, heavy, extra_wt) in to_launch {
            self.spawn_job_worker(job, heavy, extra_wt, rt_handle);
        }
    }
}
