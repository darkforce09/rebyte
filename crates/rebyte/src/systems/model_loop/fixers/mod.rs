//! Re-export facade for pre-compile guards/fixups, diff-aimed near-miss micro-rewriting,
//! compiler error hints, and checker feedback.

mod nmrewrite;
mod nmrewrite_rules;
mod nmrewrite_scan;

pub use crate::engines::llm::model_reply::{
    ExternClash, apply_reconcile, contains_hole_placeholder, forbidden_symbol_macro,
    hole_placeholder_refusal, inject_noinline, inspect_same_tu_extern_clash,
    is_unfixable_target_hard_clash, pre_compile_sanitize, raw_offsets, repair_no_build,
    sanitize_unit_code,
};
pub use crate::engines::msvc::error_hints::{
    compiler_error_hints, compiler_error_hints_with_source,
};
pub use crate::systems::verify::unit_check::{
    divergence_hints, feedback_for, feedback_for_with_context, feedback_for_with_options,
};
pub use nmrewrite::{
    MAX_NMREWRITE_DIFF_INSNS, MAX_NMREWRITE_VARIANTS, MIN_NMREWRITE_DIFF_INSNS, NmRewriteMatch,
    RewriteVariant, diff_insn_count, generate_nmrewrite_variants,
    generate_nmrewrite_variants_with_hints, is_eligible_diff_distance, try_nmrewrite_to_identical,
};
