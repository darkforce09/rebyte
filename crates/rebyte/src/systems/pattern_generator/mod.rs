//! Deterministic pattern recognition and clone propagation for open functions without a model.

mod clones;
mod patterns;
mod runner;

use std::collections::BTreeMap;

use crate::engines::binary::orig_image::OrigImage;
use runner::decoded_insn;

pub use clones::{compute_open_cluster_sizes, record_accepted_clone, warm_clone_index, warm_index};
pub(crate) use runner::commit_accepted_with_clone;
pub use runner::decoded_insn::DecodedInsn;
pub use runner::{
    CACHE_META_LAST_GENERATOR_DIGEST, cascade_in_unit_clones, generator_digest, render_block,
    run_gen, try_generate_for_ladder,
};

/// Optional engine allocator global pointer configured as `target.mem_alloc_ptr`.
fn engine_mem_alloc_ptr() -> Option<u64> {
    rebyte_core::project::active().target.mem_alloc_ptr
}

/// Maximum function byte size inspected by pattern generation by default.
pub const DEFAULT_MAX_BYTES: u64 = 256;

/// Upper function byte size accepted by deterministic [`recognize`] pattern recognisers.
pub const MAX_RECOGNIZE_BYTES: u64 = 2048;

/// Upper function byte size accepted by T1/T2/T3 clone propagation (covers large templated
/// engine methods, serializers, and network message handlers up to 16 KiB).
pub const MAX_CLONE_BYTES: u64 = 16_384;

/// Whether the pattern stage runs: on unless the running ladder turns it off.
pub fn pattern_stage_on() -> bool {
    rebyte_core::job_context::stage_switches().pattern.enabled
}

/// Whether clone propagation runs: the pattern stage is on and the running
/// ladder keeps clones on.
pub fn clones_on() -> bool {
    pattern_stage_on() && rebyte_core::job_context::stage_switches().pattern.clones
}

/// One external symbol declaration required by a generated function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternDecl {
    /// Symbol token (`FUN_14...` or `DAT_14...`).
    pub symbol: String,
    /// Full C++ declaration line ending with `;` (e.g. `extern char DAT_142000000[];`).
    pub decl: String,
}

/// One deterministically recognised pattern or clone function candidate.
#[derive(Debug, Clone)]
pub struct GeneratedFn {
    /// Pattern or clone label (e.g. `"empty-void"`, `"clone-t1"`).
    pub pattern: &'static str,
    /// External declarations required by the generated body.
    pub decls: Vec<ExternDecl>,
    /// Optional helper type definition(s) (e.g. `struct L0_<hex> { ... };`).
    pub types: String,
    /// The `FUN_<hex>(...) { ... }` definition body (without `// ---- 0x...` marker).
    pub body: String,
}

/// Options for standalone pattern and clone generation.
#[derive(Debug, Clone)]
pub struct GenOptions {
    /// Maximum function size in bytes to consider.
    pub max_bytes: u64,
    /// Number of parallel worker threads for scanning and batched compilation.
    pub jobs: usize,
    /// Print recognised pattern counts without modifying source or unit files.
    pub dry_run: bool,
    /// Disable clone propagation and run pattern recognisers only.
    pub no_clones: bool,
}

impl Default for GenOptions {
    fn default() -> Self {
        Self {
            max_bytes: DEFAULT_MAX_BYTES,
            jobs: 8,
            dry_run: false,
            no_clones: false,
        }
    }
}

/// Summary counts returned by [`run_gen`].
#[derive(Debug, Clone, Default)]
pub struct GenSummary {
    /// Total functions recognised across patterns and clones.
    pub recognized: usize,
    /// Total bytes of recognised functions.
    pub recognized_bytes: u64,
    /// Functions recognised by deterministic pattern recognisers.
    pub pattern_recognized: usize,
    /// Functions recognised by clone propagation.
    pub clone_recognized: usize,
    /// Total generated functions verified and accepted.
    pub accepted: usize,
    /// Total bytes of accepted functions.
    pub accepted_bytes: u64,
    /// Accepted functions produced by deterministic pattern recognisers.
    pub pattern_accepted: usize,
    /// Accepted functions produced by clone propagation.
    pub clone_accepted: usize,
    /// Number of unit files updated on disk.
    pub units_updated: usize,
    /// Per-pattern `(count, bytes)` breakdown of recognised functions.
    pub by_pattern: BTreeMap<String, (usize, u64)>,
    /// Accepted generated functions written again to call their target through its own
    /// declaration.
    pub rewritten: usize,
    /// Recognised functions left open, as reason → sorted addresses.
    pub left_open: BTreeMap<String, Vec<u64>>,
}

/// Attempts deterministic pattern recognition for pre-decoded instructions of one function in `orig`.
pub fn recognize_decoded(
    orig: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    patterns::recognize_empty_void(address, insns)
        .or_else(|| patterns::recognize_const_return(orig, address, insns))
        .or_else(|| patterns::recognize_global_accessor(orig, address, insns))
        .or_else(|| patterns::recognize_tail_forward(orig, address, insns))
        .or_else(|| patterns::recognize_adjustor_thunk(orig, address, insns))
        .or_else(|| patterns::recognize_member_ptr_forward(orig, address, insns))
        .or_else(|| patterns::recognize_field_accessor(address, insns))
        .or_else(|| patterns::recognize_scalar_deleting_dtor(orig, address, insns))
        .or_else(|| patterns::recognize_rtti_type_chain(orig, address, insns))
        .or_else(|| patterns::recognize_nmma_ptr_match(orig, address, insns))
        .or_else(|| patterns::recognize_atomic_global_release(orig, address, insns))
        .or_else(|| patterns::recognize_ref_member_release(orig, address, insns))
        .or_else(|| patterns::recognize_alloc_vtable_ctor(orig, address, insns))
        .or_else(|| patterns::recognize_nmra_ref_ctor(orig, address, insns))
        .or_else(|| patterns::recognize_plain_copy_ctor(orig, address, insns))
        .or_else(|| patterns::recognize_plain_ctor(orig, address, insns))
        .or_else(|| patterns::recognize_init_thread_singleton(orig, address, insns))
        .or_else(|| patterns::recognize_composite_dtor(orig, address, insns))
        .or_else(|| patterns::recognize_composite_ctor(orig, address, insns))
}

/// Attempts deterministic pattern recognition for one function in `orig`.
pub fn recognize(orig: &OrigImage, address: u64, size: usize) -> Option<GeneratedFn> {
    if size == 0 || size as u64 > MAX_RECOGNIZE_BYTES {
        return None;
    }
    let insns = decoded_insn::decode(orig, address, size)?;
    recognize_decoded(orig, address, &insns)
}

#[cfg(test)]
mod tests;
