//! Parses model replies into unit code and header edits, applies header patches, and runs pre-compile fixups and guards.

mod auto_repair;
mod auto_repair_rules;
mod extern_guard;
mod header_edit;
mod header_field_directive;
mod header_patch;
mod hole_guard;
mod raw_offset_guard;
mod reply_blocks;
mod text_scan;
mod unit_code_fixups;

pub use auto_repair::{AutoRepairOutcome, pre_compile_sanitize, repair_no_build};
pub use extern_guard::{
    ExternClash, apply_reconcile, inspect_same_tu_extern_clash, is_unfixable_target_hard_clash,
    rewrite_stale_extern,
};
pub use header_edit::{resolve_header_edit, resolve_session_header_edit};
pub use header_field_directive::{apply_header_fields, msvc_x64_type_size};
pub use header_patch::{apply_header_patch, apply_header_patch_with_fallback};
pub use hole_guard::{
    contains_hole_placeholder, find_hole_placeholder, find_skeleton_hole_markers,
    hole_placeholder_refusal,
};
pub use raw_offset_guard::{forbidden_symbol_macro, raw_offsets};
pub use reply_blocks::{blocks_of, blocks_of_with_patch};
pub(crate) use text_scan::contains_whole_word;
pub use unit_code_fixups::{inject_noinline, sanitize_unit_code};

/// Marker inserted into compacted prompts when unrelated non-virtual `FUN_`
/// member declarations are folded; full `// HEADER` replies containing this
/// marker are rejected so models cannot accidentally drop omitted declarations.
pub const OMITTED_NON_VIRTUAL_MARKER: &str = "other non-virtual FUN_";

/// Header update emitted by a model alongside `// UNIT`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderEdit {
    /// Complete replacement header (`// HEADER`).
    Full(String),
    /// Targeted `<<<<<<< SEARCH` / `=======` / `>>>>>>> REPLACE` patch (`// HEADER_PATCH`).
    Patch(String),
    /// Declarative `FIELD <Class> 0x<off> <type> <name>;` / `METHOD` edits (`// HEADER_FIELDS`).
    Fields(String),
}

#[cfg(test)]
mod tests;
