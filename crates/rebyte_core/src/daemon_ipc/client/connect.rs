//! Connection establishment and `hello`/`welcome` handshake with optional auto-start.

use std::path::Path;
use std::time::{Duration, Instant};

use super::spawn_daemon::{connect_or_spawn_raw, is_connect_retryable};
use super::{AppConnection, RESTART_LOCK_WAIT_BUDGET, WelcomeInfo};
use crate::daemon_ipc::wire::daemon_files::{app_lock_path_for, current_exe_build_id};
use crate::daemon_ipc::wire::daemon_lock::is_app_lock_held;
use crate::daemon_ipc::wire::protocol::{ClientMsg, PROTOCOL_VERSION, ServerMsg};
use crate::daemon_ipc::wire::transport::{IpcEndpoint, IpcStream};
use crate::{Error, workspace};

/// Connects to headless `rebyte daemon` (auto-starting it if absent) and completes the `hello`
/// handshake, transparently restarting an idle daemon when `build_id` changed after a rebuild.
pub async fn connect_or_start(root: &Path, worktree: &str) -> Result<AppConnection, Error> {
    let main = workspace::resolve_path(&workspace::main_checkout(root));
    let build_id = current_exe_build_id()?;
    let version = env!("CARGO_PKG_VERSION").to_string();

    for attempt in 0..3 {
        let stream = connect_or_spawn_raw(&main).await?;
        let (mut reader, mut writer) = stream.split_framed();
        writer
            .write_msg(&ClientMsg::Hello {
                protocol: PROTOCOL_VERSION,
                build_id: build_id.clone(),
                version: version.clone(),
                worktree: worktree.to_string(),
            })
            .await?;

        match reader.read_msg::<ServerMsg>().await? {
            Some(ServerMsg::Welcome {
                protocol,
                build_id,
                app_pid,
                sessions,
            }) => {
                return Ok(AppConnection {
                    reader,
                    writer,
                    welcome: WelcomeInfo {
                        protocol,
                        build_id,
                        app_pid,
                        sessions,
                    },
                });
            }
            Some(ServerMsg::Restarting { .. }) if attempt < 2 => {
                drop(reader);
                drop(writer);
                let lock_path = app_lock_path_for(&main);
                let wait_until = Instant::now() + RESTART_LOCK_WAIT_BUDGET;
                while Instant::now() < wait_until {
                    let probe = lock_path.clone();
                    let held = tokio::task::spawn_blocking(move || is_app_lock_held(&probe))
                        .await
                        .unwrap_or(false);
                    if !held {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
                continue;
            }
            Some(ServerMsg::Error { code, message }) => {
                return Err(Error::Message(format!("{code}: {message}")));
            }
            Some(other) => {
                return Err(Error::Message(format!(
                    "unexpected handshake reply from `rebyte daemon`: {other:?}"
                )));
            }
            None => {
                if attempt < 2 {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                }
                return Err(Error::Message(
                    "`rebyte daemon` closed the connection during handshake".to_string(),
                ));
            }
        }
    }
    Err(Error::Message(
        "failed to complete `rebyte daemon` handshake after build-id restart".to_string(),
    ))
}

/// Connects to an already-running `rebyte daemon` WITHOUT auto-starting it (for `rebyte daemon status` / `stop`).
pub async fn connect_existing(root: &Path, worktree: &str) -> Result<Option<AppConnection>, Error> {
    let main = workspace::resolve_path(&workspace::main_checkout(root));
    let endpoint = IpcEndpoint::for_main_checkout(&main);
    let stream = match IpcStream::connect(&endpoint).await {
        Ok(s) => s,
        Err(err) if is_connect_retryable(&err) => return Ok(None),
        Err(err) => {
            return Err(Error::Message(format!(
                "connecting to {}: {err}",
                endpoint.display_label()
            )));
        }
    };
    let (mut reader, mut writer) = stream.split_framed();
    let build_id = current_exe_build_id()?;
    writer
        .write_msg(&ClientMsg::Hello {
            protocol: PROTOCOL_VERSION,
            build_id,
            version: env!("CARGO_PKG_VERSION").to_string(),
            worktree: worktree.to_string(),
        })
        .await?;
    match reader.read_msg::<ServerMsg>().await? {
        Some(ServerMsg::Welcome {
            protocol,
            build_id,
            app_pid,
            sessions,
        }) => Ok(Some(AppConnection {
            reader,
            writer,
            welcome: WelcomeInfo {
                protocol,
                build_id,
                app_pid,
                sessions,
            },
        })),
        Some(ServerMsg::Error { code, message }) => {
            Err(Error::Message(format!("{code}: {message}")))
        }
        Some(ServerMsg::Restarting { reason }) => {
            Err(Error::Message(format!("app restarting: {reason}")))
        }
        _ => Ok(None),
    }
}
