//! Per-client NDJSON IPC session: handshake, commands, live subscriptions, and attached job streams.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use rebyte_core::daemon_ipc::transport::{FrameWriter, IpcStream};
use rebyte_core::daemon_ipc::{
    ClientMsg, ControlAction, ControlScope, ControlSpeed, PROTOCOL_VERSION, PausedPool, ServerMsg,
};
use tokio::sync::broadcast;

use super::{ActiveClientGuard, ServerState, SubscriberGuard, wait_for_shutdown};

/// Serves one connected IPC client from the initial `hello` handshake until disconnect or shutdown.
pub(super) async fn handle_client(state: Arc<ServerState>, stream: IpcStream) {
    state.active_clients.fetch_add(1, Ordering::AcqRel);
    let _client_guard = ActiveClientGuard(Arc::clone(&state));
    let (mut reader, mut writer) = stream.split_framed();
    let mut shut_rx = state.shutdown_tx.subscribe();

    // 1. Require `hello` handshake first.
    let first_msg = tokio::select! {
        _ = wait_for_shutdown(&mut shut_rx) => return,
        res = reader.read_msg::<ClientMsg>() => res,
    };
    let hello = match first_msg {
        Ok(Some(ClientMsg::Hello {
            protocol,
            build_id,
            worktree,
            ..
        })) => (protocol, build_id, worktree),
        Ok(Some(_)) => {
            let _ = writer
                .write_msg(&ServerMsg::Error {
                    code: "protocol_error".to_string(),
                    message: "expected `hello` as first IPC message".to_string(),
                })
                .await;
            return;
        }
        _ => return,
    };

    let (client_proto, client_build_id, client_worktree) = hello;
    if client_proto != PROTOCOL_VERSION {
        let _ = writer
            .write_msg(&ServerMsg::Error {
                code: "protocol_mismatch".to_string(),
                message: format!(
                    "IPC protocol mismatch: client uses v{client_proto}, running `rebyte daemon` uses v{PROTOCOL_VERSION}; stop or drain `rebyte daemon` and restart"
                ),
            })
            .await;
        return;
    }

    if client_build_id != state.build_id {
        handle_build_id_mismatch(&state, &mut writer).await;
        return;
    }

    // Worktree session validation, registration, and session listing offloaded off Tokio workers.
    let sessions = {
        let jobs = Arc::clone(&state.jobs);
        let wt = client_worktree.clone();
        match tokio::task::spawn_blocking(move || -> Result<Vec<String>, crate::Error> {
            if !wt.is_empty() {
                jobs.register_session(&wt)?;
            }
            Ok(jobs.list_sessions())
        })
        .await
        {
            Ok(Ok(sessions)) => sessions,
            Ok(Err(err)) => {
                let _ = writer
                    .write_msg(&ServerMsg::Error {
                        code: "invalid_worktree".to_string(),
                        message: err.to_string(),
                    })
                    .await;
                return;
            }
            Err(err) => {
                let _ = writer
                    .write_msg(&ServerMsg::Error {
                        code: "internal_error".to_string(),
                        message: format!("session handshake failed: {err}"),
                    })
                    .await;
                return;
            }
        }
    };

    let welcome = ServerMsg::Welcome {
        protocol: PROTOCOL_VERSION,
        build_id: state.build_id.clone(),
        app_pid: state.jobs.app_pid(),
        sessions,
    };
    if writer.write_msg(&welcome).await.is_err() {
        return;
    }

    // 2. Serve client commands until disconnect or daemon shutdown.
    loop {
        let msg = tokio::select! {
            _ = wait_for_shutdown(&mut shut_rx) => break,
            res = reader.read_msg::<ClientMsg>() => match res {
                Ok(Some(msg)) => msg,
                _ => break,
            },
        };
        match msg {
            ClientMsg::Hello { .. } => {
                let _ = writer
                    .write_msg(&ServerMsg::Error {
                        code: "protocol_error".to_string(),
                        message: "duplicate `hello` message".to_string(),
                    })
                    .await;
                break;
            }
            ClientMsg::Ping => {
                if !send_pong(&state, &mut writer).await {
                    break;
                }
            }
            ClientMsg::Shutdown { speed } => {
                let _ = writer.write_msg(&ServerMsg::Ack).await;
                state.trigger_shutdown(speed).await;
                break;
            }
            ClientMsg::SetConfig { idle_timeout_secs } => {
                if let Some(secs) = idle_timeout_secs {
                    let db_writer = state.jobs.writer().clone();
                    let write_res = tokio::task::spawn_blocking(move || {
                        db_writer.write(move |db| db.meta().set_app_idle_timeout_secs(secs))
                    })
                    .await;
                    match write_res {
                        Ok(Ok(())) => {
                            state.idle_timeout_secs.store(secs, Ordering::Release);
                            let _ = writer.write_msg(&ServerMsg::Ack).await;
                        }
                        Ok(Err(err)) => {
                            let _ = writer
                                .write_msg(&ServerMsg::Error {
                                    code: "config_error".to_string(),
                                    message: err.to_string(),
                                })
                                .await;
                        }
                        Err(err) => {
                            let _ = writer
                                .write_msg(&ServerMsg::Error {
                                    code: "config_error".to_string(),
                                    message: format!("config update task failed: {err}"),
                                })
                                .await;
                        }
                    }
                } else {
                    let _ = writer.write_msg(&ServerMsg::Ack).await;
                }
            }
            ClientMsg::Control {
                action,
                scope,
                speed,
            } => {
                if !send_control_reply(&state, &mut writer, action, scope, speed).await {
                    break;
                }
            }
            ClientMsg::ResumeJob {
                job_id,
                jobs,
                ladder,
            } => {
                let manager = Arc::clone(&state.jobs);
                let res = tokio::task::spawn_blocking(move || {
                    manager.resume_job(job_id, jobs, ladder.as_deref())
                })
                .await;
                let msg = match res {
                    Ok(Ok(affected_job_ids)) => ServerMsg::ControlAck { affected_job_ids },
                    Ok(Err(err)) => ServerMsg::Error {
                        code: "control_error".to_string(),
                        message: err.to_string(),
                    },
                    Err(err) => ServerMsg::Error {
                        code: "control_error".to_string(),
                        message: format!("resume task failed: {err}"),
                    },
                };
                if writer.write_msg(&msg).await.is_err() {
                    break;
                }
            }
            ClientMsg::Pools { clear } => {
                if writer
                    .write_msg(&pool_list(clear.as_deref()))
                    .await
                    .is_err()
                {
                    break;
                }
                let _ = state.status_tx.send(());
            }
            ClientMsg::Subscribe { worktree } => {
                // Subscriber disconnects never cancel any job.
                state.subscribers.fetch_add(1, Ordering::AcqRel);
                let _sub_guard = SubscriberGuard(Arc::clone(&state));
                let mut status_rx = state.status_tx.subscribe();
                let mut sub_shut_rx = state.shutdown_tx.subscribe();
                let initial = state.build_status_event(worktree.clone()).await;
                if writer.write_msg(&initial).await.is_err() {
                    return;
                }
                loop {
                    tokio::select! {
                        _ = wait_for_shutdown(&mut sub_shut_rx) => return,
                        res = status_rx.recv() => {
                            match res {
                                Ok(()) | Err(broadcast::error::RecvError::Lagged(_)) => {
                                    let ev = state.build_status_event(worktree.clone()).await;
                                    if writer.write_msg(&ev).await.is_err() {
                                        return;
                                    }
                                }
                                Err(broadcast::error::RecvError::Closed) => return,
                            }
                        }
                        client_msg = reader.read_msg::<ClientMsg>() => {
                            match client_msg {
                                Ok(None) | Err(_) => return,
                                Ok(Some(ClientMsg::Ping)) => {
                                    if !send_pong(&state, &mut writer).await {
                                        return;
                                    }
                                }
                                Ok(Some(ClientMsg::Control { action, scope, speed })) => {
                                    if !send_control_reply(&state, &mut writer, action, scope, speed).await {
                                        return;
                                    }
                                }
                                Ok(Some(_)) => {}
                            }
                        }
                    }
                }
            }
            ClientMsg::SubmitJob {
                worktree,
                kind,
                params,
                detach,
            } => {
                let submit_res = {
                    let jobs = Arc::clone(&state.jobs);
                    tokio::task::spawn_blocking(move || jobs.submit_job(&worktree, &kind, params))
                        .await
                };
                let (job_id, mut job_rx) = match submit_res {
                    Ok(Ok(pair)) => pair,
                    Ok(Err(err)) => {
                        let _ = writer
                            .write_msg(&ServerMsg::Error {
                                code: "submit_failed".to_string(),
                                message: err.to_string(),
                            })
                            .await;
                        continue;
                    }
                    Err(err) => {
                        let _ = writer
                            .write_msg(&ServerMsg::Error {
                                code: "submit_failed".to_string(),
                                message: format!("submit task failed: {err}"),
                            })
                            .await;
                        continue;
                    }
                };
                if writer
                    .write_msg(&ServerMsg::JobAccepted {
                        job_id,
                        state: rebyte_storage::JobState::Queued,
                    })
                    .await
                    .is_err()
                {
                    if !detach {
                        cancel_attached_job_graceful(&state, job_id).await;
                    }
                    return;
                }
                if detach {
                    continue;
                }

                // Attached streaming mode: forward job events while listening for client
                // `Control` (e.g. two-stage Ctrl-C) or unexpected socket EOF (graceful cancel).
                loop {
                    tokio::select! {
                        ev = job_rx.recv() => {
                            match ev {
                                Ok(msg) => {
                                    let finished = matches!(msg, ServerMsg::JobFinished { .. });
                                    if writer.write_msg(&msg).await.is_err() {
                                        if !finished {
                                            cancel_attached_job_graceful(&state, job_id).await;
                                        }
                                        return;
                                    }
                                    if finished {
                                        break;
                                    }
                                }
                                Err(broadcast::error::RecvError::Lagged(lost)) => {
                                    // The forwarder stopped waiting for this client: say what
                                    // it missed instead of passing over it in silence.
                                    let note = ServerMsg::Log {
                                        job_id,
                                        stream: "stderr".to_string(),
                                        line: format!(
                                            "rebyte daemon: {lost} event(s) of job {job_id} were dropped, this client read too slowly"
                                        ),
                                    };
                                    if writer.write_msg(&note).await.is_err() {
                                        cancel_attached_job_graceful(&state, job_id).await;
                                        return;
                                    }
                                }                                Err(broadcast::error::RecvError::Closed) => {
                                    let _ = writer
                                        .write_msg(&ServerMsg::Error {
                                            code: "job_disconnected".to_string(),
                                            message: format!(
                                                "job {job_id} event stream closed before completion"
                                            ),
                                        })
                                        .await;
                                    return;
                                }
                            }
                        }
                        client_msg = reader.read_msg::<ClientMsg>() => {
                            match client_msg {
                                Ok(Some(ClientMsg::Control { action, scope, speed })) => {
                                    if !send_control_reply(&state, &mut writer, action, scope, speed).await {
                                        return;
                                    }
                                }
                                Ok(None) | Err(_) => {
                                    // Unexpected client socket EOF without `--detach` triggers graceful cancel.
                                    cancel_attached_job_graceful(&state, job_id).await;
                                    return;
                                }
                                Ok(Some(_)) => {}
                            }
                        }
                    }
                }
            }
        }
    }
}

async fn handle_build_id_mismatch(state: &Arc<ServerState>, writer: &mut FrameWriter) {
    if state
        .restarting
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        let jobs = Arc::clone(&state.jobs);
        let claimed_idle = tokio::task::spawn_blocking(move || jobs.try_begin_idle_shutdown())
            .await
            .unwrap_or(false);
        if claimed_idle {
            let _ = writer
                .write_msg(&ServerMsg::Restarting {
                    reason: "build_id_mismatch".to_string(),
                })
                .await;
            state.trigger_shutdown(ControlSpeed::Graceful).await;
            return;
        }
        state.restarting.store(false, Ordering::Release);
    } else {
        // Another mismatched handshake won the CAS; wait briefly for it to latch shutdown or yield.
        for _ in 0..50 {
            if state.jobs.is_shutting_down() || !state.restarting.load(Ordering::Acquire) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        if state.jobs.is_shutting_down() {
            let _ = writer
                .write_msg(&ServerMsg::Restarting {
                    reason: "build_id_mismatch".to_string(),
                })
                .await;
            return;
        }
    }

    let _ = writer
        .write_msg(&ServerMsg::Error {
            code: "build_id_busy".to_string(),
            message: format!(
                "running `rebyte daemon` has build_id {} with active jobs; wait or run `rebyte stop --all` before retrying",
                &state.build_id[..12.min(state.build_id.len())]
            ),
        })
        .await;
}

async fn send_pong(state: &Arc<ServerState>, writer: &mut FrameWriter) -> bool {
    let jobs = Arc::clone(&state.jobs);
    let (running, queued, paused) = tokio::task::spawn_blocking(move || jobs.job_counts())
        .await
        .unwrap_or((0, 0, 0));
    let pong = ServerMsg::Pong {
        app_pid: state.jobs.app_pid(),
        running,
        queued,
        paused,
        subscribers: state.subscribers.load(Ordering::Acquire),
        idle_timeout_secs: state.effective_idle_timeout_secs(),
    };
    writer.write_msg(&pong).await.is_ok()
}

async fn send_control_reply(
    state: &Arc<ServerState>,
    writer: &mut FrameWriter,
    action: ControlAction,
    scope: ControlScope,
    speed: ControlSpeed,
) -> bool {
    let jobs = Arc::clone(&state.jobs);
    let res = tokio::task::spawn_blocking(move || jobs.apply_control(action, &scope, speed)).await;
    let msg = match res {
        Ok(Ok(affected_job_ids)) => ServerMsg::ControlAck { affected_job_ids },
        Ok(Err(err)) => ServerMsg::Error {
            code: "control_error".to_string(),
            message: err.to_string(),
        },
        Err(err) => ServerMsg::Error {
            code: "control_error".to_string(),
            message: format!("control task failed: {err}"),
        },
    };
    writer.write_msg(&msg).await.is_ok()
}

async fn cancel_attached_job_graceful(state: &Arc<ServerState>, job_id: i64) {
    let jobs = Arc::clone(&state.jobs);
    let _ = tokio::task::spawn_blocking(move || {
        let _ = jobs.apply_control(
            ControlAction::Cancel,
            &ControlScope::Job { id: job_id },
            ControlSpeed::Graceful,
        );
    })
    .await;
}

/// The paused quota groups after clearing `clear` (its pause and its failure count).
fn pool_list(clear: Option<&str>) -> ServerMsg {
    use crate::runtime::quota_outage;
    let cleared = clear.is_some_and(|group| {
        let had = quota_outage::pool_outage_reason(group).is_some()
            || quota_outage::failure_count(group) > 0;
        quota_outage::clear_caller_pool_outage(Some(group));
        quota_outage::clear_failures(Some(group));
        had
    });
    let paused = quota_outage::list_caller_pool_outages()
        .into_iter()
        .map(|(pool, reason)| PausedPool { pool, reason })
        .collect();
    ServerMsg::PoolList { paused, cleared }
}
