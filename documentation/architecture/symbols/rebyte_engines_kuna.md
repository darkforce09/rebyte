# Symbols — `rebyte_engines_kuna`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/engines/kuna/assertions.rs` | 15 | `struct` | `KunaCalleeProto` | `pub` | One verified callee prototype to assert into Kuna. |
| `crates/rebyte/src/engines/kuna/assertions.rs` | 24 | `struct` | `KunaAssertionInput` | `pub` | Passive input bundle for generating a pure-C Kuna `.kuna` assertion file. |
| `crates/rebyte/src/engines/kuna/assertions.rs` | 33 | `struct` | `KunaAssertions` | `pub` | Generated pure-C Kuna assertion text and its deterministic SHA-256 cache key. |
| `crates/rebyte/src/engines/kuna/assertions.rs` | 39 | `fn` | `sanitize_c_ident` | `pub` | Sanitizes a C++ class or field name into a valid pure-C identifier. |
| `crates/rebyte/src/engines/kuna/assertions.rs` | 60 | `fn` | `pure_c_field_type` | `pub` | Maps a C++ / mined field type into a safe pure-C scalar or pointer type plus its byte size. |
| `crates/rebyte/src/engines/kuna/assertions.rs` | 86 | `fn` | `pure_c_param_type` | `pub` | Maps an arbitrary C++ return/parameter type to a pure-C type accepted by Kuna's C parser. |
| `crates/rebyte/src/engines/kuna/assertions.rs` | 121 | `fn` | `pure_c_prototype` | `pub` | Converts a verified C++ signature (`int Foo::FUN_140123456(const RString& s, float x) const`) |
| `crates/rebyte/src/engines/kuna/assertions.rs` | 169 | `fn` | `split_top_level_commas` | `private` |  |
| `crates/rebyte/src/engines/kuna/assertions.rs` | 188 | `fn` | `strip_param_name` | `private` |  |
| `crates/rebyte/src/engines/kuna/assertions.rs` | 217 | `fn` | `build_assertions` | `pub` | Builds a pure-C Kuna `.kuna` assertion document and computes its SHA-256 cache digest. |
| `crates/rebyte/src/engines/kuna/mod.rs` | 37 | `struct` | `KunaInstall` | `pub` | Verified managed Kuna toolchain installation under `<main>/.rebyte/tools/kuna/`. |
| `crates/rebyte/src/engines/kuna/mod.rs` | 46 | `fn` | `has_compiled_x86_sla` | `pub` | Returns `true` if `specs_dir/Ghidra/Processors/x86/data/languages` contains at least one |
| `crates/rebyte/src/engines/kuna/mod.rs` | 63 | `fn` | `require_kuna_for` | `pub` | Validates that the mandatory managed Kuna binary, pre-compiled x86 `.sla` specs, and pinned |
| `crates/rebyte/src/engines/kuna/mod.rs` | 99 | `fn` | `require_kuna` | `pub` | Validates the active repository checkout's mandatory Kuna installation. |
| `crates/rebyte/src/engines/kuna/mod.rs` | 105 | `struct` | `KunaDecompiledFn` | `pub` | Cached Kuna PE64 decompilation result for one function. |
| `crates/rebyte/src/engines/kuna/mod.rs` | 116 | `fn` | `decompile_targets_cached` | `pub` | Decompiles one or more target addresses in `arma3_x64.exe` via Kuna with live pure-C |
| `crates/rebyte/src/engines/kuna/mod.rs` | 192 | `fn` | `build_unit_assertions` | `private` |  |
| `crates/rebyte/src/engines/kuna/obj_diff.rs` | 11 | `fn` | `normalized_body_lines` | `pub(super)` | Extracts the function body lines after Kuna's leading `typedef`/`struct` preamble, stripping |
| `crates/rebyte/src/engines/kuna/obj_diff.rs` | 46 | `fn` | `format_kuna_obj_diff` | `pub` | Computes a compact unified structural diff between original PE64 Kuna pseudo-C and the |
| `crates/rebyte/src/engines/kuna/obj_diff.rs` | 112 | `fn` | `diff_trial_obj` | `pub` | Decompiles `obj_path` via Kuna (`~0.14 s`), locates the target `FUN_<address:x>` function, |
| `crates/rebyte/src/engines/kuna/obj_diff.rs` | 124 | `fn` | `diff_trial_obj_with` | `pub` | Testable entry point using any [`KunaRunner`]. |
| `crates/rebyte/src/engines/kuna/runner.rs` | 52 | `struct` | `KunaFunctionOutput` | `pub` | One decompiled function returned by `kuna decompile-all --json`. |
| `crates/rebyte/src/engines/kuna/runner.rs` | 61 | `struct` | `KunaBatchOutput` | `pub` | Parsed batch output of `kuna decompile-all --json`. |
| `crates/rebyte/src/engines/kuna/runner.rs` | 69 | `trait` | `KunaRunner` | `pub` | Abstract runner trait so unit tests exercise Kuna caching, assertion wiring, and `.obj` |
| `crates/rebyte/src/engines/kuna/runner.rs` | 82 | `struct` | `SubprocessKunaRunner` | `pub` | Production subprocess [`KunaRunner`] executing `<main>/.rebyte/tools/kuna/kuna[.exe]` with |
| `crates/rebyte/src/engines/kuna/runner.rs` | 89 | `fn` | `new` | `pub` | Creates a subprocess runner bound to a verified [`KunaInstall`] and scratch temp directory. |
| `crates/rebyte/src/engines/kuna/runner.rs` | 93 | `fn` | `run_kuna` | `private` |  |
| `crates/rebyte/src/engines/kuna/runner.rs` | 169 | `fn` | `decompile_pe64` | `private` |  |
| `crates/rebyte/src/engines/kuna/runner.rs` | 214 | `fn` | `decompile_coff_obj` | `private` |  |
| `crates/rebyte/src/engines/kuna/runner.rs` | 233 | `struct` | `RawKunaJson` | `private` |  |
| `crates/rebyte/src/engines/kuna/runner.rs` | 241 | `struct` | `RawKunaFn` | `private` |  |
| `crates/rebyte/src/engines/kuna/runner.rs` | 253 | `struct` | `RawKunaAssertion` | `private` |  |
| `crates/rebyte/src/engines/kuna/runner.rs` | 259 | `fn` | `parse_kuna_json` | `pub` | Parses `kuna decompile-all --json` stdout into [`KunaBatchOutput`]. |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 11 | `struct` | `BodyLine` | `pub` | One body line: as Kuna printed it, and normalised for comparison. |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 16 | `fn` | `is_ident` | `private` |  |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 21 | `fn` | `is_pointer_cast` | `private` | `(unsigned int *)`-style pointer casts: words and stars, ending in `*`. |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 29 | `fn` | `strip_pointer_casts` | `private` |  |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 48 | `fn` | `collapse_word_parens` | `private` | `(x)` → `x` where the parentheses group a single word (not a call's argument list). |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 80 | `fn` | `is_hex` | `private` |  |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 85 | `fn` | `normalize_token` | `private` | Normalises one identifier or number token (qualified names arrive whole: `A::FUN_14…`). |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 133 | `fn` | `normalize_line` | `pub` | Normalises Kuna's synthetic names in one line: function names to `FN_<address>`, the |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 166 | `fn` | `is_local_declaration` | `private` | `type v12;` lines of Kuna's local declaration block. |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 180 | `fn` | `body_lines` | `pub` | The function body lines after Kuna's preamble and local declarations. |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 193 | `fn` | `landmark_positions` | `private` | Line index of each landmark call (`FUN_<address>`), searched forward from the previous |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 208 | `fn` | `cut_at_landmarks` | `pub` | Segments both bodies at the landmarks found on both sides, in order. Returns the kept |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 238 | `struct` | `LineDiff` | `pub` | The diff of two line sequences. |
| `crates/rebyte/src/engines/kuna/semantic_diff.rs` | 247 | `fn` | `diff_lines` | `pub` | LCS line diff on normalised text, printing Kuna's original lines. |
