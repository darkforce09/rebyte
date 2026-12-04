//! Prompt templates, small-model checklist, placeholder rendering, compaction, and cache-prefix splitting.

mod compaction;
mod templates;

pub use compaction::{
    PREFIX_SOURCE_MAX_CHARS, PSEUDOC_MIN_UNROLL_REPEATS, build_stateless_retry_prompt,
    collapse_unrolled_pseudoc, collect_target_symbols, compact_class_layout_for_target,
    compact_header_for_prompt, compact_header_for_target, compact_unit_source,
    compact_unit_source_for_prefix, compact_unit_source_preserving_decls, dynamic_msvc_pre_hints,
    extract_omitted_callee_sections, extract_referenced_file_decls, extract_relevant_vtable_slots,
    find_target_header_declaration, format_prior_step_summary,
};
pub use templates::{
    AGENT_PAGE, AGENT_SYSTEM, AGY_AGENT_GUARD, AGY_CODE_BLOCKS_GUARD, GEMMA_GUIDE, HEADER_PAGE,
    MUSE_AGENT_GUARD, MUSE_CODE_BLOCKS_GUARD, PAGE, SYSTEM, render, split_for_system_cache,
};

#[cfg(test)]
mod tests;
