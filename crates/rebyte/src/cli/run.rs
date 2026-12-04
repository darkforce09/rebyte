//! CLI `run` command dispatch (model-loop batch execution or daemon submission).

use super::RunContext;
use super::submit_job::submit_client_job;
use crate::Error;
use crate::systems::model_loop::{self, RunArgs};

/// Dispatches `run` either to the daemon or in-process in standalone mode.
pub(super) fn run(args: RunArgs, ctx: &RunContext) -> Result<i32, Error> {
    let options = args.options()?;
    if ctx.standalone {
        model_loop::run(&options)
    } else {
        submit_client_job("run", serde_json::to_value(&args)?, ctx.detach)
    }
}
