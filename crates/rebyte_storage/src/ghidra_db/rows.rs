//! Typed row structs returned by read-only Ghidra database queries and builds.

/// Row from the Ghidra `functions` table (including `pseudo_c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhidraFunctionRow {
    pub address: u64,
    pub rva: u64,
    pub name: String,
    pub bytes: u64,
    pub owner: String,
    pub attribution: String,
    pub file: String,
    pub status: String,
    pub callers_count: u64,
    pub pseudo_c: String,
}

/// Lightweight metadata row from `ghidra.functions` (omits `pseudo_c` for bulk loads).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhidraFunctionMeta {
    pub address: u64,
    pub rva: u64,
    pub name: String,
    pub bytes: u64,
    pub owner: String,
    pub attribution: String,
    pub file: String,
    pub status: String,
    pub callers_count: u64,
}

/// One slot in a class vtable (`ghidra.vtable_slots`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhidraVtableSlot {
    pub slot: u64,
    pub function_va: u64,
    pub function_rva: u64,
    pub function: String,
}

/// One class vtable (`ghidra.vtables` joined with `ghidra.vtable_slots`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhidraVtable {
    pub id: i64,
    pub class_name: String,
    pub vftable_va: u64,
    pub vftable_rva: u64,
    pub this_offset: u64,
    pub slots: Vec<GhidraVtableSlot>,
}

/// Row from `ghidra.rtti_classes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhidraRttiClass {
    pub class_name: String,
    pub type_descriptor_va: u64,
    pub num_bases: u64,
    pub direct_bases: String,
    pub ancestors: u64,
    pub vftables_summary: String,
    pub attributed_functions: u64,
    pub file: String,
}

/// Row from `ghidra.rtti_tree`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhidraRttiTreeLine {
    pub line_no: u64,
    pub indent: u64,
    pub text: String,
}

/// One string referenced by a function in `analysis.db` (`strings` joined with `string_refs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhidraStringRef {
    pub va: u64,
    pub kind: String,
    pub text: String,
    pub fn_ref_count: u64,
}

/// One SQF scripting command registration mined from `InitModuleGameState*` (`sqf_commands`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhidraSqfCommand {
    pub command_name: String,
    pub arity_kind: String,
    pub handler_va: u64,
    pub ret_type_va: Option<u64>,
    pub left_type_va: Option<u64>,
    pub right_type_va: Option<u64>,
    pub docstring: String,
    pub example: String,
    pub category: String,
}

/// One parsed enclosing C++ method signature mined from an RTTI lambda/local-class descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhidraRttiLambda {
    pub lambda_class: String,
    pub enclosing_sig: String,
    pub enclosing_class: String,
    pub is_const: bool,
    pub is_template: bool,
}

/// One deterministically extracted serialization/config field offset binding (`extracted_fields`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhidraExtractedField {
    pub class_name: String,
    pub offset: u64,
    pub field_name: String,
    pub field_type: String,
    pub default_value: String,
    pub origin: String,
    pub source_va: u64,
}

/// Precomputed structural complexity metrics for one function (`function_metrics`).
#[derive(Debug, Clone, PartialEq)]
pub struct GhidraFunctionMetrics {
    pub address: u64,
    pub pseudo_lines: u32,
    pub branch_count: u32,
    pub loop_count: u32,
    pub vcall_count: u32,
    pub lock_count: u32,
    pub field_offsets: u32,
    pub has_float_sse: bool,
    pub has_rstringb: bool,
    pub difficulty: f64,
}

/// Summary statistics returned by [`super::build_ghidra_db`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GhidraBuildStats {
    pub functions: usize,
    pub pseudo_c_attached: usize,
    pub callees: usize,
    pub vtables: usize,
    pub vtable_slots: usize,
    pub rtti_classes: usize,
    pub rtti_tree_lines: usize,
    pub data_references: usize,
    pub strings: usize,
    pub string_refs: usize,
    pub rtti_inheritance: usize,
    pub rtti_lambdas: usize,
    pub sqf_commands: usize,
    pub extracted_fields: usize,
    pub function_metrics: usize,
    pub inlined_runs: usize,
}
