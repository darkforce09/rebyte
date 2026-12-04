# Symbols — `rebyte_engines_c2trace`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/engines/c2trace/hooks/mod.rs` | 29 | `struct` | `HookRequest` | `pub` | A hook as written in a probe or on the command line, before its site is resolved. |
| `crates/rebyte/src/engines/c2trace/hooks/mod.rs` | 42 | `fn` | `parse` | `pub` | Parses `NAME[+0xOFF][=e1,e2,...][/xx1,x2,...]`, reading specs under `radix`. |
| `crates/rebyte/src/engines/c2trace/hooks/mod.rs` | 95 | `struct` | `PlannedHook` | `pub` | A resolved, safety-checked hook ready for the config. |
| `crates/rebyte/src/engines/c2trace/hooks/mod.rs` | 110 | `struct` | `TraceConfig` | `pub` | Everything the proxy config holds. |
| `crates/rebyte/src/engines/c2trace/hooks/mod.rs` | 127 | `fn` | `render` | `pub` | Renders the config text the proxy reads from `C2TRACE_CFG`. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 25 | `enum` | `Radix` | `pub` | How bare numbers in spec text are read. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 34 | `enum` | `Base` | `pub` | Where a spec starts. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 53 | `enum` | `Width` | `pub` | Load or table width in bytes. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 66 | `enum` | `Step` | `pub` | One step applied to the running value. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 87 | `struct` | `ListField` | `pub` | One field of a linked-list node. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 96 | `enum` | `Format` | `pub` | How the final value is printed. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 129 | `struct` | `Spec` | `pub` | A parsed value spec. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 143 | `struct` | `Cursor` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 150 | `fn` | `rest` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 154 | `fn` | `peek` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 158 | `fn` | `eat` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 167 | `fn` | `take_while` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 178 | `fn` | `err` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 183 | `fn` | `number` | `private` | Unsigned number: `0x…` hex, else decimal under the radix rule. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 199 | `fn` | `decimal` | `private` | Count or index: always decimal. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 207 | `fn` | `hex` | `private` | Hex with an optional `0x`, as the proxy reads RVAs and TLS offsets. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 213 | `fn` | `signed` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 225 | `fn` | `width_prefix` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 235 | `fn` | `u32_of` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 241 | `fn` | `parse` | `pub` | Parses spec text under `radix`. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 282 | `fn` | `render` | `pub` | Renders the canonical text the proxy reads, with every offset in `0x` form. |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 294 | `fn` | `parse_base` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 335 | `fn` | `parse_format` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 391 | `fn` | `offset_text` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/spec.rs` | 402 | `fn` | `fmt` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/steal.rs` | 21 | `enum` | `Relocation` | `pub` | How the proxy rebuilds one displaced instruction in the trampoline. |
| `crates/rebyte/src/engines/c2trace/hooks/steal.rs` | 52 | `struct` | `Displaced` | `pub` | One displaced instruction. |
| `crates/rebyte/src/engines/c2trace/hooks/steal.rs` | 61 | `fn` | `descriptor` | `pub` | The proxy's `i <len> <kind> <cc> <disp_off> <tgt_rva>` descriptor line. |
| `crates/rebyte/src/engines/c2trace/hooks/steal.rs` | 81 | `struct` | `StealPlan` | `pub` | The displaced bytes of one hook site. |
| `crates/rebyte/src/engines/c2trace/hooks/steal.rs` | 92 | `struct` | `FunctionCode` | `pub` | Code of the function that contains a hook site. |
| `crates/rebyte/src/engines/c2trace/hooks/steal.rs` | 101 | `fn` | `rva_of` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/steal.rs` | 107 | `fn` | `jcc_condition` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/steal.rs` | 115 | `fn` | `describe` | `private` |  |
| `crates/rebyte/src/engines/c2trace/hooks/steal.rs` | 120 | `fn` | `plan_steal` | `pub` | Plans the displaced instructions for a hook at `hook_rva` inside `function`. |
| `crates/rebyte/src/engines/c2trace/hooks/steal.rs` | 204 | `fn` | `relocate` | `private` |  |
| `crates/rebyte/src/engines/c2trace/layout/scheduler.rs` | 97 | `fn` | `static_priority` | `pub` | Static priority from a node's fields: |
| `crates/rebyte/src/engines/c2trace/layout/scheduler.rs` | 108 | `fn` | `is_memory_edge` | `pub` | Whether an edge kind carries any memory-ordering bit. |
| `crates/rebyte/src/engines/c2trace/layout/stackpack.rs` | 44 | `fn` | `density` | `pub` | Color density used for the sort, as `SortColors` computes it. |
| `crates/rebyte/src/engines/c2trace/layout/stackpack.rs` | 49 | `fn` | `alignment_for_code` | `pub` | Byte alignment for a symbol alignment code, capped at `max_align`. |
| `crates/rebyte/src/engines/c2trace/layout/stackpack.rs` | 57 | `fn` | `round_up` | `pub` | Rounds `value` up to a multiple of `align` (`align` a power of two, 0 treated as 1). |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 20 | `enum` | `Value` | `pub` | One decoded value. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 39 | `fn` | `as_u64` | `pub` | The value as an unsigned number, when it is one. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 49 | `fn` | `as_i64` | `pub` | The value as a signed number, when it is one. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 58 | `fn` | `as_str` | `pub` | The value as a string, when it is one. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 66 | `fn` | `as_f32` | `pub` | The value as an `f32`, when it is one. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 74 | `fn` | `as_f64` | `pub` | The value as an `f64`, when it is one. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 82 | `fn` | `items` | `pub` | Array or list entries, when the value has them. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 90 | `fn` | `raw_text` | `pub` | The text the proxy printed for this value. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 111 | `enum` | `EventKind` | `pub` | Whether an event is a hook entry or a return. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 120 | `struct` | `Event` | `pub` | One logged event. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 141 | `fn` | `value` | `pub` | The value at `index`, or [`Value::Missing`] when absent. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 148 | `struct` | `TraceLog` | `pub` | A decoded log. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 157 | `fn` | `of_hook` | `pub` | Events of one hook id, in order. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 162 | `fn` | `installed_hooks` | `pub` | The proxy's `# installed N` count, when the log has one. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 171 | `fn` | `errors` | `pub` | Proxy error notes (`# error …`). |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 181 | `fn` | `split_values` | `pub` | Splits the value part of a line on spaces outside quotes and brackets. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 207 | `fn` | `hex` | `private` |  |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 212 | `fn` | `decode_value` | `pub` | Decodes one printed value under its spec format. |
| `crates/rebyte/src/engines/c2trace/log/mod.rs` | 245 | `fn` | `decode` | `pub` | Decodes a whole log. `formats(hook, kind)` returns the value formats of a hook's entry or exit |
| `crates/rebyte/src/engines/c2trace/run/identity.rs` | 11 | `struct` | `ObjectIdentity` | `pub` | Outcome of a successful identity check. |
| `crates/rebyte/src/engines/c2trace/run/identity.rs` | 18 | `fn` | `skipped` | `private` |  |
| `crates/rebyte/src/engines/c2trace/run/identity.rs` | 22 | `fn` | `symbol_name` | `private` |  |
| `crates/rebyte/src/engines/c2trace/run/identity.rs` | 30 | `fn` | `compare_objects` | `pub` | Compares two object files; `Err` names the first difference. |
| `crates/rebyte/src/engines/c2trace/run/mod.rs` | 29 | `struct` | `CompileInput` | `pub` | What to compile and how. |
| `crates/rebyte/src/engines/c2trace/run/mod.rs` | 40 | `struct` | `CompileOutput` | `pub` | Result of one compile. |
| `crates/rebyte/src/engines/c2trace/run/mod.rs` | 50 | `fn` | `compile_arguments` | `pub` | `cl.exe` arguments for `input`, writing `obj`. |
| `crates/rebyte/src/engines/c2trace/run/mod.rs` | 67 | `fn` | `compile` | `pub` | Compiles `input` with the `cl.exe` in `bin_dir`, in `work` as `name`. With `config`, the |
| `crates/rebyte/src/engines/c2trace/run/mod.rs` | 139 | `fn` | `hook_formats` | `pub` | Value formats of each hook's entry and exit specs, for log decoding. |
| `crates/rebyte/src/engines/c2trace/run/mod.rs` | 156 | `struct` | `TracedCompile` | `pub` | A traced compile and its decoded log. |
| `crates/rebyte/src/engines/c2trace/run/mod.rs` | 166 | `fn` | `traced_compile` | `pub` | Runs a traced compile of `input` with `config` and decodes the log against its hooks. |
| `crates/rebyte/src/engines/c2trace/staging/mod.rs` | 21 | `struct` | `Staging` | `pub` | Paths of the traced toolchain for one `c2.dll` build. |
| `crates/rebyte/src/engines/c2trace/staging/mod.rs` | 36 | `fn` | `real_dll` | `pub` | The staged `c2_real.dll` (Microsoft's unchanged back end). |
| `crates/rebyte/src/engines/c2trace/staging/mod.rs` | 41 | `fn` | `proxy_dll` | `pub` | The installed proxy `c2.dll`. |
| `crates/rebyte/src/engines/c2trace/staging/mod.rs` | 47 | `fn` | `toolchain_id` | `pub` | Toolchain id: the first 16 hex digits of the expected `c2.dll` SHA-256. |
| `crates/rebyte/src/engines/c2trace/staging/mod.rs` | 52 | `fn` | `staging_for` | `pub` | Staging paths for the repository at `root`. |
| `crates/rebyte/src/engines/c2trace/staging/mod.rs` | 66 | `fn` | `pinned_c2` | `pub` | The pinned compiler's own `c2.dll`. |
| `crates/rebyte/src/engines/c2trace/staging/mod.rs` | 70 | `fn` | `io` | `private` |  |
| `crates/rebyte/src/engines/c2trace/staging/mod.rs` | 79 | `fn` | `copy_dereferenced` | `pub` | Copies `from` into `to` recursively, following symbolic links so the copy holds real files. |
| `crates/rebyte/src/engines/c2trace/staging/mod.rs` | 97 | `fn` | `bin_is_staged` | `pub` | Whether the staged `bin/` holds the expected `c2_real.dll`. |
| `crates/rebyte/src/engines/c2trace/staging/mod.rs` | 103 | `fn` | `stage_bin` | `pub` | Stages `bin/` from the pinned toolset. Returns `false` when it was already staged. |
| `crates/rebyte/src/engines/c2trace/staging/mod.rs` | 134 | `fn` | `proxy_is_current` | `pub` | Whether the installed proxy was built from the current native sources. |
| `crates/rebyte/src/engines/c2trace/staging/proxy_build.rs` | 29 | `fn` | `native_dir` | `pub` | `/native/c2trace/` of the checkout at `root`. |
| `crates/rebyte/src/engines/c2trace/staging/proxy_build.rs` | 34 | `fn` | `native_source_hash` | `pub` | SHA-256 over the native sources (name, length and bytes of each, in [`NATIVE_SOURCES`] order). |
| `crates/rebyte/src/engines/c2trace/staging/proxy_build.rs` | 47 | `fn` | `run` | `private` |  |
| `crates/rebyte/src/engines/c2trace/staging/proxy_build.rs` | 74 | `fn` | `build_proxy` | `pub` | Builds the proxy into `staging.proxy_build` and installs it as the staged `c2.dll`. |
| `crates/rebyte/src/engines/c2trace/symbols/fetch.rs` | 13 | `fn` | `symbol_url` | `pub` | Symbol-server URL of the PDB described by `identity`. |
| `crates/rebyte/src/engines/c2trace/symbols/fetch.rs` | 18 | `fn` | `pdb_matches` | `pub` | Whether the PDB at `path` carries `identity`'s GUID and an age at least as high. |
| `crates/rebyte/src/engines/c2trace/symbols/fetch.rs` | 24 | `fn` | `download_pdb` | `pub` | Downloads `url` to `dest` with `curl`, keeping the file only if it matches `identity`. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 19 | `enum` | `SymbolKind` | `pub` | What a public symbol names. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 30 | `fn` | `as_str` | `pub` | Short stable name (`func`, `code`, `data`). |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 39 | `fn` | `parse` | `pub` | Parses [`SymbolKind::as_str`] output. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 51 | `struct` | `Symbol` | `pub` | One public symbol of `c2.dll`. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 66 | `fn` | `qualified_name` | `pub` | `Scope::Name` of a plainly decorated MSVC name (`?Name@Scope@@…`), or `None` for special names |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 85 | `struct` | `SymbolIndex` | `pub` | Symbols with lookups by RVA, decorated name and plain qualified name. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 93 | `fn` | `new` | `pub` | Builds the lookups over `symbols` (sorted by RVA). |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 109 | `fn` | `symbols` | `pub` | All symbols, by RVA. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 114 | `fn` | `is_empty` | `pub` | Whether the index holds no symbols. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 119 | `fn` | `at` | `pub` | The first symbol starting exactly at `rva`. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 124 | `fn` | `containing` | `pub` | The nearest symbol at or below `rva`. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 131 | `fn` | `resolve` | `pub` | Resolves a hex RVA (`2a158`, `0x2a158` or a full `0x18002a158` address), an exact decorated |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 194 | `struct` | `C2Image` | `pub` | The real `c2.dll` image with its function table and symbols. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 203 | `fn` | `load` | `pub` | Loads `c2_real.dll` from `path` and attaches `symbols`. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 212 | `fn` | `from_bytes` | `pub` | Wraps image bytes and `symbols`. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 223 | `fn` | `image_base` | `pub` | Preferred image base. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 228 | `fn` | `bytes` | `pub` | `len` bytes at `rva` (zero-filled past the raw data). |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 234 | `fn` | `containing_function` | `pub` | `(start, end, label)` of the function holding `rva`: its `.pdata` range, else the nearest |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 254 | `fn` | `label` | `pub` | Decorated name of the symbol at `rva`, or the RVA in hex. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 261 | `fn` | `function_code` | `pub` | Code of the function holding `rva`, for hook planning. |
| `crates/rebyte/src/engines/c2trace/symbols/mod.rs` | 267 | `fn` | `plan_steal` | `pub` | Plans the displaced bytes of a hook at `rva`. |
| `crates/rebyte/src/engines/c2trace/symbols/pdb_index.rs` | 15 | `fn` | `pdb_identity` | `pub` | GUID (symbol-server form) and age stored in a PDB's information stream. |
| `crates/rebyte/src/engines/c2trace/symbols/pdb_index.rs` | 35 | `fn` | `read_symbols` | `pub` | Reads every public symbol of the PDB at `path`. |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 6 | `struct` | `DebugIdentity` | `pub` | Identity of the PDB a PE was linked with. |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 17 | `fn` | `key` | `pub` | Symbol-server key: GUID followed by the age in hex. |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 22 | `fn` | `u16_at` | `private` |  |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 26 | `fn` | `u32_at` | `private` |  |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 30 | `fn` | `u64_at` | `private` |  |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 34 | `struct` | `Headers` | `private` |  |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 40 | `fn` | `headers` | `private` |  |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 68 | `fn` | `offset_of` | `private` |  |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 78 | `fn` | `directory` | `private` |  |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 86 | `fn` | `debug_identity` | `pub` | Reads the CodeView RSDS record of a PE32+ image. |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 120 | `fn` | `export_names` | `pub` | Names of a PE32+ image's exports, in table order. |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 139 | `fn` | `tls_index_rva` | `pub` | RVA of the image's `_tls_index` (from the TLS directory's `AddressOfIndex`). |
| `crates/rebyte/src/engines/c2trace/symbols/pe.rs` | 148 | `fn` | `section_ranges` | `pub` | Section RVA ranges `(start, size)` in header order (section numbers are 1-based indexes). |
