//! Compiles one unit and decides each function's verdict and recorded state.

mod attempt_feedback;
mod compile;
mod function_identity;
mod object_check;
mod seed_diagnosis;
mod shadow_tu;
mod siblings;
mod source_check;
mod state_rules;

#[cfg(test)]
mod tests;

pub use super::check_types::{CheckConfig, FunctionCheck, RUNS, SECONDS, TIME_BUDGET};
pub use attempt_feedback::{
    divergence_hints, feedback_for, feedback_for_with_context, feedback_for_with_options,
};
pub use compile::{
    RetainedObj, compile_object, compile_object_retained, compile_object_retained_with_flags,
    compile_object_with_flags,
};
pub(in crate::systems::verify) use function_identity::demangle_coff;
pub use function_identity::function_identities;
pub(in crate::systems::verify) use object_check::checked_size;
pub use object_check::{judge_coff, judge_coff_with_seconds};
pub use seed_diagnosis::diagnose_coff_seed;
pub use shadow_tu::{SHADOW_TU_MIN_BYTES, build_shadow_source};
pub use siblings::{
    SiblingCheckResult, check_settled_siblings, check_settled_siblings_for_target,
    demangle_fun_overloads, preflight_settled_baseline,
};
pub use source_check::{judge, judge_with_flags, judge_with_flags_and_seconds, judge_with_seconds};
pub use state_rules::{holds, parse_waiver, state_for};
