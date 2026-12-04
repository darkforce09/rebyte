//! `rebyte daemon` (headless daemon host and `status`/`stop`/`config` subcommands).

use std::time::{Duration, Instant};

use rebyte_core::daemon_ipc::daemon_files as lock_files;
use rebyte_core::daemon_ipc::daemon_lock as lock;
use rebyte_core::daemon_ipc::transport::IpcEndpoint;
use rebyte_core::daemon_ipc::{ClientMsg, ControlSpeed, ServerMsg, client};
use rebyte_core::job_context::emit_stdout;
use rebyte_core::{db_access as store, workspace as paths};
use rebyte_storage::{DEFAULT_APP_IDLE_TIMEOUT_SECS, Database};

use super::arguments::DaemonAction;
use crate::Error;
use crate::daemon::DaemonOptions;

/// Dispatches `rebyte daemon`, `rebyte daemon status`, `rebyte daemon stop [--now]`, and `rebyte daemon config`.
pub(super) fn run_daemon_cmd(
    idle_timeout: Option<u64>,
    auto_started: bool,
    compile_jobs: Option<usize>,
    action: Option<DaemonAction>,
) -> Result<i32, Error> {
    match action {
        None => crate::daemon::run_daemon(DaemonOptions {
            idle_timeout_override: idle_timeout,
            auto_started,
            compile_jobs,
        }),
        Some(DaemonAction::Status { json }) => status_cmd(json),
        Some(DaemonAction::Stop { now }) => stop_cmd(now),
        Some(DaemonAction::Config { idle_timeout, json }) => config_cmd(idle_timeout, json),
    }
}

fn status_cmd(json: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    let main = paths::resolve_path(&paths::main_checkout(&root));
    let worktree = store::worktree_for(&root);
    let endpoint = IpcEndpoint::for_main_checkout(&main);
    let reply = client::block_on_client(async move {
        let Some(mut conn) = client::connect_existing(&root, &worktree).await? else {
            return Ok(None);
        };
        conn.writer.write_msg(&ClientMsg::Ping).await?;
        let pong = conn.reader.read_msg::<ServerMsg>().await?;
        Ok(Some((conn.welcome, pong)))
    })?;

    let Some((
        welcome,
        Some(ServerMsg::Pong {
            app_pid,
            running,
            queued,
            paused,
            subscribers,
            idle_timeout_secs,
        }),
    )) = reply
    else {
        if json {
            let payload = serde_json::json!({
                "running": false,
                "endpoint": endpoint.display_label(),
            });
            emit_stdout(serde_json::to_string_pretty(&payload).unwrap_or_default());
        } else {
            emit_stdout(format!(
                "rebyte daemon: not running ({})",
                endpoint.display_label()
            ));
        }
        return Ok(0);
    };

    if json {
        let payload = serde_json::json!({
            "running": true,
            "pid": app_pid,
            "build_id": welcome.build_id,
            "endpoint": endpoint.display_label(),
            "sessions": welcome.sessions,
            "jobs_running": running,
            "jobs_queued": queued,
            "jobs_paused": paused,
            "subscribers": subscribers,
            "idle_timeout_secs": idle_timeout_secs,
        });
        emit_stdout(serde_json::to_string_pretty(&payload).unwrap_or_default());
    } else {
        emit_stdout(format!(
            "rebyte daemon: running (pid={app_pid}, build={}, endpoint={})",
            &welcome.build_id[..12.min(welcome.build_id.len())],
            endpoint.display_label()
        ));
        emit_stdout(format!(
            "  jobs: running={running} queued={queued} paused={paused} | subscribers={subscribers} | idle_timeout={}s",
            idle_timeout_secs
        ));
        if !welcome.sessions.is_empty() {
            emit_stdout(format!("  sessions: {}", welcome.sessions.join(", ")));
        }
    }
    Ok(0)
}

fn stop_cmd(now: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    let main = paths::resolve_path(&paths::main_checkout(&root));
    let worktree = store::worktree_for(&root);
    let speed = if now {
        ControlSpeed::Now
    } else {
        ControlSpeed::Graceful
    };
    let stopped = client::block_on_client(async move {
        let Some(mut conn) = client::connect_existing(&root, &worktree).await? else {
            return Ok(false);
        };
        conn.writer
            .write_msg(&ClientMsg::Shutdown { speed })
            .await?;
        let _ = conn.reader.read_msg::<ServerMsg>().await;
        Ok(true)
    })?;
    if !stopped {
        emit_stdout("rebyte daemon: not running");
        return Ok(0);
    }

    let lock_path = lock_files::app_lock_path_for(&main);
    let deadline = Instant::now() + Duration::from_secs(5);
    while lock::is_app_lock_held(&lock_path) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
    }
    emit_stdout(format!(
        "rebyte daemon: shutdown requested ({})",
        if now { "now" } else { "graceful" }
    ));
    Ok(0)
}

fn config_cmd(idle_timeout: Option<u64>, json: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    let db_path = store::db_path_for(&root);
    let value = if let Some(secs) = idle_timeout {
        if store::is_standalone() {
            let db = Database::open_rw(&db_path)?;
            db.meta().set_app_idle_timeout_secs(secs)?;
        } else {
            let wt = store::worktree_for(&root);
            let root_owned = root.clone();
            client::block_on_client(async move {
                let mut conn = client::connect_or_start(&root_owned, &wt).await?;
                conn.writer
                    .write_msg(&ClientMsg::SetConfig {
                        idle_timeout_secs: Some(secs),
                    })
                    .await?;
                match conn.reader.read_msg::<ServerMsg>().await? {
                    Some(ServerMsg::Ack) => Ok(()),
                    Some(ServerMsg::Error { code, message }) => {
                        Err(rebyte_core::Error::Message(format!("{code}: {message}")))
                    }
                    other => Err(rebyte_core::Error::Message(format!(
                        "unexpected set_config reply: {other:?}"
                    ))),
                }
            })?;
        }
        secs
    } else if db_path.is_file() {
        let db = Database::open_ro(&db_path)?;
        db.meta().app_idle_timeout_secs()?
    } else {
        DEFAULT_APP_IDLE_TIMEOUT_SECS
    };

    if json {
        let payload = serde_json::json!({ "app_idle_timeout_secs": value });
        emit_stdout(serde_json::to_string_pretty(&payload).unwrap_or_default());
    } else if value == 0 {
        emit_stdout("app_idle_timeout_secs = 0 (idle exit disabled)");
    } else {
        emit_stdout(format!("app_idle_timeout_secs = {value}"));
    }
    Ok(0)
}
