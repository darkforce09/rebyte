# Symbols — `rebyte_systems_pattern_generator`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 21 | `struct` | `CloneExemplar` | `pub(super)` | One indexed accepted exemplar function. |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 33 | `struct` | `CloneIndex` | `pub(super)` | In-memory index of accepted functions grouped by exact, constant-varying (T2), |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 43 | `fn` | `insert` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 68 | `fn` | `lookup` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 83 | `fn` | `lookup_t2` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 101 | `fn` | `lookup_t3` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 115 | `fn` | `lookup_t23` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 132 | `fn` | `build_from_repo` | `pub(super)` | Scans `units/` + `src/` sequentially (never nested Rayon) to build the initial index. |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 194 | `fn` | `checkout_key` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 198 | `fn` | `global_index` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 233 | `fn` | `warm_index` | `pub` | Ensures the active checkout's clone index is built sequentially before entering a |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 239 | `fn` | `warm_clone_index` | `pub` | Warms the global clone index from the cached original executable unless clone propagation |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 252 | `fn` | `record_accepted_clone` | `pub` | Live-updates the active checkout's in-memory clone index when a function is accepted, |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 299 | `fn` | `compute_open_cluster_sizes` | `pub` | Computes open-only T2 clone cluster sizes across `units` (`address -> open twins sharing its |
| `crates/rebyte/src/systems/pattern_generator/clones/index.rs` | 334 | `fn` | `detect_member_class` | `pub(super)` | Detects `ClassName::FUN_<addr>` in `cpp_code`, returning `Some("ClassName")` for |
| `crates/rebyte/src/systems/pattern_generator/clones/instantiate.rs` | 18 | `fn` | `instantiate_clone` | `pub(super)` | Attempts to instantiate one target function from a skeleton-matched [`CloneExemplar`]. |
| `crates/rebyte/src/systems/pattern_generator/clones/instantiate.rs` | 134 | `struct` | `T2Diffs` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/instantiate.rs` | 141 | `fn` | `collect_t2_diffs` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/instantiate.rs` | 231 | `fn` | `collect_disp_diffs` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/instantiate.rs` | 275 | `fn` | `instantiate_t2_clone` | `pub(super)` | Attempts to instantiate one target function from a constant-varying skeleton-matched |
| `crates/rebyte/src/systems/pattern_generator/clones/instantiate.rs` | 307 | `fn` | `instantiate_t3_clone` | `pub(super)` | Attempts to instantiate one target function from a T3 offset-shifted [`CloneExemplar`] |
| `crates/rebyte/src/systems/pattern_generator/clones/instantiate.rs` | 335 | `fn` | `instantiate_t23_clone` | `pub(super)` | Attempts to instantiate one target function from a combined T2+T3 [`CloneExemplar`] differing |
| `crates/rebyte/src/systems/pattern_generator/clones/literal_rewrite.rs` | 5 | `fn` | `format_f32_literal` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/literal_rewrite.rs` | 14 | `fn` | `format_f64_literal` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/literal_rewrite.rs` | 22 | `fn` | `format_int_replacement` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/literal_rewrite.rs` | 40 | `fn` | `is_unary_minus_context` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/literal_rewrite.rs` | 71 | `fn` | `replace_t2_literals_checked` | `pub(super)` | Replaces matching constant-varying integer and floating-point literals in C++ code outside |
| `crates/rebyte/src/systems/pattern_generator/clones/ranking.rs` | 20 | `fn` | `common_prefix_len` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/ranking.rs` | 24 | `fn` | `rank_exemplars` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/ranking.rs` | 44 | `fn` | `match_clones_decoded` | `pub(in super::super)` | Finds up to [`MAX_EXEMPLAR_CANDIDATES`] mechanically instantiated clone candidates |
| `crates/rebyte/src/systems/pattern_generator/clones/rewrite.rs` | 10 | `fn` | `replace_words_simultaneously` | `pub(super)` | Single-pass simultaneous whole-word identifier substitution so swaps (`A -> B`, `B -> A`) |
| `crates/rebyte/src/systems/pattern_generator/clones/rewrite.rs` | 46 | `fn` | `orig_symbol_tokens` | `pub(super)` | Collects all `FUN_14...` / `DAT_14...` / `PTR_14...` address tokens in `code` |
| `crates/rebyte/src/systems/pattern_generator/clones/rewrite.rs` | 78 | `fn` | `split_leading_decls` | `pub(super)` | Splits top-level leading `extern` / forward declaration lines out of an instantiated |
| `crates/rebyte/src/systems/pattern_generator/clones/rewrite.rs` | 117 | `fn` | `collect_local_helper_defs` | `pub(super)` | Collects file-scope helper type (`struct`/`class`/`union`/`enum <Name> { ... }`) and |
| `crates/rebyte/src/systems/pattern_generator/clones/rewrite.rs` | 257 | `fn` | `is_orig_or_l0_name` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton.rs` | 27 | `enum` | `NormOp` | `pub(super)` | Normalized operand inside a parameterized function skeleton (`Copy`, zero heap allocations). |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton.rs` | 54 | `struct` | `NormInsn` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton.rs` | 67 | `struct` | `FunctionSkeleton` | `pub(super)` | Canonical parameterized structural skeleton plus ordered slot tables. |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton.rs` | 83 | `fn` | `hash_skeleton` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton.rs` | 89 | `fn` | `hash_exact_key` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton.rs` | 97 | `fn` | `is_branch_mnemonic` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton.rs` | 130 | `fn` | `is_ro_scalar_const_load` | `private` | Returns true when a RIP-relative load from read-only memory fetches a literal |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton.rs` | 186 | `fn` | `is_parameterizable_imm` | `private` | Returns true when an integer immediate is safe to parameterize in constant-varying clones |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton.rs` | 217 | `fn` | `is_parameterizable_ro_float` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton.rs` | 230 | `fn` | `compute_skeleton_from_insns` | `pub(super)` | Computes the canonical exact- and constant-varying-clone skeleton from already-decoded instructions. |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton.rs` | 375 | `fn` | `compute_skeleton` | `pub(super)` | Computes the canonical exact-clone and constant-varying-clone skeleton of `(address, size)`. |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton_match.rs` | 8 | `fn` | `is_stack_base` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton_match.rs` | 12 | `fn` | `hash_insns_modulo_disp` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton_match.rs` | 48 | `fn` | `hash_t3_key` | `pub(super)` | Hashes a skeleton modulo non-stack memory displacements (`disp >= 4`) while pinning |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton_match.rs` | 58 | `fn` | `hash_t23_key` | `pub(super)` | Hashes a skeleton modulo BOTH constant slots (`ImmSlot`/`ConstSlot`) AND non-stack memory |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton_match.rs` | 64 | `fn` | `insns_match_modulo_disp` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton_match.rs` | 102 | `fn` | `skeletons_match_t3` | `pub(super)` | Checks whether two skeletons are structurally identical modulo non-stack memory displacements |
| `crates/rebyte/src/systems/pattern_generator/clones/skeleton_match.rs` | 116 | `fn` | `skeletons_match_t23` | `pub(super)` | Checks whether two skeletons are structurally identical modulo BOTH differing constant slots |
| `crates/rebyte/src/systems/pattern_generator/mod.rs` | 21 | `fn` | `engine_mem_alloc_ptr` | `private` | Optional engine allocator global pointer configured as `target.mem_alloc_ptr`. |
| `crates/rebyte/src/systems/pattern_generator/mod.rs` | 36 | `fn` | `pattern_stage_on` | `pub` | Whether the pattern stage runs: on unless the running ladder turns it off. |
| `crates/rebyte/src/systems/pattern_generator/mod.rs` | 42 | `fn` | `clones_on` | `pub` | Whether clone propagation runs: the pattern stage is on and the running |
| `crates/rebyte/src/systems/pattern_generator/mod.rs` | 48 | `struct` | `ExternDecl` | `pub` | One external symbol declaration required by a generated function. |
| `crates/rebyte/src/systems/pattern_generator/mod.rs` | 57 | `struct` | `GeneratedFn` | `pub` | One deterministically recognised pattern or clone function candidate. |
| `crates/rebyte/src/systems/pattern_generator/mod.rs` | 70 | `struct` | `GenOptions` | `pub` | Options for standalone pattern and clone generation. |
| `crates/rebyte/src/systems/pattern_generator/mod.rs` | 82 | `fn` | `default` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/mod.rs` | 94 | `struct` | `GenSummary` | `pub` | Summary counts returned by [`run_gen`]. |
| `crates/rebyte/src/systems/pattern_generator/mod.rs` | 123 | `fn` | `recognize_decoded` | `pub` | Attempts deterministic pattern recognition for pre-decoded instructions of one function in `orig`. |
| `crates/rebyte/src/systems/pattern_generator/mod.rs` | 150 | `fn` | `recognize` | `pub` | Attempts deterministic pattern recognition for one function in `orig`. |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/emit.rs` | 10 | `fn` | `emit_composite_ctor` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/field_layout.rs` | 8 | `enum` | `CFieldTy` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/field_layout.rs` | 20 | `fn` | `size` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/field_layout.rs` | 29 | `fn` | `cpp` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/field_layout.rs` | 43 | `struct` | `CtorFieldLayout` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/field_layout.rs` | 48 | `fn` | `build_field_layout` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/mod.rs` | 25 | `fn` | `recognize_composite_ctor` | `pub(in crate::systems::pattern_generator)` | Recognizes straight-line composite constructors that combine base/member constructor calls |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/mod.rs` | 102 | `fn` | `scan_call` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/scan_mov.rs` | 11 | `fn` | `scan_mov` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/scan_simd_stores.rs` | 11 | `fn` | `scan_simd` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/scan_simple.rs` | 11 | `fn` | `scan_xchg` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/scan_simple.rs` | 45 | `fn` | `scan_test_ref_inc` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/scan_simple.rs` | 92 | `fn` | `scan_add` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/scan_simple.rs` | 111 | `fn` | `scan_xor` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/scan_simple.rs` | 122 | `fn` | `scan_xor_xmm` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/scan_simple.rs` | 140 | `fn` | `scan_lea` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/state.rs` | 12 | `enum` | `CVal` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/state.rs` | 25 | `enum` | `SlotKind` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/state.rs` | 31 | `enum` | `RefSrc` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/state.rs` | 37 | `enum` | `CtorStep` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/state.rs` | 58 | `struct` | `CtorScanState` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/state.rs` | 69 | `fn` | `record_slot_in` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/state.rs` | 92 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/state.rs` | 126 | `fn` | `set_reg_family` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/state.rs` | 136 | `fn` | `remove_reg_family` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/state.rs` | 146 | `fn` | `arg_slot_of_dst` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_ctor/state.rs` | 155 | `fn` | `record_slot` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/cleanup_actions.rs` | 13 | `enum` | `FreeAction` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/cleanup_actions.rs` | 20 | `enum` | `DeleteAction` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/cleanup_actions.rs` | 27 | `enum` | `CompStep` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/cleanup_actions.rs` | 54 | `fn` | `parse_free_action` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/cleanup_actions.rs` | 193 | `fn` | `parse_post_zeros` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/cleanup_actions.rs` | 229 | `fn` | `parse_delete_action` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/emit.rs` | 10 | `fn` | `emit_composite_dtor` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/field_layout.rs` | 8 | `enum` | `FieldTy` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/field_layout.rs` | 20 | `fn` | `size` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/field_layout.rs` | 29 | `fn` | `cpp` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/field_layout.rs` | 42 | `fn` | `is_ptr` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/field_layout.rs` | 49 | `fn` | `zero_expr` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/field_layout.rs` | 59 | `struct` | `DtorFieldLayout` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/field_layout.rs` | 64 | `fn` | `build_field_layout` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/mod.rs` | 21 | `struct` | `DtorScanState` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/mod.rs` | 43 | `fn` | `recognize_composite_dtor` | `pub(in crate::systems::pattern_generator)` | Recognizes composite Arma 3 destructors and scalar deleting destructors composed of |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/scan_mov.rs` | 11 | `fn` | `scan_mov` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/scan_simple.rs` | 16 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/scan_simple.rs` | 33 | `fn` | `is_this_base` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/scan_simple.rs` | 43 | `fn` | `clear_reg` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/scan_simple.rs` | 53 | `fn` | `clobber_volatiles` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/scan_simple.rs` | 63 | `fn` | `scan_add_rcx` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/scan_simple.rs` | 75 | `fn` | `scan_xor` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/scan_simple.rs` | 96 | `fn` | `scan_or_neg1` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/scan_simple.rs` | 105 | `fn` | `scan_lea` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/scan_simple.rs` | 142 | `fn` | `scan_call` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/composite_dtor/scan_test.rs` | 13 | `fn` | `scan_test` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/scalar_deleting_dtor/delete_kind.rs` | 10 | `enum` | `DeleteKind` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/scalar_deleting_dtor/delete_kind.rs` | 20 | `fn` | `parse_delete_kind` | `pub(super)` | Parses the `if (flags & 1)` branch body (`test_idx + 2 .. done_idx`): |
| `crates/rebyte/src/systems/pattern_generator/patterns/scalar_deleting_dtor/emit.rs` | 13 | `fn` | `verify_epilogue` | `pub(super)` | Verifies the epilogue (`done_idx..len-1`): must set `rax = saved_this` and restore stack/regs. |
| `crates/rebyte/src/systems/pattern_generator/patterns/scalar_deleting_dtor/emit.rs` | 34 | `fn` | `emit_scalar_deleting_dtor` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/scalar_deleting_dtor/mod.rs` | 16 | `fn` | `byte_reg_of` | `pub(super)` | Maps 32- or 64-bit register IDs accepted by scalar deleting destructors to their low byte register. |
| `crates/rebyte/src/systems/pattern_generator/patterns/scalar_deleting_dtor/mod.rs` | 33 | `fn` | `recognize_scalar_deleting_dtor` | `pub(in crate::systems::pattern_generator)` | Recognizes MSVC scalar deleting destructors: |
| `crates/rebyte/src/systems/pattern_generator/patterns/scalar_deleting_dtor/scan.rs` | 15 | `enum` | `DtorStep` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/scalar_deleting_dtor/scan.rs` | 21 | `struct` | `ScanResult` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/scalar_deleting_dtor/scan.rs` | 27 | `fn` | `is_this_base` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/scalar_deleting_dtor/scan.rs` | 37 | `fn` | `scan_prefix` | `pub(super)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/alloc_vtable_ctor.rs` | 16 | `fn` | `recognize_alloc_vtable_ctor` | `pub(in crate::systems::pattern_generator)` | Recognizes factory / `InvokerLambda` allocator constructors: |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/copy_ctor.rs` | 17 | `fn` | `recognize_plain_copy_ctor` | `pub(in crate::systems::pattern_generator)` | Recognizes straight-line memberwise copy constructors (`[rdx + off] -> [rcx + off]` |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/init_thread_singleton.rs` | 12 | `fn` | `recognize_init_thread_singleton` | `pub(in crate::systems::pattern_generator)` | Recognizes MSVC thread-safe static local singleton getters (`_Init_thread_header` / |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/plain_ctor.rs` | 18 | `fn` | `recognize_plain_ctor` | `pub(in crate::systems::pattern_generator)` | Recognizes straight-line plain constructors that store vftable pointers, zeroes, or |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/pointer_dispatch.rs` | 22 | `fn` | `recognize_nmma_ptr_match` | `pub(in crate::systems::pattern_generator)` | Recognizes `NMMA_*` pointer-matching dispatch functions like: |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/pointer_dispatch.rs` | 158 | `fn` | `emit_nmma_ptr_match` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/ref_counted_ctor.rs` | 17 | `fn` | `recognize_nmra_ref_ctor` | `pub(in crate::systems::pattern_generator)` | Recognizes `NMRA_*` ref-counted constructors like `NMRA_10::FUN_140c290c0`: |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/ref_release.rs` | 11 | `fn` | `is_mem_free_seq` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/ref_release.rs` | 50 | `fn` | `is_refcount_destroy_seq` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/ref_release.rs` | 81 | `fn` | `parse_direct_free_call` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/ref_release.rs` | 102 | `fn` | `recognize_ref_member_release` | `pub(in crate::systems::pattern_generator)` | Recognizes `Ref<T>` / `RString` member destructors/releasers: |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/ref_release.rs` | 238 | `fn` | `recognize_atomic_global_release` | `pub(in crate::systems::pattern_generator)` | Recognizes static `RString` / ref-counted `atexit` global release: |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/registers.rs` | 15 | `fn` | `byte_reg_of` | `pub(in crate::systems::pattern_generator::patterns)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/registers.rs` | 30 | `fn` | `reg_family` | `pub(in crate::systems::pattern_generator::patterns)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/registers.rs` | 53 | `fn` | `is_volatile_reg` | `pub(in crate::systems::pattern_generator::patterns)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/registers.rs` | 87 | `fn` | `is_callee_saved_64` | `pub(in crate::systems::pattern_generator::patterns)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/registers.rs` | 94 | `fn` | `clear_reg_state` | `pub(in crate::systems::pattern_generator::patterns)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/registers.rs` | 116 | `fn` | `clobber_volatiles` | `pub(in crate::systems::pattern_generator::patterns)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/rtti_type_chain.rs` | 14 | `fn` | `recognize_rtti_type_chain` | `pub(in crate::systems::pattern_generator)` | Recognizes RTTI / `IsType` address-comparison chains: |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/thunks.rs` | 10 | `fn` | `recognize_tail_forward` | `pub(in crate::systems::pattern_generator)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/thunks.rs` | 61 | `fn` | `recognize_adjustor_thunk` | `pub(in crate::systems::pattern_generator)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/thunks.rs` | 103 | `fn` | `recognize_member_ptr_forward` | `pub(in crate::systems::pattern_generator)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/tiny_functions.rs` | 11 | `fn` | `recognize_empty_void` | `pub(in crate::systems::pattern_generator)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/tiny_functions.rs` | 26 | `fn` | `recognize_const_return` | `pub(in crate::systems::pattern_generator)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/tiny_functions.rs` | 161 | `fn` | `recognize_global_accessor` | `pub(in crate::systems::pattern_generator)` |  |
| `crates/rebyte/src/systems/pattern_generator/patterns/simple/tiny_functions.rs` | 225 | `fn` | `recognize_field_accessor` | `pub(in crate::systems::pattern_generator)` |  |
| `crates/rebyte/src/systems/pattern_generator/runner/bulk_run.rs` | 24 | `fn` | `run_gen` | `pub` | Runs standalone bulk pattern and clone generation across the named areas or units. |
| `crates/rebyte/src/systems/pattern_generator/runner/bulk_unit.rs` | 30 | `fn` | `leave_open` | `private` | Records `reason` for each of `addrs`. |
| `crates/rebyte/src/systems/pattern_generator/runner/bulk_unit.rs` | 37 | `fn` | `verdict_reason` | `pub(in crate::systems::pattern_generator)` | Names why a judged candidate was not accepted. |
| `crates/rebyte/src/systems/pattern_generator/runner/bulk_unit.rs` | 51 | `struct` | `StagedUnit` | `pub(super)` | One unit's staged candidate `.cpp` probe file and rendered blocks awaiting compilation and judging. |
| `crates/rebyte/src/systems/pattern_generator/runner/bulk_unit.rs` | 72 | `struct` | `StageContext` | `pub(super)` | Shared inputs for staging the units of one pass. |
| `crates/rebyte/src/systems/pattern_generator/runner/bulk_unit.rs` | 82 | `struct` | `JudgeUnitContext` | `pub(super)` | Shared immutable context for judging and committing one staged unit in a bulk pass. |
| `crates/rebyte/src/systems/pattern_generator/runner/bulk_unit.rs` | 97 | `fn` | `stage_unit` | `pub(super)` | Ensures the unit has a header without calling an LLM, renders candidate blocks into a |
| `crates/rebyte/src/systems/pattern_generator/runner/bulk_unit.rs` | 184 | `fn` | `judge_and_commit_unit` | `pub(super)` | Compiles (with binary-split isolation on multi-block failures), judges, checks settled |
| `crates/rebyte/src/systems/pattern_generator/runner/compile_isolation.rs` | 11 | `fn` | `compile_subset` | `pub(super)` | Compiles a subset of staged blocks for `unit` into a temporary `.cpp` probe file, |
| `crates/rebyte/src/systems/pattern_generator/runner/compile_isolation.rs` | 44 | `fn` | `isolate_compiling_blocks` | `pub(super)` | Recursively isolates compiling blocks via binary splitting when a combined multi-block |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 184 | `enum` | `Op` | `pub(in crate::systems::pattern_generator)` | One operand of a decoded instruction (`Copy`, zero heap allocations). |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 217 | `struct` | `DecodedInsn` | `pub` | One decoded x86-64 instruction with its address, byte length, Capstone mnemonic ID, prefix, and operands. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 232 | `fn` | `end` | `pub(in crate::systems::pattern_generator)` | Returns the virtual address immediately following this instruction. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 238 | `fn` | `is_plain` | `pub(in crate::systems::pattern_generator)` | Returns `true` when this instruction has no `LOCK`/`REP` prefix and matches `id`. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 244 | `fn` | `plain_mnemonic` | `pub(in crate::systems::pattern_generator)` | Returns `Some(mnemonic)` when this instruction has no `LOCK`/`REP` prefix. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 250 | `fn` | `is_lock` | `pub(in crate::systems::pattern_generator)` | Returns `true` when this instruction has a `LOCK` prefix and matches `id`. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 255 | `fn` | `fnv1a_lower` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 265 | `fn` | `trim_padding` | `pub(in crate::systems::pattern_generator)` | Strips trailing `0xCC` (`int3`) and `0x90` (`nop`) alignment padding bytes. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 274 | `fn` | `decode` | `pub(in crate::systems::pattern_generator)` | Decodes `[address, address + size)` from `orig` into a sequence of [`DecodedInsn`]s. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 362 | `fn` | `is_code_va` | `pub(in crate::systems::pattern_generator)` | Returns `true` when `va` falls in a read-only section of `orig`. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 367 | `fn` | `is_image_va` | `pub(in crate::systems::pattern_generator)` | Returns `true` when `va` falls in any mapped section of `orig`. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 373 | `fn` | `reg_is` | `pub(in crate::systems::pattern_generator)` | Returns `true` when `op` is the register `reg`. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 378 | `fn` | `reg32_to_64` | `pub(in crate::systems::pattern_generator)` | Maps 32-bit GPR IDs to their parent 64-bit GPR IDs (since 32-bit writes zero-extend to 64-bit). |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 401 | `fn` | `imm_of` | `pub(in crate::systems::pattern_generator)` | Extracts the immediate value when `op` is [`Op::Imm`]. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 409 | `fn` | `fn_name` | `pub(in crate::systems::pattern_generator)` | Formats a function symbol name (`FUN_<hex>`) for `address`. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 414 | `fn` | `dat_name` | `pub(in crate::systems::pattern_generator)` | Formats a data symbol name (`DAT_<hex>`) for `va`. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 419 | `fn` | `make_struct_for_field` | `pub(in crate::systems::pattern_generator)` | Formats a single-field helper struct declaration at `offset` bytes. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 433 | `fn` | `load_cpp_type` | `pub(in crate::systems::pattern_generator)` | Maps a load instruction + destination register + memory width to its exact C++ scalar type. |
| `crates/rebyte/src/systems/pattern_generator/runner/decoded_insn.rs` | 458 | `fn` | `store_cpp_type` | `pub(in crate::systems::pattern_generator)` | Maps a store instruction + source arg register + memory width to its exact C++ scalar type. |
| `crates/rebyte/src/systems/pattern_generator/runner/dependents.rs` | 24 | `fn` | `targets_first` | `pub(in crate::systems::pattern_generator)` | Orders `hits` so that a function another hit declares comes before that hit. Hits that |
| `crates/rebyte/src/systems/pattern_generator/runner/dependents.rs` | 52 | `fn` | `recognised_again` | `private` | Recognises an accepted generated function of `unit` again from the game's bytes, so it can |
| `crates/rebyte/src/systems/pattern_generator/runner/dependents.rs` | 70 | `fn` | `stale_callers` | `pub(super)` | The unit's accepted generated functions whose section in `source` still declares, with the |
| `crates/rebyte/src/systems/pattern_generator/runner/dependents.rs` | 103 | `fn` | `dependents` | `pub(super)` | The unit's accepted generated functions whose section in `source` declares one of `hits`. |
| `crates/rebyte/src/systems/pattern_generator/runner/dependents.rs` | 141 | `fn` | `without_sections` | `pub(in crate::systems::pattern_generator)` | Returns `source` without the `// ---- 0x<addr>` sections of `addrs`. |
| `crates/rebyte/src/systems/pattern_generator/runner/digest.rs` | 151 | `fn` | `generator_digest` | `pub` | Hex-encoded SHA-256 digest of the deterministic pattern and clone generator sources. |
| `crates/rebyte/src/systems/pattern_generator/runner/header_patch.rs` | 15 | `fn` | `is_ident_byte` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/runner/header_patch.rs` | 19 | `fn` | `boundary_before` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/runner/header_patch.rs` | 25 | `fn` | `mask_comments_and_strings` | `private` | Replaces C/C++ comment and string/char literal bytes with ASCII spaces so structural scans |
| `crates/rebyte/src/systems/pattern_generator/runner/header_patch.rs` | 82 | `fn` | `can_patch_or_use_member_header` | `pub(in super::super)` | Returns `true` when `header` either already mentions `FUN_<address>` or defines |
| `crates/rebyte/src/systems/pattern_generator/runner/header_patch.rs` | 93 | `fn` | `extract_member_decl_from_body` | `pub(in super::super)` | Derives a member declaration (`RetType FUN_<addr>(Params...);`) from an instantiated out-of-line |
| `crates/rebyte/src/systems/pattern_generator/runner/header_patch.rs` | 191 | `fn` | `find_class_close_brace` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/runner/header_patch.rs` | 260 | `fn` | `patch_member_header_decl` | `pub(in super::super)` | Replaces an exact auto-generated stub `void FUN_<addr>();` (standalone or on a packed single |
| `crates/rebyte/src/systems/pattern_generator/runner/header_patch.rs` | 353 | `fn` | `maybe_patch_member_header` | `pub(super)` | Attempts to derive and apply a safe member-header stub patch for one generated function. |
| `crates/rebyte/src/systems/pattern_generator/runner/header_patch.rs` | 372 | `fn` | `build_patched_header_for_blocks` | `pub(super)` | Applies member-header stub patches for every block in `blocks` on top of `base_header`, |
| `crates/rebyte/src/systems/pattern_generator/runner/header_patch.rs` | 393 | `fn` | `stage_trial_header` | `pub(super)` | Writes `header_text` to `inc_root/<area>/<stem>.h` and returns include paths shadowing both |
| `crates/rebyte/src/systems/pattern_generator/runner/header_patch.rs` | 415 | `fn` | `verify_header_dependents` | `pub(super)` | Re-compiles any external unit `.cpp` in `edited_area` that `#include`s the patched header, |
| `crates/rebyte/src/systems/pattern_generator/runner/render_block.rs` | 7 | `fn` | `mentions_symbol` | `pub(in crate::systems::pattern_generator)` | Checks whether a symbol identifier already appears in `text` (so conflicting `extern` |
| `crates/rebyte/src/systems/pattern_generator/runner/render_block.rs` | 28 | `fn` | `next_non_space` | `private` | Index of the first byte at or after `from` that is not white space. |
| `crates/rebyte/src/systems/pattern_generator/runner/render_block.rs` | 33 | `fn` | `matching_paren` | `private` | Index of the `)` that closes the `(` at `open`. |
| `crates/rebyte/src/systems/pattern_generator/runner/render_block.rs` | 51 | `fn` | `brace_depth_at` | `private` | Number of `{` still open at `at`, not counting braces in comments and string literals. |
| `crates/rebyte/src/systems/pattern_generator/runner/render_block.rs` | 88 | `fn` | `defines_free_function` | `pub(in crate::systems::pattern_generator)` | Returns `true` when `source` defines `symbol` as a free function at file scope: the name, |
| `crates/rebyte/src/systems/pattern_generator/runner/render_block.rs` | 123 | `fn` | `function_pointer_type` | `private` | The pointer type of the function that `decl` declares: `RET NAME(PARAMS);` gives |
| `crates/rebyte/src/systems/pattern_generator/runner/render_block.rs` | 142 | `fn` | `render_block` | `pub` | Renders a [`GeneratedFn`] as a complete `// ---- 0x<hex>` block ready to append to a `.cpp` |
| `crates/rebyte/src/systems/pattern_generator/runner/render_block.rs` | 204 | `fn` | `replace_whole_word` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/runner/render_block.rs` | 227 | `fn` | `body_declares_extern` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/runner/render_block.rs` | 234 | `fn` | `collect_dat_tokens` | `private` |  |
| `crates/rebyte/src/systems/pattern_generator/runner/single_function.rs` | 25 | `fn` | `try_generate_for_ladder` | `pub` | Attempts pattern recognition and clone propagation for a single open function before model |
| `crates/rebyte/src/systems/pattern_generator/runner/single_function.rs` | 184 | `fn` | `cascade_in_unit_clones` | `pub` | Immediately cascades clone propagation across any remaining open twins in the same `unit` |
| `crates/rebyte/src/systems/pattern_generator/runner/unit_files.rs` | 15 | `fn` | `has_defined_section` | `pub(super)` | Returns `true` when `source` already contains a `// ---- 0x<addr>` section for `address`. |
| `crates/rebyte/src/systems/pattern_generator/runner/unit_files.rs` | 21 | `fn` | `ensure_header_no_llm` | `pub(super)` | Ensures `unit` has a compilable header without invoking any model (returns `false` when a |
| `crates/rebyte/src/systems/pattern_generator/runner/unit_files.rs` | 49 | `fn` | `commit_accepted_with_clone` | `pub(crate)` | Persists an accepted candidate function via [`commit_accepted_function`] and, when |
