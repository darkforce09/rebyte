//! Per-job OS worker thread spawning, panic isolation, ordered event forwarding, and completion.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rebyte_core::daemon_ipc::{ControlAction, ControlSpeed, ServerMsg};
use rebyte_core::db_access as store;
use rebyte_core::job_context::{self as runtime, JobEvent, JobHandle};
use rebyte_core::workspace::resolve_worktree_checkout;
use rebyte_storage::{JobRecord, JobState};
use serde_json::Value;
use tokio::sync::{broadcast, mpsc, oneshot};

use super::{InFlightJob, JOB_EVENT_CAPACITY, JobManager, JobPhase};
use crate::daemon::job_kinds::execute_job;

/// How long the forwarder waits for a job's slowest receiver without seeing it take an event,
/// before it stops waiting for the rest of the job.
const SLOW_RECEIVER_PATIENCE: Duration = Duration::from_secs(5);
/// How long the forwarder sleeps between two looks at a full event channel.
const ROOM_POLL: Duration = Duration::from_millis(2);

/// Sends one event to a job's receivers without overrunning them.
///
/// A broadcast channel overwrites its oldest value when it is full, and a receiver that had
/// still to read that value loses it. A job that prints faster than its client is served
/// (`verify` prints the lines of every unit at once) lost lines that way. The forwarder waits
/// while the channel is full and a receiver is still reading. `waiting` turns `false` for the
/// rest of the job once no receiver has taken an event for [`SLOW_RECEIVER_PATIENCE`]: a client
/// that stopped reading does not hold the job's end back.
async fn send_in_step(tx: &broadcast::Sender<ServerMsg>, msg: ServerMsg, waiting: &mut bool) {
    if *waiting {
        let mut queued = tx.len();
        let mut last_progress = Instant::now();
        while tx.receiver_count() > 0 && queued >= JOB_EVENT_CAPACITY {
            tokio::task::yield_now().await;
            let mut now = tx.len();
            if now >= queued {
                tokio::time::sleep(ROOM_POLL).await;
                now = tx.len();
            }
            if now < queued {
                last_progress = Instant::now();
            } else if last_progress.elapsed() >= SLOW_RECEIVER_PATIENCE {
                *waiting = false;
                break;
            }
            queued = now;
        }
    }
    let _ = tx.send(msg);
}
fn panic_payload_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(msg) = payload.downcast_ref::<&str>() {
        (*msg).to_string()
    } else if let Some(msg) = payload.downcast_ref::<String>() {
        msg.clone()
    } else {
        "unknown panic payload".to_string()
    }
}

/// RAII safety net guaranteeing that an unexpected unwind inside the worker thread still records
/// `Done (1)`, releases the worktree slot, closes `ev_tx`, and delivers `JobFinished`.
struct WorkerCleanupGuard {
    mgr: Arc<JobManager>,
    job_id: i64,
    handle: Option<JobHandle>,
    finish_tx: Option<oneshot::Sender<ServerMsg>>,
    completed: bool,
}

impl Drop for WorkerCleanupGuard {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        let msg = "job worker terminated unexpectedly".to_string();
        let now = store::unix_now();
        let m = msg.clone();
        let job_id = self.job_id;
        let _ = self.mgr.writer.write(move |db| {
            db.jobs().update_state(
                job_id,
                JobState::Done,
                None,
                Some(now),
                None,
                Some(1),
                Some(""),
                Some(&m),
            )
        });
        let _ = self.mgr.remove_in_flight(job_id);
        drop(self.handle.take());
        if self.mgr.is_idle() {
            crate::engines::llm::providers::drain_child_pools();
        }
        if let Some(tx) = self.finish_tx.take() {
            let _ = tx.send(ServerMsg::JobFinished {
                job_id,
                state: JobState::Done,
                exit_code: 1,
                summary: String::new(),
                error_text: msg,
            });
        }
        self.mgr.dispatch_notify.notify_one();
        self.mgr.notify_status();
    }
}

impl JobManager {
    /// Stores the SHA-256 of this daemon's binary on job `job_id`, so its calls map to the
    /// exact prompts that binary sends.
    fn record_build_id(&self, job_id: i64) {
        let Ok(build_id) = rebyte_core::daemon_ipc::daemon_files::current_exe_build_id() else {
            return;
        };
        let _ = self
            .writer
            .write(move |db| db.jobs().set_build_id(job_id, &build_id));
    }

    pub(super) fn spawn_job_worker(
        self: &Arc<Self>,
        job: JobRecord,
        heavy: bool,
        extra_worktree: Option<String>,
        rt_handle: &tokio::runtime::Handle,
    ) {
        let job_id = job.id;
        let worktree = job.worktree.clone();
        let checkout = match resolve_worktree_checkout(&self.main_checkout, &worktree) {
            Ok(p) => p,
            Err(err) => {
                let now = store::unix_now();
                let msg = err.to_string();
                let m = msg.clone();
                let app_pid = self.app_pid as i64;
                match self.writer.write(move |db| {
                    db.jobs().transition_from(
                        job_id,
                        JobState::Queued,
                        JobState::Done,
                        Some(now),
                        Some(now),
                        Some(app_pid),
                        Some(1),
                        Some("worktree resolution failed"),
                        Some(&m),
                    )
                }) {
                    Ok(true) => {
                        self.emit_and_remove_in_flight(
                            job_id,
                            ServerMsg::JobFinished {
                                job_id,
                                state: JobState::Done,
                                exit_code: 1,
                                summary: String::new(),
                                error_text: msg,
                            },
                        );
                    }
                    Ok(false) => {
                        self.remove_launching_reservation(job_id);
                    }
                    Err(db_err) => {
                        self.emit_and_remove_in_flight(
                            job_id,
                            ServerMsg::JobFinished {
                                job_id,
                                state: JobState::Done,
                                exit_code: 1,
                                summary: String::new(),
                                error_text: format!("{msg}; db update failed: {db_err}"),
                            },
                        );
                    }
                }
                self.dispatch_notify.notify_one();
                self.notify_status();
                return;
            }
        };

        let now = store::unix_now();
        let app_pid = self.app_pid as i64;
        match self.writer.write(move |db| {
            db.jobs().transition_from(
                job_id,
                JobState::Queued,
                JobState::Running,
                Some(now),
                None,
                Some(app_pid),
                None,
                None,
                None,
            )
        }) {
            Ok(true) => {}
            Ok(false) => {
                // Already cancelled or paused before this worker claimed the row.
                self.remove_launching_reservation(job_id);
                self.dispatch_notify.notify_one();
                self.notify_status();
                return;
            }
            Err(err) => {
                self.emit_and_remove_in_flight(
                    job_id,
                    ServerMsg::JobFinished {
                        job_id,
                        state: JobState::Done,
                        exit_code: 1,
                        summary: String::new(),
                        error_text: format!("failed to claim job for execution: {err}"),
                    },
                );
                self.dispatch_notify.notify_one();
                self.notify_status();
                return;
            }
        }

        let (ev_tx, mut ev_rx) = mpsc::unbounded_channel::<JobEvent>();
        let (finish_tx, finish_rx) = oneshot::channel::<ServerMsg>();
        let mut handle = JobHandle::new(job_id, worktree.clone(), checkout.clone(), Some(ev_tx));
        let log_path = rebyte_core::workspace::job_log_path_for(&checkout, job_id);
        if let Err(err) = handle.set_log_file(&log_path) {
            eprintln!(
                "rebyte daemon: job {job_id}: cannot open {}: {err}",
                log_path.display()
            );
        }
        self.record_build_id(job_id);

        let (broadcast_tx, pending_stop, shutting_down, shutdown_speed) = {
            let mut table = self.table.lock().unwrap_or_else(|err| err.into_inner());
            let shutting_down = table.shutting_down;
            let shutdown_speed = table.shutdown_speed;
            let entry = table.in_flight.entry(job_id).or_insert_with(|| {
                let (tx, _) = broadcast::channel(JOB_EVENT_CAPACITY);
                InFlightJob {
                    worktree: worktree.clone(),
                    extra_worktree: extra_worktree.clone(),
                    heavy,
                    phase: JobPhase::Launching { pending_stop: None },
                    tx,
                }
            });
            let pending_stop = match &mut entry.phase {
                JobPhase::Launching { pending_stop } => pending_stop.take(),
                _ => None,
            };
            entry.phase = JobPhase::Running {
                handle: handle.clone(),
            };
            let _ = entry.tx.send(ServerMsg::JobState {
                job_id,
                state: JobState::Running,
            });
            (
                entry.tx.clone(),
                pending_stop,
                shutting_down,
                shutdown_speed,
            )
        };

        // Apply any stop recorded during `Launching` (or concurrent shutdown) strictly outside `table.lock()`.
        if let Some((action, speed, reason)) = pending_stop {
            handle.request_stop(action, speed, reason);
        } else if shutting_down {
            let speed = shutdown_speed.unwrap_or(ControlSpeed::Graceful);
            let (action, reason) = if speed == ControlSpeed::Now {
                (ControlAction::Cancel, "app shutdown (--now)".to_string())
            } else {
                (ControlAction::Pause, "app shutdown (graceful)".to_string())
            };
            handle.request_stop(action, speed, reason);
        }
        self.notify_status();

        let mgr = Arc::clone(self);
        let kind = job.kind;
        let params: Value = serde_json::from_str(&job.params_json).unwrap_or(Value::Null);
        let spawn_result = std::thread::Builder::new()
            .name(format!("job-{job_id}"))
            .spawn(move || {
                let mut guard = WorkerCleanupGuard {
                    mgr: Arc::clone(&mgr),
                    job_id,
                    handle: Some(handle),
                    finish_tx: Some(finish_tx),
                    completed: false,
                };
                let Some(run_handle) = guard.handle.clone() else {
                    return;
                };

                let skipped_before_exec = run_handle.is_stop_requested();
                let exec_result = if skipped_before_exec {
                    Ok(crate::daemon::job_kinds::ExecOutcome::ok(0, ""))
                } else {
                    catch_unwind(AssertUnwindSafe(|| {
                        runtime::with_job(run_handle.clone(), || {
                            execute_job(&worktree, &checkout, &kind, &params)
                        })
                    }))
                };

                let finish_now = store::unix_now();
                let (final_state, final_code, summary, error_text) = match exec_result {
                    Err(payload) => {
                        let panic_msg =
                            format!("job worker panicked: {}", panic_payload_message(payload));
                        run_handle.send_log("stderr", panic_msg.clone());
                        (JobState::Done, 1, String::new(), panic_msg)
                    }
                    Ok(outcome) => {
                        let stop_mode = run_handle.stop_mode();
                        if stop_mode.is_pause() || stop_mode.is_stopping() {
                            let export_panic = if !skipped_before_exec && !stop_mode.is_immediate()
                            {
                                match catch_unwind(AssertUnwindSafe(|| {
                                    runtime::with_job(run_handle.clone(), || {
                                        store::record_dirty_units(&checkout)
                                    })
                                })) {
                                    Ok(Ok(_)) => None,
                                    Ok(Err(err)) => {
                                        run_handle.send_log(
                                            "stderr",
                                            format!("post-stop dirty-unit export failed: {err}"),
                                        );
                                        None
                                    }
                                    Err(payload) => Some(format!(
                                        "post-stop dirty-unit export panicked: {}",
                                        panic_payload_message(payload)
                                    )),
                                }
                            } else {
                                None
                            };
                            if let Some(panic_msg) = export_panic {
                                run_handle.send_log("stderr", panic_msg.clone());
                                (JobState::Done, 1, String::new(), panic_msg)
                            } else if stop_mode.is_pause() {
                                let reason = run_handle
                                    .stop_reason()
                                    .unwrap_or_else(|| "paused by user".to_string());
                                (JobState::Paused, 0, reason.clone(), reason)
                            } else {
                                let reason = run_handle
                                    .stop_reason()
                                    .unwrap_or_else(|| "cancelled".to_string());
                                (JobState::Cancelled, 130, reason.clone(), reason)
                            }
                        } else {
                            (
                                JobState::Done,
                                outcome.exit_code,
                                outcome.summary,
                                outcome.error_text,
                            )
                        }
                    }
                };
                drop(run_handle);

                let s_db = summary.clone();
                let e_db = error_text.clone();
                let finished_at = if final_state == JobState::Paused {
                    None
                } else {
                    Some(finish_now)
                };
                let exit_col = if final_state == JobState::Paused {
                    None
                } else {
                    Some(i64::from(final_code))
                };
                let _ = mgr.writer.write(move |db| {
                    db.jobs().update_state(
                        job_id,
                        final_state,
                        None,
                        finished_at,
                        None,
                        exit_col,
                        Some(&s_db),
                        Some(&e_db),
                    )
                });

                // Remove the table entry and drop the final `JobHandle` BEFORE sending on
                // `finish_tx`, closing `ev_tx` so the forwarder drains every `JobEvent` strictly
                // FIFO before delivering `JobFinished` as the absolute final broadcast message.
                guard.completed = true;
                let _ = mgr.remove_in_flight(job_id);
                drop(guard.handle.take());
                if mgr.is_idle() {
                    crate::engines::llm::providers::drain_child_pools();
                }
                if let Some(tx) = guard.finish_tx.take() {
                    let _ = tx.send(ServerMsg::JobFinished {
                        job_id,
                        state: final_state,
                        exit_code: final_code,
                        summary,
                        error_text,
                    });
                }
                mgr.dispatch_notify.notify_one();
                mgr.notify_status();
            });

        match spawn_result {
            Ok(_join_handle) => {
                // Forward every queued `JobEvent` strictly FIFO, then deliver `JobFinished` last.
                rt_handle.spawn(async move {
                    let mut waiting = true;
                    while let Some(ev) = ev_rx.recv().await {
                        let msg = match ev {
                            JobEvent::Log { stream, line } => ServerMsg::Log {
                                job_id,
                                stream: stream.to_string(),
                                line,
                            },
                            JobEvent::Progress {
                                done,
                                total,
                                detail,
                            } => ServerMsg::Progress {
                                job_id,
                                done,
                                total,
                                detail,
                            },
                        };
                        send_in_step(&broadcast_tx, msg, &mut waiting).await;
                    }
                    if let Ok(finished_msg) = finish_rx.await {
                        send_in_step(&broadcast_tx, finished_msg, &mut waiting).await;
                    }
                });
            }
            Err(err) => {
                let finish_now = store::unix_now();
                let msg = format!("failed to spawn worker thread: {err}");
                let m = msg.clone();
                let _ = self.writer.write(move |db| {
                    db.jobs().update_state(
                        job_id,
                        JobState::Done,
                        None,
                        Some(finish_now),
                        None,
                        Some(1),
                        Some("worker spawn failed"),
                        Some(&m),
                    )
                });
                let _ = self.remove_in_flight(job_id);
                drop(ev_rx);
                drop(finish_rx);
                let _ = broadcast_tx.send(ServerMsg::JobFinished {
                    job_id,
                    state: JobState::Done,
                    exit_code: 1,
                    summary: String::new(),
                    error_text: msg,
                });
                self.dispatch_notify.notify_one();
                self.notify_status();
            }
        }
    }
}
