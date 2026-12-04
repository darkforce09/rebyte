//! Single-file, batched `/MP`, and micro-batch coalesced compilation with content-addressed
//! `.obj` and precompiled header (`/Yc`/`/Yu`) caches.

mod batch_compile;
mod compile_coalescer;
pub(in crate::engines::msvc) mod object_cache;
mod pch;
mod portable_key;

pub use batch_compile::{cleanup_scratch_obj, compile_batch_cached, compile_unit};
pub use compile_coalescer::{MicroCompileRequest, compile_units_micro_batch};
pub use object_cache::{
    obj_cache_key, obj_cache_key_with, obj_cache_path, partition_stem_unique_batches,
    transitive_includes,
};
pub use pch::{maybe_pch_flags, pch_cache_key};
pub use portable_key::{
    cl_exe_sha256_cached, compute_portable_obj_cache_key, compute_portable_obj_cache_key_with,
    normalize_portable_flags, normalize_portable_rel_include, portable_obj_cache_key,
};
