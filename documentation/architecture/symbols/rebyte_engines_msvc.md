# Symbols — `rebyte_engines_msvc`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/engines/msvc/compile/batch_compile.rs` | 26 | `fn` | `compile_batch_cached` | `pub` | Pre-compiles uncached `.cpp` files into the content-addressed `.obj` cache using |
| `crates/rebyte/src/engines/msvc/compile/batch_compile.rs` | 158 | `fn` | `cleanup_scratch_obj` | `pub` | Removes a scratch `.obj` file if (and only if) it resides under `.rebyte/tmp/compile/`, |
| `crates/rebyte/src/engines/msvc/compile/batch_compile.rs` | 171 | `fn` | `compile_unit` | `pub` | Compiles one translation unit to an object file in `.rebyte/tmp/compile/`; returns it |
| `crates/rebyte/src/engines/msvc/compile/compile_coalescer.rs` | 21 | `struct` | `MicroCompileRequest` | `pub` | One candidate translation unit submitted to [`compile_units_micro_batch`]. |
| `crates/rebyte/src/engines/msvc/compile/compile_coalescer.rs` | 29 | `fn` | `compile_units_micro_batch` | `pub` | Compiles `requests` that all share `(includes, flags)` using a single `cl.exe /MP` invocation |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 18 | `struct` | `ParsedSourceFile` | `pub(super)` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 24 | `struct` | `CachedParsedFile` | `private` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 31 | `struct` | `ParsedSourceCache` | `pub(in crate::engines::msvc)` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 38 | `fn` | `new` | `pub(in crate::engines::msvc)` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 46 | `fn` | `next_tick` | `private` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 51 | `fn` | `get` | `private` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 70 | `fn` | `insert` | `private` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 103 | `fn` | `evict_oldest_quarter` | `private` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 146 | `fn` | `normalize_include_target` | `pub(in crate::engines::msvc)` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 154 | `fn` | `parse_include_directive` | `private` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 179 | `fn` | `is_ephemeral_trial_path` | `private` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 188 | `fn` | `parsed_source_file_canonical` | `pub(super)` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 235 | `fn` | `resolve_include` | `pub(super)` |  |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 260 | `fn` | `transitive_includes` | `pub` | Returns all files transitively `#include`d by `source` (canonicalized) or `None` |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 289 | `fn` | `compiler_stamp` | `pub(in crate::engines::msvc)` | Returns the cached size-and-mtime stamp of the pinned `cl.exe` binary. |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 307 | `fn` | `system_include_stamp` | `pub(in crate::engines::msvc)` | Returns the cached semicolon-joined stamp of the system MSVC/SDK include folders. |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 321 | `fn` | `obj_cache_key_inner` | `pub(in crate::engines::msvc)` | Computes the SHA-256 object cache key for `source`, its transitive includes, and `flags`. |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 379 | `fn` | `obj_cache_key_with` | `pub` | Content-addressed `.obj` cache key over an explicit `compiler_tag`, `flags`, `source`, and |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 389 | `fn` | `obj_cache_key` | `pub` | Computes the `.obj` cache key for `source`, `includes`, and `flags` using the pinned compiler. |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 401 | `fn` | `obj_cache_path` | `pub` | Returns the on-disk `.obj` cache path under `.rebyte/cache/objs/` for `key`. |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 408 | `fn` | `store_obj_cache` | `pub(in crate::engines::msvc)` | Atomically stores `src_obj` into the object cache under `key`. |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 437 | `fn` | `partition_stem_unique_batches` | `pub` | Splits `(source, extra)` items into batches of at most `max_batch` where no two files |
| `crates/rebyte/src/engines/msvc/compile/object_cache.rs` | 467 | `fn` | `quote_rsp_arg` | `pub(in crate::engines::msvc)` | Quotes one argument for an MSVC `@args.rsp` response file using Windows command-line rules. |
| `crates/rebyte/src/engines/msvc/compile/pch.rs` | 22 | `fn` | `pch_build_lock` | `private` |  |
| `crates/rebyte/src/engines/msvc/compile/pch.rs` | 34 | `fn` | `pch_cache_key` | `pub` | Computes the deterministic content-addressed PCH cache key for `(flags, engine.h)`. |
| `crates/rebyte/src/engines/msvc/compile/pch.rs` | 54 | `fn` | `maybe_pch_flags` | `pub` | Ensures the shared `engine/engine.h` PCH exists for `(flags, includes)` when |
| `crates/rebyte/src/engines/msvc/compile/pch.rs` | 82 | `fn` | `build_pch` | `private` |  |
| `crates/rebyte/src/engines/msvc/compile/portable_key.rs` | 32 | `fn` | `cl_exe_sha256_cached` | `pub` | Computes and memoizes the lowercase hex SHA-256 of the compiler binary at `cl_path`. |
| `crates/rebyte/src/engines/msvc/compile/portable_key.rs` | 60 | `fn` | `normalize_portable_flags` | `pub` | Normalizes compiler flags into a deterministic, cross-OS canonical list: |
| `crates/rebyte/src/engines/msvc/compile/portable_key.rs` | 90 | `fn` | `normalize_portable_rel_include` | `pub` | Normalizes a relative or host-prefixed include path into a portable lowercase `/`-separated |
| `crates/rebyte/src/engines/msvc/compile/portable_key.rs` | 104 | `fn` | `strip_drive_prefix` | `private` |  |
| `crates/rebyte/src/engines/msvc/compile/portable_key.rs` | 119 | `fn` | `portable_obj_cache_key` | `pub` | Computes the deterministic cross-OS SHA-256 portable `.obj` cache key from content-only inputs: |
| `crates/rebyte/src/engines/msvc/compile/portable_key.rs` | 174 | `fn` | `compute_portable_obj_cache_key_with` | `pub` | Computes a portable cross-OS `.obj` cache key for `source`, its transitive local `#include`s, |
| `crates/rebyte/src/engines/msvc/compile/portable_key.rs` | 239 | `fn` | `portable_content_digest` | `private` | Computes a CRLF-normalized SHA-256 digest so Linux (`\n`) and Windows (`\r\n`) checkouts |
| `crates/rebyte/src/engines/msvc/compile/portable_key.rs` | 259 | `fn` | `compute_portable_obj_cache_key` | `pub` | Computes the portable cross-OS `.obj` cache key for `source`, `includes`, and `flags` using the |
| `crates/rebyte/src/engines/msvc/toolset/compile_arguments.rs` | 10 | `fn` | `native` | `pub` | Converts `path` to the format expected by the MSVC compiler (mapping Unix root to `Z:` under Wine). |
| `crates/rebyte/src/engines/msvc/toolset/compile_arguments.rs` | 15 | `fn` | `native_with` | `pub` | Converts `path` for native Windows (`windows = true`) or Wine `Z:` drive paths (`windows = false`). |
| `crates/rebyte/src/engines/msvc/toolset/compile_arguments.rs` | 27 | `fn` | `msvc_system_include_dirs` | `pub` | System include directories from the pinned MSVC toolset and Windows SDK |
| `crates/rebyte/src/engines/msvc/toolset/compile_arguments.rs` | 98 | `fn` | `split_flag_includes` | `pub` | Splits `/I<dir>` / `-I<dir>` tokens out of `flags` into resolved include paths |
| `crates/rebyte/src/engines/msvc/toolset/compile_arguments.rs` | 131 | `fn` | `has_debug_info_flag` | `pub(in crate::engines::msvc)` | Returns `true` when `flags` already specifies a CodeView/PDB debug-info switch. |
| `crates/rebyte/src/engines/msvc/toolset/compile_arguments.rs` | 141 | `fn` | `compile_arguments` | `pub` | Builds the `cl.exe` argument list for compiling `source` to `obj_name`. |
| `crates/rebyte/src/engines/msvc/toolset/demangle.rs` | 11 | `struct` | `DbUndnameCache` | `private` |  |
| `crates/rebyte/src/engines/msvc/toolset/demangle.rs` | 20 | `fn` | `undname_caches` | `private` |  |
| `crates/rebyte/src/engines/msvc/toolset/demangle.rs` | 24 | `fn` | `canonical_db_key` | `private` |  |
| `crates/rebyte/src/engines/msvc/toolset/demangle.rs` | 36 | `fn` | `cache_for_db` | `private` |  |
| `crates/rebyte/src/engines/msvc/toolset/demangle.rs` | 58 | `fn` | `parse_undname_output` | `pub` | Parses `(decorated, declaration)` pairs from `undname.exe` stdout text. |
| `crates/rebyte/src/engines/msvc/toolset/demangle.rs` | 81 | `fn` | `load_undnames_db` | `pub` | Loads all cached demangled symbols from `rebyte.db` (empty map if the DB is missing or unreadable). |
| `crates/rebyte/src/engines/msvc/toolset/demangle.rs` | 92 | `fn` | `flush_undnames_db` | `pub` | Upserts a batch of `(decorated, declaration)` entries into `rebyte.db`'s `undname` table. |
| `crates/rebyte/src/engines/msvc/toolset/demangle.rs` | 101 | `fn` | `ensure_undname_loaded` | `private` |  |
| `crates/rebyte/src/engines/msvc/toolset/demangle.rs` | 126 | `fn` | `collect_missing` | `private` |  |
| `crates/rebyte/src/engines/msvc/toolset/demangle.rs` | 143 | `fn` | `demangle` | `pub` | Demangles MSVC-decorated C++ names using `undname.exe`, backed by the in-memory and SQLite cache. |
| `crates/rebyte/src/engines/msvc/toolset/demangle.rs` | 155 | `fn` | `demangle_at` | `pub` | Demangles `names` against `db_path`, invoking `run_batch` for any cache misses in chunks of 200. |
| `crates/rebyte/src/engines/msvc/toolset/demangle.rs` | 217 | `fn` | `reset_undname_cache_for_test` | `pub` | Clears the process-wide in-memory demangle cache (test helper). |
| `crates/rebyte/src/engines/msvc/toolset/error_hints.rs` | 3 | `fn` | `is_word` | `private` |  |
| `crates/rebyte/src/engines/msvc/toolset/error_hints.rs` | 8 | `fn` | `contains_whole_word` | `private` | Returns true when `needle` appears in `haystack` bounded on both sides by non-word characters. |
| `crates/rebyte/src/engines/msvc/toolset/error_hints.rs` | 30 | `fn` | `extract_redeclared_symbols` | `private` | Extracts single-quoted identifiers (e.g. `'DAT_1423abcd0'`) and `FUN_14...` / |
| `crates/rebyte/src/engines/msvc/toolset/error_hints.rs` | 81 | `fn` | `find_existing_declarations` | `private` | Finds up to 4 existing declaration lines in `existing_source` matching `symbol` |
| `crates/rebyte/src/engines/msvc/toolset/error_hints.rs` | 108 | `fn` | `compiler_error_hints` | `pub` | Returns targeted diagnostics for common MSVC build failures (Ghidra pseudo-types, |
| `crates/rebyte/src/engines/msvc/toolset/error_hints.rs` | 114 | `fn` | `compiler_error_hints_with_source` | `pub` | Like [`compiler_error_hints`], and quotes matching lines from `existing_source` |
| `crates/rebyte/src/engines/msvc/toolset/mod.rs` | 30 | `fn` | `toolset_for` | `pub` | Returns the configured MSVC toolset version folder name for `root`. |
| `crates/rebyte/src/engines/msvc/toolset/mod.rs` | 35 | `fn` | `default_flags_for` | `pub` | Returns the configured default compiler flags for `root`. |
| `crates/rebyte/src/engines/msvc/toolset/mod.rs` | 40 | `fn` | `compiler_bin` | `pub` | Returns the MSVC host-x64 compiler binary folder for the active repository root. |
| `crates/rebyte/src/engines/msvc/toolset/mod.rs` | 45 | `fn` | `compiler_bin_for` | `pub` | Returns the MSVC host-x64 compiler binary folder for `root`. |
| `crates/rebyte/src/engines/msvc/toolset/version.rs` | 9 | `fn` | `version` | `pub` | Invokes `cl.exe` and extracts its three-part version string, or empty if unparseable. |
| `crates/rebyte/src/engines/msvc/toolset/version.rs` | 16 | `fn` | `version_at` | `pub` | Invokes `cl.exe` against an explicit repository `root` and extracts its three-part version string. |
| `crates/rebyte/src/engines/msvc/toolset/version.rs` | 23 | `fn` | `parse_version` | `pub` | Extracts `Version <major>.<minor>.<build>` from `cl.exe` stderr output, or empty if absent. |
| `crates/rebyte/src/engines/msvc/wine/install_cleanup.rs` | 13 | `fn` | `neutralize_vctip` | `pub` | Neutralizes MSVC's `vctip.exe` telemetry daemon on Linux/Wine by renaming it to |
| `crates/rebyte/src/engines/msvc/wine/run_tool.rs` | 16 | `fn` | `poll_sleep_duration` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/run_tool.rs` | 21 | `fn` | `spawn_bytes_drain` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/run_tool.rs` | 33 | `fn` | `wait_output_with_timeout` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/run_tool.rs` | 97 | `fn` | `wait_status_with_timeout` | `pub(in crate::engines::msvc)` | Spawns `command` with null stdio and waits up to `timeout` before killing its process group. |
| `crates/rebyte/src/engines/msvc/wine/run_tool.rs` | 133 | `fn` | `run_tool_for_root` | `pub(in crate::engines::msvc)` | Runs a pinned MSVC tool (`cl.exe`, `undname.exe`, ...) against an explicit repository `root` |
| `crates/rebyte/src/engines/msvc/wine/run_tool.rs` | 159 | `fn` | `run_tool` | `pub` | Runs a pinned MSVC tool (`cl.exe`, `undname.exe`, ...) in `cwd` using the default launcher. |
| `crates/rebyte/src/engines/msvc/wine/run_tool.rs` | 165 | `fn` | `run_tool_with` | `pub` | Runs a pinned MSVC tool with `launcher` and the default timeout. |
| `crates/rebyte/src/engines/msvc/wine/run_tool.rs` | 175 | `fn` | `run_tool_with_timeout` | `pub` | Runs a pinned MSVC tool with `launcher` and an explicit `timeout`, warming Wine first if needed. |
| `crates/rebyte/src/engines/msvc/wine/run_tool.rs` | 194 | `fn` | `run_tool_in` | `pub` | Runs `program` from an explicit `bin_dir` (such as a staged copy of the pinned toolset) with |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 16 | `struct` | `Launcher` | `pub` | Command prefix and environment that start a Windows executable of the pinned MSVC toolset. |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 29 | `fn` | `set_env` | `pub` | Sets an environment variable for the launched tool. Under `distrobox-host-exec` the |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 49 | `fn` | `has_wine` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 54 | `fn` | `has_distrobox_host_exec` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 61 | `fn` | `cached_launcher` | `pub(in crate::engines::msvc)` | Returns a cached [`Arc<Launcher>`] for the active `.rebyte/` installation, caching only |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 112 | `fn` | `launcher` | `pub` | Builds the active platform's [`Launcher`], injecting MSVC and Windows SDK `INCLUDE` paths. |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 117 | `fn` | `launcher_for_rebyte_dir` | `pub(in crate::engines::msvc)` | Builds a [`Launcher`] for an explicit `.rebyte/` directory using detected host tools. |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 129 | `fn` | `launcher_for` | `pub` | Builds a [`Launcher`] for the given platform and host-Wine availability flags. |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 137 | `fn` | `launcher_with_rebyte_dir` | `pub(in crate::engines::msvc)` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 204 | `enum` | `WarmPhase` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 210 | `struct` | `PrefixWarmState` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 216 | `struct` | `WarmGuard` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 223 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 242 | `fn` | `monotonic_ms` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 250 | `fn` | `prefix_warm_state` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 271 | `fn` | `is_warm_fresh` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 278 | `fn` | `ensure_wineserver_warm_with` | `pub` | Starts a persistent `wineserver` and primes background Wine services once per |
| `crates/rebyte/src/engines/msvc/wine/wine_launcher.rs` | 393 | `fn` | `warm_wineserver` | `pub` | Explicitly warms the configured Wine prefix(es) before spawning parallel compiler workers. |
| `crates/rebyte/src/engines/msvc/wine/wine_shards.rs` | 18 | `fn` | `wine_shard_count` | `pub` | Returns the configured Wine shard count (`1` on Windows; `REBYTE_WINE_SHARDS` or |
| `crates/rebyte/src/engines/msvc/wine/wine_shards.rs` | 36 | `struct` | `ShardEntry` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_shards.rs` | 41 | `struct` | `ShardPool` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_shards.rs` | 47 | `struct` | `WineShardLease` | `pub(in crate::engines::msvc)` | RAII lease releasing a shard's in-flight counter when the compile finishes. |
| `crates/rebyte/src/engines/msvc/wine/wine_shards.rs` | 53 | `fn` | `launcher` | `pub(in crate::engines::msvc)` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_shards.rs` | 65 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_shards.rs` | 73 | `fn` | `launcher_with_wineprefix` | `pub(in crate::engines::msvc)` | Rewrites `WINEPREFIX` in both `env` and any `distrobox-host-exec` `WINEPREFIX=...` arg. |
| `crates/rebyte/src/engines/msvc/wine/wine_shards.rs` | 90 | `fn` | `shard_pool` | `private` |  |
| `crates/rebyte/src/engines/msvc/wine/wine_shards.rs` | 136 | `fn` | `acquire_sharded_launcher` | `pub(in crate::engines::msvc)` | Acquires the least-loaded Wine shard launcher (or the default launcher on Windows / 1-shard) |
| `crates/rebyte/src/engines/msvc/wine/wine_shards.rs` | 170 | `fn` | `warm_all_wine_shards` | `pub` | Warms all configured Wine shards in parallel before heavy compiler workloads begin. |
