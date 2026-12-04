# Symbols — `rebyte_systems_library_match`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/library_match/candidates.rs` | 13 | `struct` | `Candidate` | `pub(super)` | Pre-extracted candidate function from a `.lib` archive member or compiled `.obj` file. |
| `crates/rebyte/src/systems/library_match/candidates.rs` | 25 | `struct` | `CandidateReloc` | `pub(super)` | One relocation slot inside a pre-extracted library [`Candidate`]. |
| `crates/rebyte/src/systems/library_match/candidates.rs` | 34 | `fn` | `extract_candidates_from_coff` | `pub(super)` | Extracts all matchable function candidates and their relocation masks from `coff`. |
| `crates/rebyte/src/systems/library_match/candidates.rs` | 154 | `fn` | `check_candidate_against_target` | `pub(super)` | Checks `cand` against trimmed orig bytes at `address`, returning resolved external symbol |
| `crates/rebyte/src/systems/library_match/emulate_unmatched.rs` | 21 | `fn` | `byte_4grams` | `private` |  |
| `crates/rebyte/src/systems/library_match/emulate_unmatched.rs` | 32 | `fn` | `jaccard_4grams` | `private` |  |
| `crates/rebyte/src/systems/library_match/emulate_unmatched.rs` | 51 | `fn` | `emulate_remaining_targets` | `pub(super)` | Pass 4 (`--emulate`): checks non-byte-identical vendor functions against open targets |
| `crates/rebyte/src/systems/library_match/match_passes.rs` | 11 | `enum` | `MatchPass` | `pub(super)` | Which matching pass proved a library row. |
| `crates/rebyte/src/systems/library_match/match_passes.rs` | 24 | `struct` | `MatchedRow` | `pub(super)` | Matched library metadata assigned to one open target address. |
| `crates/rebyte/src/systems/library_match/match_passes.rs` | 34 | `fn` | `match_candidates_with_proven` | `pub(super)` | Runs the exact-seed, call-propagation, and folded-tiebreak passes over `targets` and |
| `crates/rebyte/src/systems/library_match/options.rs` | 28 | `struct` | `MatchOptions` | `pub` | Options for library matching across MSVC archives and compiled vendor sources. |
| `crates/rebyte/src/systems/library_match/options.rs` | 54 | `fn` | `default` | `private` |  |
| `crates/rebyte/src/systems/library_match/options.rs` | 73 | `struct` | `MatchSummary` | `pub` | Summary returned by [`super::run_match`]. |
| `crates/rebyte/src/systems/library_match/run.rs` | 22 | `fn` | `collect_c_cpp_sources` | `private` |  |
| `crates/rebyte/src/systems/library_match/run.rs` | 45 | `fn` | `run_match` | `pub` | Runs library matching over the named target areas or units and marks proven hits `library`. |
