//! Runs the pinned Microsoft C/C++ compiler and demangler natively on Windows or through Wine, with an object cache.

mod compile;
pub mod toolset;
mod wine;

#[cfg(test)]
mod tests;

pub use compile::{
    MicroCompileRequest, cl_exe_sha256_cached, cleanup_scratch_obj, compile_batch_cached,
    compile_unit, compile_units_micro_batch, compute_portable_obj_cache_key,
    compute_portable_obj_cache_key_with, maybe_pch_flags, normalize_portable_flags,
    normalize_portable_rel_include, obj_cache_key, obj_cache_key_with, obj_cache_path,
    partition_stem_unique_batches, pch_cache_key, portable_obj_cache_key, transitive_includes,
};
pub use toolset::error_hints;
pub use toolset::{
    FLAGS, compile_arguments, compiler_bin, compiler_bin_for, compiler_error_hints,
    compiler_error_hints_with_source, default_flags_for, demangle, demangle_at, flush_undnames_db,
    load_undnames_db, msvc_system_include_dirs, native, native_with, parse_undname_output,
    parse_version, reset_undname_cache_for_test, split_flag_includes, toolset_for, version,
    version_at,
};
pub use wine::{
    Launcher, ensure_wineserver_warm_with, launcher, launcher_for, neutralize_vctip, run_tool,
    run_tool_in, run_tool_with, run_tool_with_timeout, warm_all_wine_shards, warm_wineserver,
    wine_shard_count,
};
