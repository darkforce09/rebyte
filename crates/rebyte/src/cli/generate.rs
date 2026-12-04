//! CLI `generate` (pattern-generator) command dispatch.

use clap::Args;
use serde_json::json;

use super::RunContext;
use super::submit_job::submit_client_job;
use super::value_parsers::parse_positive_usize;
use crate::Error;

/// Parsed CLI options for the pattern-generator command.
#[derive(Args)]
pub(crate) struct GenerateArgs {
    /// Areas or classes to scan/generate (e.g. `debug`, `jobs`, `network`).
    #[arg(required = true)]
    pub(super) names: Vec<String>,
    /// Leave larger functions open.
    #[arg(long, default_value_t = crate::systems::pattern_generator::DEFAULT_MAX_BYTES)]
    pub(super) max_bytes: u64,
    /// Parallel threads for disassembly and batched compilation.
    #[arg(long, default_value_t = 8, value_parser = parse_positive_usize)]
    pub(super) jobs: usize,
    /// Show recognised shape counts without writing files.
    #[arg(long)]
    pub(super) dry_run: bool,
    /// Disable structural/template clone propagation (run pure pattern shapes only).
    #[arg(long)]
    pub(super) no_clones: bool,
}

/// Dispatches pattern generation either to the daemon or in-process in standalone mode.
pub(super) fn run(args: GenerateArgs, ctx: &RunContext) -> Result<i32, Error> {
    if !ctx.standalone {
        submit_client_job(
            "generate",
            json!({
                "names": args.names,
                "max_bytes": args.max_bytes,
                "jobs": args.jobs,
                "dry_run": args.dry_run,
                "no_clones": args.no_clones,
            }),
            ctx.detach,
        )
    } else {
        crate::systems::pattern_generator::run_gen(
            &args.names,
            &crate::systems::pattern_generator::GenOptions {
                max_bytes: args.max_bytes,
                jobs: args.jobs,
                dry_run: args.dry_run,
                no_clones: args.no_clones,
            },
        )?;
        Ok(0)
    }
}
