//! Deterministic C++ class header synthesis from Ghidra RTTI, vtables, field accesses, and signatures, with LLM fallback.

mod class_header;
mod field_types;
mod llm_fallback;
mod member_signature;
mod reserved_names;
mod unit_header;
mod vtable_specs;

pub use class_header::{synthesize_header, synthesize_header_with_fields};
pub use llm_fallback::{
    HeaderPrepareOptions, build_header_page, header_may_need_model, prepare_header,
};
pub use member_signature::parse_member_signature;
pub use unit_header::{synthesize_header_for_unit, synthesize_header_without_llm};
pub use vtable_specs::{RawVtableGroup, VtableSpec, parse_vtable_specs};

#[cfg(test)]
mod tests;
