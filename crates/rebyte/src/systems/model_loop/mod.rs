//! Per-function write, compile, check, and retry loop over the steps of a ladder.

mod fixers;
mod on_accepted;
mod runners;
mod stages;
mod state;

pub use crate::engines::llm::header_synthesis::prepare_header;
pub use crate::engines::llm::model_reply::{resolve_header_edit, resolve_session_header_edit};
pub use crate::engines::llm::prompts::{
    build_stateless_retry_prompt, compact_class_layout_for_target, compact_header_for_prompt,
    compact_header_for_target, compact_unit_source, compact_unit_source_preserving_decls,
    find_target_header_declaration,
};
pub use fixers::{
    MAX_NMREWRITE_DIFF_INSNS, MAX_NMREWRITE_VARIANTS, MIN_NMREWRITE_DIFF_INSNS, NmRewriteMatch,
    RewriteVariant, compiler_error_hints, compiler_error_hints_with_source,
    contains_hole_placeholder, diff_insn_count, divergence_hints, feedback_for,
    feedback_for_with_context, feedback_for_with_options, generate_nmrewrite_variants,
    generate_nmrewrite_variants_with_hints, hole_placeholder_refusal, inject_noinline,
    is_eligible_diff_distance, pre_compile_sanitize, raw_offsets, repair_no_build,
    sanitize_unit_code, try_nmrewrite_to_identical,
};
pub use runners::{commit_area, dependency_layers, run, work_function, work_unit};
pub(crate) use stages::{
    build_base_function_page_with_context, compute_match_pct, drive_warm_skeleton_fill,
    first_try_function_page_with_context, function_listing, maybe_append_kuna_obj_diff,
    maybe_prepare_phase_a_prompt, should_use_skeleton_split,
};
pub use state::{
    EventBus, EventSubscriber, HeaderCoordinator, Job, JobOptions, LoopEvent, PriorSummaries,
    RunArgs, RunOptions, find_header_dependents, global_event_bus, global_header_coordinator,
};

#[cfg(test)]
mod tests;
