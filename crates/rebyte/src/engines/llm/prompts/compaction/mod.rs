//! Prompt compaction helpers for headers, class layouts, unit sources, and retry handoffs.

mod header_compaction;
mod insn_pre_hints;
mod layout_compaction;
mod loop_collapse;
mod retry_prompt;
mod source_compaction;

pub use header_compaction::{
    compact_header_for_prompt, compact_header_for_target, find_target_header_declaration,
};
pub use insn_pre_hints::dynamic_msvc_pre_hints;
pub use layout_compaction::{compact_class_layout_for_target, extract_relevant_vtable_slots};
pub use loop_collapse::{PSEUDOC_MIN_UNROLL_REPEATS, collapse_unrolled_pseudoc};
pub use retry_prompt::{build_stateless_retry_prompt, format_prior_step_summary};
pub use source_compaction::{
    PREFIX_SOURCE_MAX_CHARS, collect_target_symbols, compact_unit_source,
    compact_unit_source_for_prefix, compact_unit_source_preserving_decls,
    extract_omitted_callee_sections, extract_referenced_file_decls,
};
