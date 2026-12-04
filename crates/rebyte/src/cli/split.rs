//! CLI `split` command dispatch (function-row splitting).

use serde_json::json;

use super::RunContext;
use super::submit_job::submit_client_job;
use crate::Error;

/// Dispatches `split` either to the daemon or in-process in standalone mode.
pub(super) fn run(names: Vec<String>, dry_run: bool, ctx: &RunContext) -> Result<i32, Error> {
    if !ctx.standalone {
        submit_client_job(
            "split",
            json!({ "names": names, "dry_run": dry_run }),
            ctx.detach,
        )
    } else {
        crate::systems::row_split::split_cmd(&names, dry_run)
    }
}
