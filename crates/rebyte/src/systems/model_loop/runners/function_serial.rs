//! Serial per-function model loop: pattern generation shortcut, escalating model tries, and agent handoff.

use std::collections::HashMap;
use std::path::Path;

use super::super::stages::{
    Stage, StageContext, StageOutcome, StagePipeline, check_serial_candidate, function_listing,
    maybe_escalate_to_agent,
};
use super::super::state::{JobOptions, ResumedSession};
use super::attempt_loop::{
    AttemptEvalInput, AttemptEvalOutput, AttemptEvaluator, EscalationContext, run_escalation_loop,
};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data::orig_image;
use crate::engines::llm::catalog::Ladder;
use crate::engines::llm::work_files::{read_text, work_dir, write_text};
use crate::systems::pattern_generator;
use rebyte_core::units as recipe;

struct SerialEvaluator<'a> {
    unit: &'a mut recipe::UnitFile,
    address: u64,
    size: u64,
    relative: &'a str,
    source_path: &'a Path,
    raw_source: &'a str,
    options: &'a JobOptions,
    image: &'a OrigImage,
    baseline_identities: &'a mut HashMap<u64, String>,
}

impl AttemptEvaluator for SerialEvaluator<'_> {
    fn unit(&self) -> &recipe::UnitFile {
        self.unit
    }

    fn evaluate(&mut self, input: AttemptEvalInput<'_>) -> Result<AttemptEvalOutput, crate::Error> {
        let check = check_serial_candidate(
            self.unit,
            self.address,
            self.size,
            self.relative,
            self.source_path,
            self.raw_source,
            input.raw_code,
            input.updated_header,
            input.trial,
            input.attempt_number,
            input.pool,
            self.options,
            self.image,
            input.orig_kuna_c,
            self.baseline_identities,
        )?;
        Ok(AttemptEvalOutput {
            check,
            accepted_code: None,
            accepted_header: None,
        })
    }
}

/// Runs the model loop on one open function and returns its outcome label.
pub fn work_function(
    unit: &mut recipe::UnitFile,
    address: u64,
    size: u64,
    options: &JobOptions,
) -> Result<String, crate::Error> {
    let mut baseline = HashMap::new();
    let mut warm_session = None;
    work_function_with_baseline(
        unit,
        address,
        size,
        options,
        &mut baseline,
        &mut warm_session,
    )
}

struct PatternStage;

impl Stage for PatternStage {
    fn name(&self) -> &'static str {
        "pattern"
    }

    fn enabled(&self, ladder: &Ladder, _options: &JobOptions) -> bool {
        ladder.pattern.enabled
    }

    fn run(&mut self, ctx: &mut StageContext<'_>) -> Result<StageOutcome, crate::Error> {
        if let Some(state) = pattern_generator::try_generate_for_ladder(
            ctx.unit,
            ctx.address,
            ctx.size,
            ctx.baseline_identities,
        )? {
            return Ok(StageOutcome::Handled(state));
        }
        Ok(StageOutcome::Continue)
    }
}

struct ModelEscalationStage;

impl Stage for ModelEscalationStage {
    fn name(&self) -> &'static str {
        "model_escalation"
    }

    fn enabled(&self, ladder: &Ladder, _options: &JobOptions) -> bool {
        !ladder.steps.is_empty()
    }

    fn run(&mut self, ctx: &mut StageContext<'_>) -> Result<StageOutcome, crate::Error> {
        let work = work_dir()?;
        let folder = rebyte_core::workspace::unit_trials_in(&work, &ctx.unit.area, &ctx.unit.stem)
            .join(format!("{:x}", ctx.address));
        let relative = format!("src/{}/{}.cpp", ctx.unit.area, ctx.unit.stem);
        let root = rebyte_core::workspace::root()?;
        let source_path = ctx.unit.source_path(&root);
        let header_path = ctx.unit.header_path(&root);
        let image = orig_image()?;
        let (listing, references) = function_listing(&image, ctx.address, ctx.size)?;
        let raw_source = read_text(&source_path)?;
        let raw_header = read_text(&header_path)?;

        let esc_ctx = EscalationContext {
            address: ctx.address,
            size: ctx.size,
            folder: &folder,
            raw_header: &raw_header,
            raw_source: &raw_source,
            image: &image,
            listing: &listing,
            references: &references,
            options: ctx.options,
        };
        let mut evaluator = SerialEvaluator {
            unit: ctx.unit,
            address: ctx.address,
            size: ctx.size,
            relative: &relative,
            source_path: &source_path,
            raw_source: &raw_source,
            options: ctx.options,
            image: &image,
            baseline_identities: ctx.baseline_identities,
        };
        let done = run_escalation_loop(&mut evaluator, &esc_ctx, Some(ctx.warm_session))?;
        ctx.last_outcome.clone_from(&done.outcome);
        ctx.last_draft = done.last_step_draft;
        ctx.last_feedback = done.last_step_feedback;
        ctx.warm_carry = done.warm_carry;

        if matches!(
            done.outcome.as_str(),
            "identical" | "equivalent" | "not-covered" | "equivalent-out-of-time" | "stopped"
        ) {
            if ctx.options.ladder.pattern.clones
                && matches!(done.outcome.as_str(), "identical" | "equivalent")
            {
                let _ = pattern_generator::cascade_in_unit_clones(
                    ctx.unit,
                    ctx.address,
                    ctx.baseline_identities,
                );
            }
            return Ok(StageOutcome::Handled(done.outcome));
        }
        Ok(StageOutcome::Continue)
    }
}

struct AgentEscalationStage;

impl Stage for AgentEscalationStage {
    fn name(&self) -> &'static str {
        "agent_escalation"
    }

    fn enabled(&self, _ladder: &Ladder, options: &JobOptions) -> bool {
        options.agent
    }

    fn run(&mut self, ctx: &mut StageContext<'_>) -> Result<StageOutcome, crate::Error> {
        if let Some(agent_outcome) = maybe_escalate_to_agent(
            ctx.unit,
            ctx.address,
            ctx.size,
            ctx.options,
            &ctx.last_outcome,
            ctx.last_draft.as_deref(),
            ctx.last_feedback.as_deref(),
            ctx.warm_carry.take(),
            ctx.baseline_identities,
        )? {
            return Ok(StageOutcome::Handled(agent_outcome));
        }
        Ok(StageOutcome::Continue)
    }
}

pub(super) fn work_function_with_baseline(
    unit: &mut recipe::UnitFile,
    address: u64,
    size: u64,
    options: &JobOptions,
    baseline_identities: &mut HashMap<u64, String>,
    warm_session: &mut Option<ResumedSession>,
) -> Result<String, crate::Error> {
    if let Some(row) = unit.row(address)
        && !options.filter.wants(row)
    {
        return Ok(row.state.as_str().to_string());
    }
    let header_name = format!("{}/{}.h", unit.area, unit.stem);
    let root = rebyte_core::workspace::root()?;
    let source_path = unit.source_path(&root);
    if !source_path.exists() {
        write_text(&source_path, &format!("#include \"{header_name}\"\n"))?;
    }

    let mut pipeline = StagePipeline::new(vec![
        Box::new(PatternStage),
        Box::new(ModelEscalationStage),
        Box::new(AgentEscalationStage),
    ]);
    let mut ctx = StageContext {
        unit,
        address,
        size,
        options,
        baseline_identities,
        warm_session,
        last_outcome: "not-run".to_string(),
        last_draft: None,
        last_feedback: None,
        warm_carry: None,
    };
    pipeline.execute(&mut ctx)
}
