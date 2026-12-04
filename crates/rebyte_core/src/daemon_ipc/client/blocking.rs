//! Synchronous client bridge and blocking `cache_refresh` submission for freshness guards.

use std::path::Path;
use std::sync::OnceLock;

use super::connect::connect_or_start;
use crate::Error;
use crate::daemon_ipc::wire::protocol::{ClientMsg, ServerMsg};

fn client_runtime() -> Result<&'static tokio::runtime::Runtime, Error> {
    static RT: OnceLock<Result<tokio::runtime::Runtime, String>> = OnceLock::new();
    let res = RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("rebyte-ipc-client")
            .enable_all()
            .build()
            .map_err(|e| format!("starting IPC client runtime: {e}"))
    });
    res.as_ref().map_err(|msg| Error::Message(msg.clone()))
}

/// Runs an async client future synchronously on a shared reusable Tokio runtime, safely bridging
/// through a scoped OS thread when invoked from inside an existing Tokio runtime.
pub fn block_on_client<F, T>(fut: F) -> Result<T, Error>
where
    F: std::future::Future<Output = Result<T, Error>> + Send,
    T: Send,
{
    let rt = client_runtime()?;
    if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::scope(|scope| {
            scope
                .spawn(move || rt.block_on(fut))
                .join()
                .map_err(|_| Error::Message("IPC client helper thread panicked".to_string()))?
        })
    } else {
        rt.block_on(fut)
    }
}

/// Synchronous `cache_refresh` job submission used by the read-only freshness guard.
pub fn cache_refresh_blocking(checkout_root: &Path, worktree: &str) -> Result<(), Error> {
    let root = checkout_root.to_path_buf();
    let wt = worktree.to_string();
    let outcome = block_on_client(async move {
        let mut conn = connect_or_start(&root, &wt).await?;
        conn.writer
            .write_msg(&ClientMsg::SubmitJob {
                worktree: wt,
                kind: "cache_refresh".to_string(),
                params: serde_json::json!({}),
                detach: false,
            })
            .await?;
        match conn.reader.read_msg::<ServerMsg>().await? {
            Some(ServerMsg::JobAccepted { .. }) => {}
            Some(ServerMsg::Error { code, message }) => {
                return Err(Error::Message(format!("{code}: {message}")));
            }
            other => {
                return Err(Error::Message(format!(
                    "unexpected cache_refresh ack: {other:?}"
                )));
            }
        }
        loop {
            match conn.reader.read_msg::<ServerMsg>().await? {
                Some(ServerMsg::JobFinished {
                    exit_code,
                    error_text,
                    ..
                }) => {
                    return Ok((exit_code, error_text));
                }
                Some(ServerMsg::Error { code, message }) => {
                    return Err(Error::Message(format!("{code}: {message}")));
                }
                Some(_) => continue,
                None => {
                    return Err(Error::Message(
                        "`rebyte daemon` disconnected during cache_refresh".to_string(),
                    ));
                }
            }
        }
    })?;
    if outcome.0 != 0 {
        let msg = if outcome.1.is_empty() {
            format!("cache_refresh failed with exit code {}", outcome.0)
        } else {
            outcome.1
        };
        return Err(Error::Message(msg));
    }
    Ok(())
}
