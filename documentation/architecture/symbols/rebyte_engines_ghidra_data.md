# Symbols — `rebyte_engines_ghidra_data`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/engines/ghidra_data/call_arity_census.rs` | 24 | `fn` | `callers_of` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/call_arity_census.rs` | 52 | `struct` | `ArityCensus` | `pub` | Observed Win64 argument register writes aggregated across callers of one callee. |
| `crates/rebyte/src/engines/ghidra_data/call_arity_census.rs` | 61 | `fn` | `format_hint` | `pub` | Formats a concise 1-line empirical Win64 ABI hint, or `None` when fewer than 1 site was seen. |
| `crates/rebyte/src/engines/ghidra_data/call_arity_census.rs` | 99 | `fn` | `int_arg_slot` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/call_arity_census.rs` | 110 | `fn` | `float_arg_slot` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/call_arity_census.rs` | 122 | `fn` | `scan_caller_bytes` | `pub` | Analyzes raw x86-64 bytes of one caller slice `[base_va..]` for direct calls to `callee_va`, |
| `crates/rebyte/src/engines/ghidra_data/call_arity_census.rs` | 188 | `fn` | `arity_census_for` | `pub` | Computes an empirical call-site arity census for `callee_va` across up to 6 callers in `image`. |
| `crates/rebyte/src/engines/ghidra_data/call_graph.rs` | 18 | `fn` | `function_metrics_map` | `pub` | Returns the process-cached structural complexity metrics map loaded from `analysis.db`. |
| `crates/rebyte/src/engines/ghidra_data/call_graph.rs` | 39 | `fn` | `callees` | `pub` | Returns the process-cached direct call graph loaded from the Ghidra database. |
| `crates/rebyte/src/engines/ghidra_data/call_graph.rs` | 60 | `fn` | `ordered` | `pub` | Orders `rows` so in-unit callees precede callers, breaking ties smallest-first; returns row indices. |
| `crates/rebyte/src/engines/ghidra_data/callee_context.rs` | 16 | `fn` | `callee_context` | `pub` | Builds prompt context listing verified C++ signatures/bodies (preferred) or Ghidra signatures |
| `crates/rebyte/src/engines/ghidra_data/callee_context.rs` | 24 | `fn` | `callee_context_with_options` | `pub` | Builds prompt context for direct callees with toggleable call-site arity census hints. |
| `crates/rebyte/src/engines/ghidra_data/callee_context.rs` | 102 | `fn` | `vtable_sibling_context` | `pub` | Formats up to `limit` already-verified sibling/ancestor implementations of the same vtable slot. |
| `crates/rebyte/src/engines/ghidra_data/callee_context.rs` | 129 | `struct` | `CalleeEntry` | `pub(super)` |  |
| `crates/rebyte/src/engines/ghidra_data/callee_context.rs` | 139 | `fn` | `is_word` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/callee_context.rs` | 143 | `fn` | `skip_spaces` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/callee_context.rs` | 151 | `fn` | `fun_refs` | `pub(crate)` | Extracts `FUN_14[0-9a-f]{7}` whole-word references from pseudo-C as virtual addresses. |
| `crates/rebyte/src/engines/ghidra_data/callee_context.rs` | 180 | `fn` | `strip_ghidra_block_comments` | `pub(super)` | Strips Ghidra `/* ... */` block comments and `// ----` headers, collapsing repeated blank lines. |
| `crates/rebyte/src/engines/ghidra_data/callee_context.rs` | 222 | `fn` | `render_callee_context` | `pub(super)` |  |
| `crates/rebyte/src/engines/ghidra_data/callee_context.rs` | 345 | `fn` | `return_param` | `pub(super)` | Detects `*param_N = ...; return param_N;` (for `param_1` or `param_2`) indicating return-by-value ABI. |
| `crates/rebyte/src/engines/ghidra_data/callee_summary.rs` | 8 | `fn` | `summarize_verified_body` | `pub` | Builds a deterministic zero-LLM 1-line summary (`<= 120` chars) of an accepted C++ body |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 13 | `fn` | `class_layout` | `pub` | Formats a class's RTTI inheritance chain and vftables, cached for the 32 most recent classes. |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 43 | `struct` | `LayoutCache` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 52 | `struct` | `GhidraLayoutIndex` | `pub(crate)` | Process-cached per-class vftable groups and RTTI inheritance graph loaded from `ghidra.db`. |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 61 | `fn` | `parse_direct_bases` | `pub(crate)` | Splits a comma-separated C++ `direct_bases` list while respecting nested `<...>` template args. |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 86 | `fn` | `is_universal_root_base` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 96 | `fn` | `has_any_vtable_at` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 103 | `fn` | `slot_defining_class` | `pub(crate)` | Walks up the RTTI primary inheritance chain of `class_name` to identify the oldest ancestor |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 138 | `fn` | `ancestor_distances` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 166 | `fn` | `exemplar_lineage_distance` | `pub(crate)` | Returns the shortest RTTI inheritance distance when `target_class` and `candidate_class` |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 200 | `fn` | `load_rtti_tree` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 227 | `fn` | `load_ghidra_layout_index` | `pub(crate)` | Loads and caches the full per-class vftable group map for `ghidra_db`. |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 286 | `fn` | `layout_key` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 291 | `fn` | `class_layout_in` | `pub` | Formats a class's RTTI inheritance chain and vftables from an explicit Ghidra database path. |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 361 | `fn` | `rtti_line_matches` | `pub(super)` | Checks whether an RTTI tree line matches `^\s*<name>(\s+\[\|$)`. |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 374 | `fn` | `constructors` | `pub` | Collects pseudo-C of a unit's constructors and destructor (bodies writing `vftable;`), smallest first. |
| `crates/rebyte/src/engines/ghidra_data/class_layout.rs` | 395 | `fn` | `identifier` | `pub` | Returns the bare class identifier after the last `::` when it is a plain C++ identifier. |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 16 | `fn` | `db_stamp` | `pub(crate)` | Computes the invalidation stamp for `path`. |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 27 | `fn` | `workspace_ghidra_db` | `pub(crate)` | Resolves the workspace's `analysis.db` path (migrating legacy `ghidra.db` if needed), |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 48 | `fn` | `clear_thread_ghidra_db_cache` | `pub(crate)` |  |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 57 | `fn` | `with_ghidra_db` | `pub(crate)` | Runs `f` against a thread-local read-only `ghidra.db` connection cached by |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 81 | `struct` | `GhidraFn` | `pub` | One row of Ghidra function metadata: source file, byte size, owner, and name. |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 89 | `fn` | `load_ghidra_functions` | `pub` | Loads the function metadata map from an explicit Ghidra SQLite database path. |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 113 | `fn` | `ghidra_functions` | `pub` | Returns the process-cached Ghidra function metadata map, retrying after errors. |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 130 | `fn` | `next_function_address` | `pub` | Returns the smallest known Ghidra function virtual address strictly greater than `address`, |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 152 | `fn` | `normalize_pseudo` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 160 | `fn` | `pseudo_c` | `pub` | Returns Ghidra's pseudo-C for one orig function address from the workspace database. |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 166 | `fn` | `pseudo_c_in` | `pub` | Reads Ghidra's pseudo-C for one address from an explicit Ghidra database path. |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 173 | `fn` | `pseudo_c_batch` | `pub` | Batch-fetches Ghidra pseudo-C for `addresses` from the workspace database, |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 183 | `fn` | `pseudo_c_batch_in` | `pub` | Batch-fetches Ghidra pseudo-C for `addresses` from an explicit Ghidra database path, |
| `crates/rebyte/src/engines/ghidra_data/database_access.rs` | 202 | `fn` | `orig_image` | `pub` | Returns the process-cached orig PE executable image shared with the checker. |
| `crates/rebyte/src/engines/ghidra_data/engine_header.rs` | 14 | `fn` | `file_stamp` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/engine_header.rs` | 22 | `fn` | `engine_header` | `pub` | Reads and caches `/engine/include/engine/engine.h` concatenated with `/engine/include/engine/primitives.h` |
| `crates/rebyte/src/engines/ghidra_data/field_table.rs` | 10 | `fn` | `field_table` | `pub` | Formats every offset from `this` or `param_N` accessed by `unit`'s functions. |
| `crates/rebyte/src/engines/ghidra_data/field_table.rs` | 62 | `fn` | `field_table_for` | `pub` | Builds a field-offset table from explicit pseudo-C bodies and RTTI class layout text. |
| `crates/rebyte/src/engines/ghidra_data/field_table.rs` | 106 | `fn` | `field_accesses` | `pub(crate)` | Extracts `(base, offset, cast_type)` field accesses from a Ghidra pseudo-C body. |
| `crates/rebyte/src/engines/ghidra_data/field_table.rs` | 129 | `fn` | `field_base_at` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/field_table.rs` | 147 | `fn` | `field_offset_at` | `private` | Parses ` + OFF` or `[OFF]` after a base pointer, returning `(offset, end_index)`. |
| `crates/rebyte/src/engines/ghidra_data/field_table.rs` | 177 | `fn` | `field_number` | `private` | Parses a `0x<hex>` or decimal integer literal at `at`, returning `(value, end_index)`. |
| `crates/rebyte/src/engines/ghidra_data/field_table.rs` | 201 | `fn` | `cast_kind_before` | `private` | Extracts the cast type from an immediately preceding `*((TYPE *)(` expression, if present. |
| `crates/rebyte/src/engines/ghidra_data/field_table.rs` | 212 | `fn` | `cast_before` | `private` | Extracts the type text when `without_opt` ends with `*(INNER*)(`. |
| `crates/rebyte/src/engines/ghidra_data/field_table.rs` | 223 | `fn` | `cast_kind` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/mined_context.rs` | 17 | `fn` | `extracted_fields_for_class_in` | `pub` | Loads deterministically extracted serialization/config fields for `class_name` from `ghidra_db`. |
| `crates/rebyte/src/engines/ghidra_data/mined_context.rs` | 31 | `fn` | `format_mined_context` | `pub` | Renders mined context facts for `(address, class_name)` from the workspace `analysis.db`, |
| `crates/rebyte/src/engines/ghidra_data/mined_context.rs` | 39 | `fn` | `format_mined_context_in` | `pub(crate)` | Renders mined context facts for `(address, class_name)` from an explicit `analysis.db` path. |
| `crates/rebyte/src/engines/ghidra_data/mined_context.rs` | 152 | `fn` | `format_inlined_helpers` | `pub` | Renders `analysis.db::inlined_runs` helper-extraction hints for `address` from the workspace |
| `crates/rebyte/src/engines/ghidra_data/mined_context.rs` | 161 | `fn` | `format_inlined_helpers_in` | `pub` | Renders `analysis.db::inlined_runs` helper-extraction hints for `address` from an explicit |
| `crates/rebyte/src/engines/ghidra_data/mined_context.rs` | 198 | `fn` | `truncate_clean` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 17 | `enum` | `NameOrigin` | `pub` | Provenance and confidence tier of one read-only name annotation, ordered highest-to-lowest. |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 34 | `fn` | `tag` | `pub` | Short human-readable provenance tag rendered inside prompt comments. |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 48 | `struct` | `NameHint` | `pub` | One provenance-tagged read-only symbol name hint. |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 53 | `fn` | `is_placeholder_name` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 66 | `struct` | `NamesIndex` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 71 | `fn` | `build` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 81 | `fn` | `build_names_map` | `pub(super)` | Builds provenance-tagged symbol name hints from `ghidra_db` across all 6 provenance tiers: |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 233 | `fn` | `extract_source_file_hint` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 261 | `fn` | `sanitize_unique_string_hint` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 280 | `fn` | `global_names` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 290 | `fn` | `warm_names_as_data` | `pub` | Warms the read-only Names-as-Data index sequentially before parallel workers start. |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 295 | `fn` | `name_hint` | `pub` | Returns the read-only provenance-tagged name hint for `address`, if known. |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 301 | `fn` | `format_name_comment` | `pub` | Formats an inline comment hint such as `/* MaintainMainThread [ghidra] */`, or `None`. |
| `crates/rebyte/src/engines/ghidra_data/names_as_data.rs` | 307 | `fn` | `is_meaningful_symbol_name` | `pub` | Pure helper checking whether a Ghidra symbol name is a meaningful human/RTTI name. |
| `crates/rebyte/src/engines/ghidra_data/synthetic_functions.rs` | 13 | `fn` | `synthetic_reason` | `pub` | Returns the synthetic-function reason for `address`, or an empty string if normal code. |
| `crates/rebyte/src/engines/ghidra_data/synthetic_functions.rs` | 24 | `fn` | `synthetic_reasons_batch` | `pub` | Batch-classifies `(address, size)` pairs, returning a map from synthetic function address |
| `crates/rebyte/src/engines/ghidra_data/synthetic_functions.rs` | 46 | `fn` | `synthetic_reasons_batch_with` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/synthetic_functions.rs` | 76 | `fn` | `synthetic_reason_in` | `pub` | Classifies `address` as a synthetic function using an explicit image and pseudo-C body. |
| `crates/rebyte/src/engines/ghidra_data/synthetic_functions.rs` | 88 | `fn` | `synthetic_reason_from_pseudo` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/synthetic_functions.rs` | 99 | `fn` | `has_adjustor_call` | `private` | Checks whether `body` contains a `FUN_14[0-9a-f]{7}(this + -` adjustor-thunk call. |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 23 | `struct` | `VerifiedCallee` | `pub` | Verified C++ metadata for one already-accepted engine function. |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 44 | `struct` | `VerifiedCalleeIndex` | `pub(super)` |  |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 54 | `fn` | `with_layout` | `pub(super)` |  |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 81 | `fn` | `insert` | `pub(super)` |  |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 98 | `fn` | `exemplars_for` | `pub(super)` |  |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 144 | `fn` | `build_from_repo` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 204 | `fn` | `to_canonical_record` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 230 | `fn` | `checkout_key` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 234 | `fn` | `global_index` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 268 | `fn` | `warm_verified_callees` | `pub` | Warms the checkout-scoped verified C++ callee index sequentially before parallel workers start. |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 273 | `fn` | `lookup_verified_callee` | `pub` | Looks up an already-verified C++ callee signature and optional compact body by virtual address. |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 280 | `fn` | `record_verified_callee` | `pub` | Records or updates one newly accepted function in the active checkout's live verified-callee index. |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 314 | `fn` | `verified_vtable_slot_exemplars` | `pub` | Returns up to `limit` verified sibling/ancestor implementations of the same RTTI-scoped virtual |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 323 | `fn` | `build_verified_callee` | `pub` | Parses a verified function's signature, ownership, and optional compact body from its C++ block. |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 367 | `fn` | `detect_owner` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 388 | `fn` | `extract_cpp_signature` | `pub` | Extracts the clean C++ signature defining `FUN_<address>` from an accepted `.cpp` section. |
| `crates/rebyte/src/engines/ghidra_data/verified_callees.rs` | 452 | `fn` | `contains_fun_call_head` | `private` |  |
| `crates/rebyte/src/engines/ghidra_data/vtable_index.rs` | 22 | `fn` | `cached_ghidra_vtables_for_class` | `pub(crate)` | Returns cached raw Ghidra vtables for one `class` in `export_db`, queried lazily via |
| `crates/rebyte/src/engines/ghidra_data/vtable_index.rs` | 47 | `fn` | `load_vftables` | `pub` | The game's vftables of one class, read lazily from `ghidra.db` and cached per class. |
| `crates/rebyte/src/engines/ghidra_data/vtable_index.rs` | 70 | `fn` | `cached_vtables_by_va` | `pub` | Process-wide cache of `vftable_va -> class_name` loaded from the workspace Ghidra database. |
| `crates/rebyte/src/engines/ghidra_data/vtable_index.rs` | 97 | `struct` | `GhidraVftableLookup` | `pub` | Lazy Ghidra-backed [`VftableLookup`] adapter that only opens `export_db` if a |
| `crates/rebyte/src/engines/ghidra_data/vtable_index.rs` | 103 | `fn` | `new` | `pub` | Wraps the path to `ghidra.db` for lazy vftable lookups during linking. |
| `crates/rebyte/src/engines/ghidra_data/vtable_index.rs` | 109 | `fn` | `vftables_for_class` | `private` |  |
