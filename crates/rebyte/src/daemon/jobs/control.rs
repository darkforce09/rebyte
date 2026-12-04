//! Job cancellation, pause, resume, and daemon shutdown propagation.

use std::collections::HashSet;

use rebyte_core::daemon_ipc::{ControlAction, ControlScope, ControlSpeed, ServerMsg};
use rebyte_core::db_access as store;
use rebyte_core::job_context::JobHandle;
use rebyte_core::workspace::resolve_worktree_checkout;
use rebyte_storage::{JobRecord, JobState};

use super::{JobManager, JobPhase, escalate_pending_stop};
use crate::Error;

impl JobManager {
    /// Applies 3-scope (`Job`, `Worktree`, `All`) x 2-speed (`Graceful`, `Now`) job control.
    pub fn apply_control(
        &self,
        action: ControlAction,
        scope: &ControlScope,
        speed: ControlSpeed,
    ) -> Result<Vec<i64>, Error> {
        let active = self.read_db(|db| db.jobs().list_active())?;
        let matches_scope = |job: &JobRecord| -> bool {
            match scope {
                ControlScope::Job { id } => job.id == *id,
                ControlScope::Worktree { worktree } => job.worktree == *worktree,
                ControlScope::All => true,
            }
        };

        let mut affected = Vec::new();
        let mut handles_to_stop: Vec<JobHandle> = Vec::new();
        let now = store::unix_now();
        let reason = match (action, speed) {
            (ControlAction::Cancel, ControlSpeed::Graceful) => "cancelled gracefully".to_string(),
            (ControlAction::Cancel, ControlSpeed::Now) => "cancelled immediately".to_string(),
            (ControlAction::Pause, ControlSpeed::Graceful) => "paused gracefully".to_string(),
            (ControlAction::Pause, ControlSpeed::Now) => "paused immediately".to_string(),
            (ControlAction::Resume, _) => String::new(),
        };

        for job in active.into_iter().filter(matches_scope) {
            match action {
                ControlAction::Cancel => match job.state {
                    JobState::Paused => {
                        let id = job.id;
                        let r = reason.clone();
                        if self.writer.write(move |db| {
                            db.jobs().transition_from(
                                id,
                                JobState::Paused,
                                JobState::Cancelled,
                                None,
                                Some(now),
                                None,
                                Some(130),
                                Some(&r),
                                Some(&r),
                            )
                        })? {
                            self.emit_and_remove_in_flight(
                                id,
                                ServerMsg::JobFinished {
                                    job_id: id,
                                    state: JobState::Cancelled,
                                    exit_code: 130,
                                    summary: reason.clone(),
                                    error_text: reason.clone(),
                                },
                            );
                            affected.push(id);
                        }
                    }
                    JobState::Queued | JobState::Running => {
                        self.apply_stop_to_queued_or_running(
                            job.id,
                            job.state,
                            action,
                            speed,
                            now,
                            &reason,
                            &mut affected,
                            &mut handles_to_stop,
                        )?;
                    }
                    _ => {}
                },
                ControlAction::Pause => match job.state {
                    JobState::Queued | JobState::Running => {
                        self.apply_stop_to_queued_or_running(
                            job.id,
                            job.state,
                            action,
                            speed,
                            now,
                            &reason,
                            &mut affected,
                            &mut handles_to_stop,
                        )?;
                    }
                    _ => {}
                },
                ControlAction::Resume => {
                    if job.state == JobState::Paused {
                        let id = job.id;
                        if self
                            .writer
                            .write(move |db| db.jobs().reset_for_resume(id))?
                        {
                            affected.push(id);
                        }
                    }
                }
            }
        }

        // Invoke `request_stop` strictly after dropping `table.lock()` (`Now` calls `kill_pgids`).
        for handle in handles_to_stop {
            handle.request_stop(action, speed, reason.clone());
        }

        if action == ControlAction::Resume && !affected.is_empty() {
            self.dispatch_notify.notify_one();
        }
        if speed == ControlSpeed::Now {
            self.scheduler.wake_all();
            crate::engines::llm::providers::drain_child_pools();
        }
        self.notify_status();
        Ok(affected)
    }

    /// Resumes paused job `id` after setting its worker count and ladder where given.
    pub fn resume_job(
        &self,
        id: i64,
        jobs: Option<usize>,
        ladder: Option<&str>,
    ) -> Result<Vec<i64>, Error> {
        let Some(job) = self.read_db(|db| db.jobs().get(id))? else {
            return Err(Error::Service(format!("no job #{id}")));
        };
        if job.state != JobState::Paused {
            return Err(Error::Service(format!(
                "job #{id} is {}, not paused",
                job.state.as_str()
            )));
        }
        if jobs.is_some() || ladder.is_some() {
            let params: serde_json::Value = serde_json::from_str(&job.params_json)?;
            // Ladders resolve against the job's checkout, as when the job runs.
            let checkout = resolve_worktree_checkout(&self.main_checkout, &job.worktree)?;
            let handle = JobHandle::new(id, job.worktree.clone(), checkout, None);
            let changed = rebyte_core::job_context::with_job(handle, || {
                crate::daemon::job_kinds::changed_params(&job.kind, &params, jobs, ladder)
            })?;
            let text = changed.to_string();
            if !self
                .writer
                .write(move |db| db.jobs().set_paused_params(id, &text))?
            {
                return Err(Error::Service(format!("job #{id} is no longer paused")));
            }
        }
        self.apply_control(
            ControlAction::Resume,
            &ControlScope::Job { id },
            ControlSpeed::Graceful,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_stop_to_queued_or_running(
        &self,
        id: i64,
        db_state: JobState,
        action: ControlAction,
        speed: ControlSpeed,
        now: i64,
        reason: &str,
        affected: &mut Vec<i64>,
        handles_to_stop: &mut Vec<JobHandle>,
    ) -> Result<(), Error> {
        let should_try_sql = {
            let mut table = self.table.lock().unwrap_or_else(|err| err.into_inner());
            match table.in_flight.get_mut(&id).map(|e| &mut e.phase) {
                Some(JobPhase::Running { handle }) => {
                    handles_to_stop.push(handle.clone());
                    affected.push(id);
                    false
                }
                Some(JobPhase::Launching { pending_stop }) => {
                    *pending_stop = Some(escalate_pending_stop(
                        pending_stop.take(),
                        action,
                        speed,
                        reason.to_string(),
                    ));
                    affected.push(id);
                    false
                }
                Some(JobPhase::Queued) | None => db_state == JobState::Queued,
            }
        };

        if !should_try_sql {
            return Ok(());
        }

        let (target_state, finished_at, exit_col, client_exit_code) = match action {
            ControlAction::Cancel => (JobState::Cancelled, Some(now), Some(130i64), 130i32),
            ControlAction::Pause => (JobState::Paused, None, None, 0i32),
            ControlAction::Resume => return Ok(()),
        };
        let r = reason.to_string();
        let transitioned = self.writer.write(move |db| {
            db.jobs().transition_from(
                id,
                JobState::Queued,
                target_state,
                None,
                finished_at,
                None,
                exit_col,
                Some(&r),
                Some(&r),
            )
        })?;
        if transitioned {
            self.emit_and_remove_in_flight(
                id,
                ServerMsg::JobFinished {
                    job_id: id,
                    state: target_state,
                    exit_code: client_exit_code,
                    summary: reason.to_string(),
                    error_text: reason.to_string(),
                },
            );
            affected.push(id);
            return Ok(());
        }

        // Row moved out of `Queued` concurrently; re-check `in_flight` in case a worker just started.
        let mut table = self.table.lock().unwrap_or_else(|err| err.into_inner());
        match table.in_flight.get_mut(&id).map(|e| &mut e.phase) {
            Some(JobPhase::Running { handle }) => {
                handles_to_stop.push(handle.clone());
                affected.push(id);
            }
            Some(JobPhase::Launching { pending_stop }) => {
                *pending_stop = Some(escalate_pending_stop(
                    pending_stop.take(),
                    action,
                    speed,
                    reason.to_string(),
                ));
                affected.push(id);
            }
            Some(JobPhase::Queued) | None => {}
        }
        Ok(())
    }

    /// Marks the manager as shutting down, stops launching/running workers, and transitions all
    /// remaining `Queued` DB rows (`Cancelled` on `Now`, `Paused` on `Graceful`) so shutdown never
    /// hangs waiting on unstarted queued jobs.
    pub fn begin_shutdown(&self, speed: ControlSpeed) {
        let (action, reason, target_queued_state, queued_exit_code, client_exit_code) =
            if speed == ControlSpeed::Now {
                (
                    ControlAction::Cancel,
                    "app shutdown (--now)".to_string(),
                    JobState::Cancelled,
                    Some(130i64),
                    130i32,
                )
            } else {
                (
                    ControlAction::Pause,
                    "app shutdown (graceful)".to_string(),
                    JobState::Paused,
                    None,
                    0i32,
                )
            };

        let (handles_to_stop, active_worker_ids) = {
            let mut table = self.table.lock().unwrap_or_else(|err| err.into_inner());
            table.shutting_down = true;
            table.shutdown_speed = match (table.shutdown_speed, speed) {
                (Some(ControlSpeed::Now), _) | (_, ControlSpeed::Now) => Some(ControlSpeed::Now),
                _ => Some(ControlSpeed::Graceful),
            };
            let mut handles = Vec::new();
            let mut active_ids = HashSet::new();
            for (&id, entry) in &mut table.in_flight {
                match &mut entry.phase {
                    JobPhase::Running { handle } => {
                        active_ids.insert(id);
                        handles.push(handle.clone());
                    }
                    JobPhase::Launching { pending_stop } => {
                        active_ids.insert(id);
                        *pending_stop = Some(escalate_pending_stop(
                            pending_stop.take(),
                            action,
                            speed,
                            reason.clone(),
                        ));
                    }
                    JobPhase::Queued => {}
                }
            }
            (handles, active_ids)
        };

        for handle in handles_to_stop {
            handle.request_stop(action, speed, reason.clone());
        }

        // Transition every unstarted `Queued` row atomically on the single writer thread so this
        // executes strictly after any concurrent `submit_job` transaction that just committed.
        let now = store::unix_now();
        let finished_at = if target_queued_state == JobState::Cancelled {
            Some(now)
        } else {
            None
        };
        let reason_db = reason.clone();
        if let Ok(transitioned_ids) = self.writer.write_tx(move |db| {
            let queued = db.jobs().list(None, Some(JobState::Queued))?;
            let mut ids = Vec::new();
            for job in queued {
                if active_worker_ids.contains(&job.id) {
                    continue;
                }
                if db.jobs().transition_from(
                    job.id,
                    JobState::Queued,
                    target_queued_state,
                    None,
                    finished_at,
                    None,
                    queued_exit_code,
                    Some(&reason_db),
                    Some(&reason_db),
                )? {
                    ids.push(job.id);
                }
            }
            Ok(ids)
        }) {
            for id in transitioned_ids {
                self.emit_and_remove_in_flight(
                    id,
                    ServerMsg::JobFinished {
                        job_id: id,
                        state: target_queued_state,
                        exit_code: client_exit_code,
                        summary: reason.clone(),
                        error_text: reason.clone(),
                    },
                );
            }
        }

        self.scheduler.wake_all();
        crate::engines::llm::providers::drain_child_pools();
        self.dispatch_notify.notify_one();
        self.notify_status();
    }
}
