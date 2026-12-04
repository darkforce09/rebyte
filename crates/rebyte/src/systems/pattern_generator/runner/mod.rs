//! Pattern and clone generation execution runners, instruction decoder, compile isolation, and block rendering.

mod bulk_run;
mod bulk_unit;
mod compile_isolation;
pub(super) mod decoded_insn;
mod dependents;
mod digest;
pub(super) mod header_patch;
mod render_block;
mod single_function;
mod unit_files;

pub use bulk_run::run_gen;
#[cfg(test)]
pub(super) use bulk_unit::verdict_reason;
#[cfg(test)]
pub(super) use dependents::{targets_first, without_sections};
pub use digest::{CACHE_META_LAST_GENERATOR_DIGEST, generator_digest};
#[cfg(test)]
pub(super) use header_patch::{extract_member_decl_from_body, patch_member_header_decl};
#[cfg(test)]
pub(super) use render_block::defines_free_function;
pub use render_block::render_block;
pub use single_function::{cascade_in_unit_clones, try_generate_for_ladder};
pub(crate) use unit_files::commit_accepted_with_clone;
