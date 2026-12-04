//! CLI `sweep` command dispatch (band progress table or band sweep job).

use super::RunContext;
use super::submit_job::submit_client_job;
use crate::Error;
use crate::systems::band_sweep::{self, SweepArgs};

/// Dispatches `sweep` sub-actions (`list` or a size-band sweep).
pub(super) fn run(args: SweepArgs, ctx: &RunContext) -> Result<i32, Error> {
    if args.phase == "list" {
        return band_sweep::show_table();
    }
    let options = args.options()?;
    if ctx.standalone {
        band_sweep::run(&options)
    } else {
        submit_client_job("sweep", serde_json::to_value(&args)?, ctx.detach)
    }
}
