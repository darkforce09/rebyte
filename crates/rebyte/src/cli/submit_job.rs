//! Thin-client IPC job submission helper forwarding heavy commands to the daemon.

use rebyte_core::daemon_ipc::client;
use rebyte_core::{db_access as store, workspace as paths};
use serde_json::Value;

use crate::Error;

/// Submits one mutating/heavy job over IPC to headless `rebyte daemon` (auto-starting it if absent).
pub(super) fn submit_client_job(kind: &str, params: Value, detach: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    let worktree = store::worktree_for(&root);
    let kind_owned = kind.to_string();
    let outcome = client::block_on_client(async move {
        client::submit_job_streaming(&root, &worktree, &kind_owned, params, detach).await
    })?;
    if outcome.exit_code != 0 && !outcome.error_text.is_empty() && !outcome.connection_lost {
        return Err(Error::Service(outcome.error_text));
    }
    Ok(outcome.exit_code)
}
