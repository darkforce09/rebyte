//! CLI `claim` command dispatch (area claim listing, search, add, and drop).

use clap::Args;
use serde_json::json;

use super::RunContext;
use super::submit_job::submit_client_job;
use crate::Error;

/// Parsed CLI options for the `claim` command.
#[derive(Args)]
pub(crate) struct ClaimArgs {
    /// `list`, `free`, `add`, or `drop`.
    #[arg(value_parser = ["list", "free", "add", "drop"], default_value = "list")]
    pub(super) action: String,
    /// Area names or `all-engine` (for `add` / `drop`).
    pub(super) areas: Vec<String>,
    #[arg(long, default_value_t = 0)]
    pub(super) min_bytes: u64,
    #[arg(long, default_value_t = 1000)]
    pub(super) max_bytes: u64,
    /// Suggest an unclaimed area batch of ~N functions (`list`/`free`).
    #[arg(long)]
    pub(super) target_functions: Option<u64>,
    /// Output machine-readable JSON (`list`/`free`).
    #[arg(long)]
    pub(super) json: bool,
    /// Claim owner (default: `.rebyte/config/config.json`).
    #[arg(long)]
    pub(super) owner: Option<String>,
    #[arg(long, value_parser = ["active", "done", "deferred"], default_value = "active")]
    pub(super) status: String,
    #[arg(long, default_value = "")]
    pub(super) note: String,
    /// Override the overlap check.
    #[arg(long)]
    pub(super) force: bool,
}

/// Dispatches `claim` mutations to the daemon or runs read-only/standalone queries locally.
pub(super) fn run(args: ClaimArgs, ctx: &RunContext) -> Result<i32, Error> {
    if !ctx.standalone && (args.action == "add" || args.action == "drop") {
        submit_client_job(
            "claim",
            json!({
                "action": args.action,
                "areas": args.areas,
                "min_bytes": args.min_bytes,
                "max_bytes": args.max_bytes,
                "owner": args.owner,
                "status": args.status,
                "note": args.note,
                "force": args.force,
            }),
            ctx.detach,
        )
    } else {
        crate::systems::claims::run(&crate::systems::claims::ClaimOptions {
            action: args.action,
            areas: args.areas,
            min_bytes: args.min_bytes,
            max_bytes: args.max_bytes,
            target_functions: args.target_functions,
            json: args.json,
            owner: args.owner,
            status: args.status,
            note: args.note,
            force: args.force,
        })
    }
}
