//! Multi-turn tool-using agent session for a single hard function and standalone batch runner.

mod session;
mod tools;

use clap::Args;
use clap::builder::RangedU64ValueParser;
use serde::{Deserialize, Serialize};

use crate::engines::llm::catalog::{Ladder, LadderSelection, ModelRef};
use crate::systems::selection::Selection;

pub(crate) use session::{AgentPageInputs, render_agent_page};
pub use session::{BestAttempt, run_agent_batch, run_agent_session, run_agent_session_with_warm};
pub use tools::{ToolCall, parse_tool_calls, tool_data, tool_disasm, tool_read_file};

/// Configuration for running an interactive agent session on a single function.
#[derive(Debug, Clone)]
pub struct AgentOptions {
    pub budget: u64,
    pub park_on_exhaust: bool,
    pub model: ModelRef,
    pub deadline: Option<f64>,
    pub token_budget: Option<u64>,
    pub calls_offset: u64,
}

/// Arguments of `rebyte agent`, parsed by clap and carried unchanged as the job's parameters.
#[derive(Args, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentArgs {
    #[command(flatten)]
    #[serde(flatten)]
    pub selection: Selection,
    #[command(flatten)]
    #[serde(flatten)]
    pub ladder: LadderSelection,
    /// Max checker runs per function (default: the ladder's agent budget).
    #[arg(long, value_name = "N", value_parser = RangedU64ValueParser::<u64>::new().range(1..))]
    pub budget: Option<u64>,
    /// Units worked at the same time.
    #[arg(long, value_name = "N", default_value_t = 1, value_parser = RangedU64ValueParser::<usize>::new().range(1..))]
    pub jobs: usize,
    /// Stop starting new work after this long.
    #[arg(long)]
    pub hours: Option<f64>,
    /// Stop after this many output tokens.
    #[arg(long)]
    pub token_budget: Option<u64>,
    /// Keep functions `open` instead of marking `parked` when the budget expires (the ladder's
    /// `park_on_exhaust` off has the same effect).
    #[arg(long)]
    pub no_park: bool,
}

impl AgentArgs {
    /// The batch these arguments describe, its ladder checked against the catalog.
    pub fn options(&self) -> Result<AgentBatchOptions, crate::Error> {
        let mut ladder = self.ladder.resolve_active()?;
        if let Some(budget) = self.budget {
            ladder.agent.budget = budget;
        }
        ladder.agent.park_on_exhaust &= !self.no_park;
        Ok(AgentBatchOptions {
            selection: self.selection.clone(),
            ladder,
            jobs: self.jobs,
            hours: self.hours,
            token_budget: self.token_budget,
        })
    }
}

/// Configuration for running a standalone batch of agent sessions across units.
#[derive(Debug, Clone)]
pub struct AgentBatchOptions {
    pub selection: Selection,
    /// The `agent` stage (model, budget, park-on-exhaust), header tries and stage switches
    /// come from this ladder; headers are written by the agent model.
    pub ladder: Ladder,
    pub jobs: usize,
    pub hours: Option<f64>,
    pub token_budget: Option<u64>,
}

#[cfg(test)]
mod tests;
