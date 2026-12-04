//! CLI `agent` (agent-session) command dispatch.

use super::RunContext;
use super::submit_job::submit_client_job;
use crate::Error;
use crate::systems::agent_session::{self, AgentArgs};

/// Dispatches agent-session runs either to the daemon or in-process in standalone mode.
pub(super) fn run(args: AgentArgs, ctx: &RunContext) -> Result<i32, Error> {
    let options = args.options()?;
    if ctx.standalone {
        agent_session::run_agent_batch(&options)
    } else {
        submit_client_job("agent", serde_json::to_value(&args)?, ctx.detach)
    }
}
