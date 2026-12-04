//! Inputs, outputs and the evaluator hook of the shared escalation loop, and its cached
//! function page.

use std::path::Path;

use super::super::stages::{
    BaseFunctionPage, CandidateCheck, build_base_function_page_with_context,
    with_prior_step_summary,
};
use super::super::state::{JobOptions, ResumedSession, WarmSessionLimits, warm_session_limits};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::llm::catalog::{self, LadderStep, Profile};
use crate::systems::session::WarmCarry;
use crate::systems::verify::emulation_check::DivergenceKind;
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;

/// Immutable function-level inputs shared across all escalation steps and retries.
pub(super) struct EscalationContext<'a> {
    pub(super) address: u64,
    pub(super) size: u64,
    pub(super) folder: &'a Path,
    pub(super) raw_header: &'a str,
    pub(super) raw_source: &'a str,
    pub(super) image: &'a OrigImage,
    pub(super) listing: &'a str,
    pub(super) references: &'a [u64],
    pub(super) options: &'a JobOptions,
}

/// Per-attempt inputs handed to the serial or parallel candidate evaluator.
pub(super) struct AttemptEvalInput<'a> {
    pub(super) raw_code: &'a str,
    pub(super) updated_header: Option<&'a str>,
    pub(super) trial: &'a Path,
    pub(super) attempt_number: u64,
    pub(super) pool: &'a str,
    pub(super) orig_kuna_c: Option<&'a str>,
}

/// Evaluation result returned by a serial or parallel candidate evaluator.
pub(super) struct AttemptEvalOutput {
    pub(super) check: CandidateCheck,
    pub(super) accepted_code: Option<String>,
    pub(super) accepted_header: Option<String>,
}

/// Mode-specific candidate evaluation hook implemented by serial and parallel runners.
pub(super) trait AttemptEvaluator {
    fn unit(&self) -> &recipe::UnitFile;
    fn evaluate(&mut self, input: AttemptEvalInput<'_>) -> Result<AttemptEvalOutput, crate::Error>;
}

/// Final outcome after finishing or short-circuiting the escalation loop for one function.
pub(super) struct EscalationOutcome {
    pub(super) outcome: String,
    pub(super) timed_out: bool,
    pub(super) accepted_code: Option<String>,
    pub(super) accepted_header: Option<String>,
    pub(super) last_step_draft: Option<String>,
    pub(super) last_step_feedback: Option<String>,
    pub(super) warm_carry: Option<WarmCarry>,
}

/// Renders the function page once per function (built for `profile`) and adds the prior
/// step's summary.
pub(super) fn render_cached_page(
    base_page: &mut Option<BaseFunctionPage>,
    unit: &recipe::UnitFile,
    ctx: &EscalationContext<'_>,
    profile: &Profile,
    prior_step_summary: Option<&str>,
) -> Result<(String, String, Option<String>), crate::Error> {
    if base_page.is_none() {
        *base_page = Some(build_base_function_page_with_context(
            unit,
            ctx.address,
            ctx.size,
            profile,
            ctx.raw_header,
            ctx.raw_source,
            ctx.image,
            ctx.listing,
            ctx.references,
            &ctx.options.ladder.context,
        )?);
    }
    let cached = base_page.as_ref().expect("cached base page");
    Ok((
        with_prior_step_summary(&cached.text, prior_step_summary),
        cached.attribution_json.clone(),
        cached.orig_kuna_c.clone(),
    ))
}

/// Passive cross-step accumulator carried across ladder steps for one target function.
pub(super) struct LoopCarry {
    pub(super) outcome: String,
    pub(super) last_divergence: Option<DivergenceKind>,
    pub(super) attempt_number: u64,
    pub(super) last_step_draft: Option<String>,
    pub(super) last_step_feedback: Option<String>,
    pub(super) prior_step_summary: Option<String>,
    pub(super) base_page: Option<BaseFunctionPage>,
    pub(super) page_profile: Profile,
    pub(super) warm_limits: WarmSessionLimits,
    pub(super) difficulty: Option<f64>,
    pub(super) warm_carry: Option<WarmCarry>,
}

impl LoopCarry {
    pub(super) fn new(steps: &[&LadderStep], address: u64) -> Self {
        let page_profile = steps
            .first()
            .map_or(catalog::GLOBAL, |step| catalog::resolve(&step.model));
        let warm_limits = warm_session_limits(&page_profile);
        let difficulty = crate::engines::ghidra_data::function_metrics_map()
            .ok()
            .and_then(|m| m.get(&address).map(|r| r.difficulty));
        Self {
            outcome: "not-run".to_string(),
            last_divergence: None,
            attempt_number: 0,
            last_step_draft: None,
            last_step_feedback: None,
            prior_step_summary: None,
            base_page: None,
            page_profile,
            warm_limits,
            difficulty,
            warm_carry: None,
        }
    }

    pub(super) fn finish(
        self,
        outcome: String,
        timed_out: bool,
        accepted_code: Option<String>,
        accepted_header: Option<String>,
    ) -> EscalationOutcome {
        EscalationOutcome {
            outcome,
            timed_out,
            accepted_code,
            accepted_header,
            last_step_draft: self.last_step_draft,
            last_step_feedback: self.last_step_feedback,
            warm_carry: self.warm_carry,
        }
    }
}

/// Passive per-step retry session state owned by one ladder step.
pub(super) struct StepState<'a> {
    pub(super) step_idx: usize,
    pub(super) stage: &'a str,
    pub(super) model: String,
    pub(super) profile: Profile,
    pub(super) reuses_warm_session: bool,
    pub(super) using_warm: bool,
    pub(super) prev_warm_fns: usize,
    pub(super) last_turn_context_tokens: u64,
    pub(super) session: Option<String>,
    pub(super) page: String,
    pub(super) prompt: String,
    pub(super) prior_outcomes: Vec<String>,
    pub(super) step_last_draft: String,
    pub(super) step_last_feedback: String,
    pub(super) active_header: Option<String>,
    pub(super) step_had_header: bool,
    pub(super) pool: String,
    pub(super) context_providers_json: Option<String>,
    pub(super) orig_kuna_c: Option<String>,
}

pub(super) enum ReplyErrorFlow {
    Continue,
    BreakStep,
}

pub(super) struct AttemptDecision {
    pub(super) outcome: String,
    pub(super) result: judge::FunctionCheck,
    pub(super) accepted_code: Option<String>,
    pub(super) accepted_header: Option<String>,
    pub(super) attempt_updated_header: Option<String>,
    pub(super) try_feedback: Option<String>,
    pub(super) abort_escalation: bool,
}

pub(super) fn clear_warm(warm_session: &mut Option<&mut Option<ResumedSession>>) {
    if let Some(ws) = warm_session.as_deref_mut() {
        *ws = None;
    }
}
