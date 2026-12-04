//! Read-only Ghidra analysis database (`analysis.db`): builder, static miners, scoped query
//! handle, and row types.

mod build;
mod classes;
mod functions;
mod mining_patterns;
mod mining_pseudoc;
mod mining_queries;
mod mining_rtti;
mod mining_strings;
mod queries;
mod rows;

pub use build::{build_ghidra_db, ghidra_db_matches_pin};
pub(crate) use mining_pseudoc::mine_pseudoc_tables;
pub(crate) use mining_rtti::mine_rtti_tables;
pub use queries::Ghidra;
pub use rows::{
    GhidraBuildStats, GhidraExtractedField, GhidraFunctionMeta, GhidraFunctionMetrics,
    GhidraFunctionRow, GhidraRttiClass, GhidraRttiLambda, GhidraRttiTreeLine, GhidraSqfCommand,
    GhidraStringRef, GhidraVtable, GhidraVtableSlot,
};
