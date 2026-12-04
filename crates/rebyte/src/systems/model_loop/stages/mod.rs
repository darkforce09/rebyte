//! Per-attempt model-loop stages: prompt rendering, candidate verification, timeout retries, reporting, and agent handoff.

mod agent_escalation;
pub(crate) mod c2_hints;
pub(crate) mod context_providers;
mod continuation_page;
mod function_check;
mod function_page;
mod pipeline;
mod serial_commit;
pub(crate) mod skeleton_split;
mod timeout_retry;
mod try_report;

pub(super) use agent_escalation::maybe_escalate_to_agent;
pub(crate) use context_providers::{
    BaseFunctionPage, compute_match_pct, format_diff_summary_json, maybe_append_kuna_obj_diff,
};
pub(super) use continuation_page::{
    build_continuation_prompt, build_cross_unit_continuation_prompt,
};
pub(super) use function_check::{CandidateCheck, check_serial_candidate};
pub(super) use function_page::with_prior_step_summary;
#[cfg(test)]
pub(super) use function_page::{build_base_function_page, prefix_sections_for_unit};
pub(crate) use function_page::{
    build_base_function_page_with_context, first_try_function_page_with_context, function_listing,
};
pub(super) use pipeline::{Stage, StageContext, StageOutcome, StagePipeline};
pub(crate) use skeleton_split::{
    drive_warm_skeleton_fill, maybe_prepare_phase_a_prompt, should_use_skeleton_split,
};
pub(super) use timeout_retry::maybe_retry_timed_out_candidate;
pub(super) use try_report::{divergence_kind, record_and_report_try, unsolved_outcome};
