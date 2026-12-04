//! Config-driven composable [`Stage`] pipeline for per-function reconstruction.
//!
//! Each reconstruction phase (`PatternStage`, `ModelEscalationStage`, `AgentEscalationStage`)
//! implements [`Stage`] and is gated cleanly by the resolved [`Ladder`] and [`JobOptions`].

use std::collections::HashMap;

use super::super::state::{JobOptions, ResumedSession};
use crate::engines::llm::catalog::Ladder;
use crate::systems::session::WarmCarry;
use rebyte_core::units as recipe;

/// Outcome of executing one [`Stage`] on a target function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::systems::model_loop) enum StageOutcome {
    /// The stage resolved or halted work on this function under the returned outcome label.
    Handled(String),
    /// The stage did not finish the function; continue to the next enabled stage.
    Continue,
}

/// Mutable per-function context threaded across pipeline stages.
pub(in crate::systems::model_loop) struct StageContext<'a> {
    pub(in crate::systems::model_loop) unit: &'a mut recipe::UnitFile,
    pub(in crate::systems::model_loop) address: u64,
    pub(in crate::systems::model_loop) size: u64,
    pub(in crate::systems::model_loop) options: &'a JobOptions,
    pub(in crate::systems::model_loop) baseline_identities: &'a mut HashMap<u64, String>,
    pub(in crate::systems::model_loop) warm_session: &'a mut Option<ResumedSession>,
    pub(in crate::systems::model_loop) last_outcome: String,
    pub(in crate::systems::model_loop) last_draft: Option<String>,
    pub(in crate::systems::model_loop) last_feedback: Option<String>,
    pub(in crate::systems::model_loop) warm_carry: Option<WarmCarry>,
}

/// Composable reconstruction stage gated by the active [`Ladder`].
pub(in crate::systems::model_loop) trait Stage {
    fn name(&self) -> &'static str;
    fn enabled(&self, ladder: &Ladder, options: &JobOptions) -> bool;
    fn run(&mut self, ctx: &mut StageContext<'_>) -> Result<StageOutcome, crate::Error>;
}

/// Ordered sequence of [`Stage`]s executed for one target function until handled.
#[derive(Default)]
pub(in crate::systems::model_loop) struct StagePipeline {
    stages: Vec<Box<dyn Stage>>,
}

impl StagePipeline {
    /// Builds a pipeline from an ordered list of stages.
    pub(in crate::systems::model_loop) fn new(stages: Vec<Box<dyn Stage>>) -> Self {
        Self { stages }
    }

    /// Runs each enabled stage in order, returning the first [`StageOutcome::Handled`] label
    /// or `ctx.last_outcome` after all stages complete.
    pub(in crate::systems::model_loop) fn execute(
        &mut self,
        ctx: &mut StageContext<'_>,
    ) -> Result<String, crate::Error> {
        for stage in &mut self.stages {
            if !stage.enabled(&ctx.options.ladder, ctx.options) {
                continue;
            }
            if let StageOutcome::Handled(outcome) = stage.run(ctx)? {
                rebyte_core::job_context::emit_debug(format!(
                    "pipeline stage={} addr={:#x} handled={outcome}",
                    stage.name(),
                    ctx.address
                ));
                return Ok(outcome);
            }
        }
        Ok(ctx.last_outcome.clone())
    }
}
