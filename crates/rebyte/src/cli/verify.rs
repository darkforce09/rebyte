//! CLI `verify` command dispatch (daemon job submission or standalone verification/selftest).

use clap::Args;
use serde_json::json;

use super::RunContext;
use super::submit_job::submit_client_job;
use super::value_parsers::parse_address;
use crate::Error;

/// Parsed CLI options for the `verify` command.
#[derive(Args)]
pub(crate) struct VerifyArgs {
    /// Areas or classes (default: everything with source).
    pub(super) names: Vec<String>,
    #[arg(long, default_value_t = 6)]
    pub(super) jobs: usize,
    /// Check the checker: every planted bug must be rejected.
    #[arg(long)]
    pub(super) selftest: bool,
    /// Seconds one emulator check may take (default 150): raise it for slow functions.
    #[arg(long, conflicts_with = "selftest", value_parser = clap::value_parser!(u64).range(1..))]
    pub(super) seconds: Option<u64>,
    /// Write what the verdicts earn for `review` functions: accepted when they pass,
    /// `open` again when they differ.
    #[arg(long, conflicts_with = "selftest")]
    pub(super) update: bool,
    /// With `--update`: accepted functions to open again when they differ or do not build.
    #[arg(long, num_args = 1.., value_name = "ADDRESS", requires = "update", value_parser = parse_address)]
    pub(super) reopen: Vec<u64>,
    /// Open or parked functions present in the unit's `.cpp` source to check (and promote when
    /// combined with `--update`).
    #[arg(long, num_args = 1.., value_name = "ADDRESS", conflicts_with = "selftest", value_parser = parse_address)]
    pub(super) accept: Vec<u64>,
    /// Re-check only units that uncommitted or unmerged git changes can affect.
    #[arg(long, conflicts_with = "selftest")]
    pub(super) changed: bool,
    /// Verify non-code COFF artifacts (vtables, globals/`.rdata`, `.pdata`/`.xdata` unwind metadata).
    #[arg(
        long,
        conflicts_with_all = ["selftest", "update", "accept", "float_audit"]
    )]
    pub(super) non_code: bool,
    /// Audit SSE/float `equivalent` functions under bit-exact IEEE-754 comparison (read-only).
    #[arg(
        long,
        conflicts_with_all = ["selftest", "update", "accept", "non_code"]
    )]
    pub(super) float_audit: bool,
    /// With `--float-audit`: recompile with `/fp:precise` and compare divergence rates against `/fp:fast`.
    #[arg(long, requires = "float_audit")]
    pub(super) fp_precise: bool,
    /// Output machine-readable JSON for diagnostic modes (`--non-code`, `--float-audit`).
    #[arg(long, conflicts_with = "selftest")]
    pub(super) json: bool,
}

/// Dispatches `verify` either to the daemon or in-process in standalone mode.
pub(super) fn run(args: VerifyArgs, ctx: &RunContext) -> Result<i32, Error> {
    if !ctx.standalone {
        submit_client_job(
            "verify",
            json!({
                "selftest": args.selftest,
                "names": args.names,
                "jobs": args.jobs,
                "seconds": args.seconds,
                "update": args.update,
                "reopen": args.reopen,
                "accept": args.accept,
                "changed": args.changed,
                "non_code": args.non_code,
                "float_audit": args.float_audit,
                "fp_precise": args.fp_precise,
                "json": args.json,
            }),
            ctx.detach,
        )
    } else if args.selftest {
        crate::systems::verify::selftest::run()
    } else {
        crate::systems::verify::command::run(
            &args.names,
            &crate::systems::verify::command::VerifyOptions {
                jobs: args.jobs,
                seconds: args.seconds,
                update: args.update,
                reopen: args.reopen,
                accept: args.accept,
                changed: args.changed,
                non_code: args.non_code,
                float_audit: args.float_audit,
                fp_precise: args.fp_precise,
                json: args.json,
            },
        )
    }
}
