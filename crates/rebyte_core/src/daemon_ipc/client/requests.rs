//! Streaming job submission, 3x2 control requests, resume with changed parameters, paused
//! quota groups, and live `subscribe` streams.

use std::path::Path;

use rebyte_storage::JobState;
use serde_json::Value;
use tokio::sync::mpsc;

use super::connect::{connect_existing, connect_or_start};
use super::{JobOutcome, WelcomeInfo};
use crate::Error;
use crate::daemon_ipc::wire::protocol::{
    ClientMsg, ControlAction, ControlScope, ControlSpeed, PausedPool, ServerMsg,
};

/// Submits a job to `rebyte daemon` and streams output/progress until completion (handling two-stage
/// `Ctrl-C`: 1st graceful cancel, 2nd immediate kill), or exits immediately if `detach == true`.
pub async fn submit_job_streaming(
    root: &Path,
    worktree: &str,
    kind: &str,
    params: Value,
    detach: bool,
) -> Result<JobOutcome, Error> {
    let mut conn = connect_or_start(root, worktree).await?;
    conn.writer
        .write_msg(&ClientMsg::SubmitJob {
            worktree: worktree.to_string(),
            kind: kind.to_string(),
            params,
            detach,
        })
        .await?;

    let job_id = match conn.reader.read_msg::<ServerMsg>().await? {
        Some(ServerMsg::JobAccepted { job_id, state }) => {
            if detach {
                println!("job {job_id} {}", state.as_str());
                return Ok(JobOutcome {
                    job_id,
                    state,
                    exit_code: 0,
                    summary: format!("job {job_id} queued (detached)"),
                    error_text: String::new(),
                    connection_lost: false,
                });
            }
            job_id
        }
        Some(ServerMsg::Error { code, message }) => {
            return Err(Error::Message(format!("{code}: {message}")));
        }
        other => {
            return Err(Error::Message(format!(
                "unexpected submit_job reply from `rebyte daemon`: {other:?}"
            )));
        }
    };

    let mut ctrl_c_count: u8 = 0;
    let mut ctrl_c_enabled = true;
    loop {
        tokio::select! {
            msg = conn.reader.read_msg::<ServerMsg>() => {
                match msg? {
                    Some(ServerMsg::Log { stream, line, .. }) => {
                        if stream == "stderr" {
                            eprintln!("{line}");
                        } else {
                            println!("{line}");
                        }
                    }
                    Some(ServerMsg::Progress { .. })
                    | Some(ServerMsg::JobState { .. })
                    | Some(ServerMsg::ControlAck { .. }) => {}
                    Some(ServerMsg::JobFinished {
                        state,
                        exit_code,
                        summary,
                        error_text,
                        ..
                    }) => {
                        return Ok(JobOutcome {
                            job_id,
                            state,
                            exit_code,
                            summary,
                            error_text,
                            connection_lost: false,
                        });
                    }
                    Some(ServerMsg::Error { code, message }) => {
                        return Err(Error::Message(format!("{code}: {message}")));
                    }
                    Some(_) => {}
                    None => {
                        eprintln!(
                            "rebyte: daemon connection lost before job {job_id} finished \
                             (inspect with `rebyte jobs` or resume with `rebyte resume --job {job_id}`)"
                        );
                        return Ok(JobOutcome {
                            job_id,
                            state: JobState::Paused,
                            exit_code: 1,
                            summary: String::new(),
                            error_text: format!("connection lost while job {job_id} was running"),
                            connection_lost: true,
                        });
                    }
                }
            }
            sig = tokio::signal::ctrl_c(), if ctrl_c_enabled => {
                if sig.is_err() {
                    ctrl_c_enabled = false;
                    continue;
                }
                ctrl_c_count = ctrl_c_count.saturating_add(1);
                let speed = if ctrl_c_count == 1 {
                    eprintln!(
                        "rebyte: Ctrl-C received — cancelling job {job_id} gracefully \
                         (press Ctrl-C again to kill immediately)..."
                    );
                    ControlSpeed::Graceful
                } else {
                    eprintln!("rebyte: second Ctrl-C — killing job {job_id} immediately...");
                    ControlSpeed::Now
                };
                let _ = conn
                    .writer
                    .write_msg(&ClientMsg::Control {
                        action: ControlAction::Cancel,
                        scope: ControlScope::Job { id: job_id },
                        speed,
                    })
                    .await;
            }
        }
    }
}

/// Sends a 3-scope x 2-speed `control` request (`cancel`, `pause`, `resume`).
pub async fn send_control(
    root: &Path,
    worktree: &str,
    action: ControlAction,
    scope: ControlScope,
    speed: ControlSpeed,
) -> Result<Vec<i64>, Error> {
    let mut conn = connect_or_start(root, worktree).await?;
    conn.writer
        .write_msg(&ClientMsg::Control {
            action,
            scope,
            speed,
        })
        .await?;
    match conn.reader.read_msg::<ServerMsg>().await? {
        Some(ServerMsg::ControlAck { affected_job_ids }) => Ok(affected_job_ids),
        Some(ServerMsg::Error { code, message }) => {
            Err(Error::Message(format!("{code}: {message}")))
        }
        other => Err(Error::Message(format!(
            "unexpected control reply: {other:?}"
        ))),
    }
}

/// Connects and subscribes to live `status_event` updates (`rebyte ui` and `rebyte watch`).
/// Dropping the returned receiver disconnects promptly without cancelling any job.
pub async fn subscribe(
    root: &Path,
    worktree: &str,
    filter_worktree: Option<String>,
) -> Result<(WelcomeInfo, mpsc::Receiver<ServerMsg>), Error> {
    let mut conn = connect_or_start(root, worktree).await?;
    let welcome = conn.welcome.clone();
    conn.writer
        .write_msg(&ClientMsg::Subscribe {
            worktree: filter_worktree,
        })
        .await?;
    let (tx, rx) = mpsc::channel(64);
    tokio::spawn(async move {
        let _writer = conn.writer;
        loop {
            tokio::select! {
                _ = tx.closed() => break,
                res = conn.reader.read_msg::<ServerMsg>() => {
                    match res {
                        Ok(Some(msg)) => {
                            if tx.send(msg).await.is_err() {
                                break;
                            }
                        }
                        _ => break,
                    }
                }
            }
        }
    });
    Ok((welcome, rx))
}

/// Resumes paused job `job_id`, first setting its worker count and ladder where given.
pub async fn resume_job(
    root: &Path,
    worktree: &str,
    job_id: i64,
    jobs: Option<usize>,
    ladder: Option<String>,
) -> Result<Vec<i64>, Error> {
    let mut conn = connect_or_start(root, worktree).await?;
    conn.writer
        .write_msg(&ClientMsg::ResumeJob {
            job_id,
            jobs,
            ladder,
        })
        .await?;
    match conn.reader.read_msg::<ServerMsg>().await? {
        Some(ServerMsg::ControlAck { affected_job_ids }) => Ok(affected_job_ids),
        Some(ServerMsg::Error { code, message }) => {
            Err(Error::Message(format!("{code}: {message}")))
        }
        other => Err(Error::Message(format!(
            "unexpected resume reply: {other:?}"
        ))),
    }
}

/// Paused quota groups of a running daemon after clearing `clear`, or `None` when no daemon
/// runs (nothing is paused then: pauses live in daemon memory).
pub async fn pools(
    root: &Path,
    worktree: &str,
    clear: Option<String>,
) -> Result<Option<(Vec<PausedPool>, bool)>, Error> {
    let Some(mut conn) = connect_existing(root, worktree).await? else {
        return Ok(None);
    };
    conn.writer.write_msg(&ClientMsg::Pools { clear }).await?;
    match conn.reader.read_msg::<ServerMsg>().await? {
        Some(ServerMsg::PoolList { paused, cleared }) => Ok(Some((paused, cleared))),
        Some(ServerMsg::Error { code, message }) => {
            Err(Error::Message(format!("{code}: {message}")))
        }
        other => Err(Error::Message(format!("unexpected pools reply: {other:?}"))),
    }
}
