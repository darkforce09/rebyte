//! Reads the Ghidra analysis database of orig and shapes it for prompts and generators.

mod call_arity_census;
mod call_graph;
mod callee_context;
mod callee_summary;
mod class_layout;
mod database_access;
mod engine_header;
mod field_table;
mod mined_context;
mod names_as_data;
mod synthetic_functions;
mod verified_callees;
pub mod vtable_index;

pub use call_arity_census::{ArityCensus, arity_census_for, scan_caller_bytes};
pub use call_graph::{callees, function_metrics_map, ordered};
pub(crate) use callee_context::fun_refs;
pub use callee_context::{callee_context, callee_context_with_options, vtable_sibling_context};
pub use callee_summary::summarize_verified_body;
pub(crate) use class_layout::load_ghidra_layout_index;
pub use class_layout::{class_layout, class_layout_in, constructors, identifier};
pub use database_access::{
    GhidraFn, ghidra_functions, load_ghidra_functions, next_function_address, orig_image, pseudo_c,
    pseudo_c_batch, pseudo_c_batch_in, pseudo_c_in,
};
pub use engine_header::engine_header;
pub(crate) use field_table::field_accesses;
pub use field_table::{KNOWN_ENTITY_FIELDS, field_table, field_table_for};
pub use mined_context::{
    extracted_fields_for_class_in, format_inlined_helpers, format_inlined_helpers_in,
    format_mined_context,
};
pub use names_as_data::{
    NameHint, NameOrigin, format_name_comment, is_meaningful_symbol_name, name_hint,
    warm_names_as_data,
};
pub use synthetic_functions::{synthetic_reason, synthetic_reason_in, synthetic_reasons_batch};
pub use verified_callees::{
    VerifiedCallee, build_verified_callee, extract_cpp_signature, lookup_verified_callee,
    record_verified_callee, verified_vtable_slot_exemplars, warm_verified_callees,
};
pub use vtable_index::{
    GhidraVftableLookup, VftableIndex, VtableMap, cached_vtables_by_va, load_vftables,
};

#[cfg(test)]
mod tests;
