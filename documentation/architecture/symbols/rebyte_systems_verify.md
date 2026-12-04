# Symbols — `rebyte_systems_verify`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/verify/check_types/mod.rs` | 17 | `struct` | `CheckConfig` | `pub` | Per-check execution budget (`runs` seeds and `seconds` wall-clock cap). |
| `crates/rebyte/src/systems/verify/check_types/mod.rs` | 26 | `fn` | `with_seconds` | `pub` | Builds a check config with default run count and an optional wall-clock override in seconds. |
| `crates/rebyte/src/systems/verify/check_types/mod.rs` | 35 | `fn` | `default` | `private` |  |
| `crates/rebyte/src/systems/verify/check_types/mod.rs` | 46 | `struct` | `FunctionCheck` | `pub` | One function's verdict and supporting evidence: byte-comparison counts, disassembly diff, |
| `crates/rebyte/src/systems/verify/check_types/mod.rs` | 76 | `fn` | `timed_out` | `pub` | Returns `true` when the emulator stopped on its time budget instead of finishing all seeds. |
| `crates/rebyte/src/systems/verify/command/changed_units.rs` | 11 | `fn` | `parse_porcelain_z` | `pub` | Parses `git status --porcelain=v1 -z -uall` output into repo-relative forward-slash paths. |
| `crates/rebyte/src/systems/verify/command/changed_units.rs` | 33 | `fn` | `changed_repo_paths` | `pub` | Collects repo-relative paths modified in the working tree / index (vs `HEAD`) plus |
| `crates/rebyte/src/systems/verify/command/changed_units.rs` | 66 | `fn` | `unit_key_from_path` | `private` |  |
| `crates/rebyte/src/systems/verify/command/changed_units.rs` | 98 | `fn` | `filter_changed_units` | `pub` | Keeps only units that `changed_paths` can affect: |
| `crates/rebyte/src/systems/verify/command/check_unit.rs` | 14 | `struct` | `Line` | `pub` | One checked function: where it is, what was recorded, and what the check found. |
| `crates/rebyte/src/systems/verify/command/check_unit.rs` | 30 | `fn` | `broken_by_time` | `pub` | Returns `true` when running out of time is what breaks at least one function of the unit, |
| `crates/rebyte/src/systems/verify/command/check_unit.rs` | 36 | `fn` | `check_loaded_unit` | `pub` | Re-checks one unit: every function with source must still earn its state. `reopen` names |
| `crates/rebyte/src/systems/verify/command/check_unit.rs` | 45 | `fn` | `check_loaded_unit_with` | `pub(super)` | Re-checks an already-loaded unit, reusing `precompiled` objects for shared custom sources |
| `crates/rebyte/src/systems/verify/command/custom_sources.rs` | 25 | `fn` | `custom_obj_name` | `pub(super)` | Builds a collision-free object filename stem for a custom or library translation unit. |
| `crates/rebyte/src/systems/verify/command/custom_sources.rs` | 55 | `fn` | `precompile_custom_sources` | `pub(super)` | Pre-compiles every shared custom/vendor `(area, source_rel, flags)` referenced by `units` |
| `crates/rebyte/src/systems/verify/command/float_audit.rs` | 19 | `fn` | `replace_fp_fast_with_precise` | `pub` | Replaces `/fp:fast` (or `-fp:fast`, case-insensitively) with `/fp:precise` in `flags`, |
| `crates/rebyte/src/systems/verify/command/float_audit.rs` | 43 | `struct` | `FloatAuditRow` | `pub` | One audited SSE/float `equivalent` function's strict-float verdict under `/fp:fast` and |
| `crates/rebyte/src/systems/verify/command/float_audit.rs` | 61 | `struct` | `FloatAuditReport` | `pub` | Aggregated read-only audit report for `--float-audit` / `--fp-precise`. |
| `crates/rebyte/src/systems/verify/command/float_audit.rs` | 78 | `fn` | `format_text` | `pub` | Formats a human-readable line-by-line report plus divergence-rate summary. |
| `crates/rebyte/src/systems/verify/command/float_audit.rs` | 131 | `fn` | `to_json` | `pub` | Serializes the report as pretty-printed JSON. |
| `crates/rebyte/src/systems/verify/command/float_audit.rs` | 136 | `fn` | `pct` | `private` |  |
| `crates/rebyte/src/systems/verify/command/float_audit.rs` | 146 | `fn` | `run_on_units` | `pub(super)` | Executes a strictly read-only IEEE-754 float audit over SSE/float `equivalent` functions in |
| `crates/rebyte/src/systems/verify/command/float_audit.rs` | 261 | `fn` | `audit_unit` | `private` |  |
| `crates/rebyte/src/systems/verify/command/float_audit.rs` | 361 | `fn` | `classify_audit_row` | `pub(super)` | Classifies a strict-float audit pair into a stable summary bucket. |
| `crates/rebyte/src/systems/verify/command/float_audit.rs` | 393 | `fn` | `eval_group_strict` | `private` |  |
| `crates/rebyte/src/systems/verify/command/reopen.rs` | 14 | `fn` | `read_source` | `pub(super)` | Reads a source file and normalises CRLF line endings to LF. |
| `crates/rebyte/src/systems/verify/command/reopen.rs` | 24 | `fn` | `write_source` | `pub(super)` | Writes `text` to `path`, creating parent folders as needed. |
| `crates/rebyte/src/systems/verify/command/reopen.rs` | 39 | `enum` | `Reopened` | `pub` | What a reopened function left behind in its unit's `.cpp` file. |
| `crates/rebyte/src/systems/verify/command/reopen.rs` | 52 | `fn` | `first_broken` | `pub(super)` | Checks `others` against a trial copy of `source`, returning the first sibling that regresses |
| `crates/rebyte/src/systems/verify/command/reopen.rs` | 95 | `fn` | `reopen` | `pub(super)` | Reopens one differing function to `open` with no source after verifying that its sibling |
| `crates/rebyte/src/systems/verify/command/reopen.rs` | 175 | `struct` | `Updated` | `pub` | Counts of promotions, reopens, and stale-review hash refreshes applied by `verify --update`. |
| `crates/rebyte/src/systems/verify/command/reopen.rs` | 182 | `fn` | `update_unit` | `pub(super)` | Applies the `Settle` decisions in `lines` to the unit `(area, stem)` and reports each change. |
| `crates/rebyte/src/systems/verify/command/run.rs` | 22 | `struct` | `VerifyOptions` | `pub` | Configuration for running unit verification. |
| `crates/rebyte/src/systems/verify/command/run.rs` | 47 | `fn` | `run` | `pub` | Runs verification over the named areas/classes (default: every unit with source), printing |
| `crates/rebyte/src/systems/verify/command/settle.rs` | 5 | `enum` | `Settle` | `pub` | Action `verify --update` writes for one checked function. |
| `crates/rebyte/src/systems/verify/command/settle.rs` | 21 | `fn` | `settle` | `pub` | Decides what `verify --update` writes for a function recorded as `state` with check `verdict`. |
| `crates/rebyte/src/systems/verify/command/settle.rs` | 27 | `fn` | `settle_with_accept` | `pub(super)` | Like [`settle`], also promoting explicitly named `--accept` `open`/`parked` functions whose |
| `crates/rebyte/src/systems/verify/command/settle.rs` | 55 | `fn` | `option_number` | `pub(super)` | Formats an optional byte count, using `"-"` when absent. |
| `crates/rebyte/src/systems/verify/command/settle.rs` | 60 | `fn` | `head` | `pub(super)` | Returns the first `keep` Unicode scalar values of `text`. |
| `crates/rebyte/src/systems/verify/command/source_block.rs` | 6 | `fn` | `marker` | `pub(super)` | Returns the section marker written above each function block in a unit's `.cpp` file. |
| `crates/rebyte/src/systems/verify/command/source_block.rs` | 12 | `fn` | `without_block` | `pub` | Returns a unit's source without the function block at `address`, removing everything from its |
| `crates/rebyte/src/systems/verify/command/source_block.rs` | 31 | `fn` | `code_only` | `pub(super)` | Returns `text` with comments, string and character literals, and preprocessor directives |
| `crates/rebyte/src/systems/verify/command/source_block.rs` | 89 | `fn` | `declares` | `private` | Checks whether `header` declares `name` before an opening brace, returning `Some(true)` for a |
| `crates/rebyte/src/systems/verify/command/source_block.rs` | 109 | `struct` | `Definition` | `private` | Byte offsets locating one top-level function definition inside a marker block. |
| `crates/rebyte/src/systems/verify/command/source_block.rs` | 121 | `fn` | `definition` | `private` | Finds the first top-level definition of `name` in `block`. |
| `crates/rebyte/src/systems/verify/command/source_block.rs` | 161 | `fn` | `without_definition` | `pub` | Returns `text` with only the definition of `FUN_<address>` removed while keeping other |
| `crates/rebyte/src/systems/verify/coverage_search/batch.rs` | 20 | `fn` | `try_run_granted` | `pub(super)` | Evaluates candidates on runs of their own, at most [`MAX_GRANTED_RUNS`] per function, so |
| `crates/rebyte/src/systems/verify/coverage_search/batch.rs` | 42 | `fn` | `beyond_left` | `pub(super)` | Whether the last stage may go on: its allowance has runs left, something is unreached, |
| `crates/rebyte/src/systems/verify/coverage_search/batch.rs` | 51 | `fn` | `try_run_beyond` | `pub(super)` | Like [`Self::try_run_granted`], for the last stage: at most `beyond_limit` per function, |
| `crates/rebyte/src/systems/verify/coverage_search/batch.rs` | 73 | `fn` | `try_run_batch` | `pub(super)` | Evaluates independent `(seed, Overrides)` candidates in parallel waves on the shared |
| `crates/rebyte/src/systems/verify/coverage_search/call_writes.rs` | 39 | `fn` | `stack_objects_of` | `private` | The stack objects a stand-in call received by pointer: the position and value of each real |
| `crates/rebyte/src/systems/verify/coverage_search/call_writes.rs` | 64 | `fn` | `call_that_received` | `pub(super)` | For a read of the function's stack at step `read`: the stand-in call that can have filled |
| `crates/rebyte/src/systems/verify/coverage_search/call_writes.rs` | 91 | `fn` | `receiver_among` | `pub(super)` | Among the stand-in calls number `first` up to but not `end`: the latest that received the |
| `crates/rebyte/src/systems/verify/coverage_search/call_writes.rs` | 116 | `fn` | `field_a_call_fills` | `pub(super)` | For a read of a stack slot the function never wrote: the stand-in call that can fill it, as |
| `crates/rebyte/src/systems/verify/coverage_search/call_writes.rs` | 139 | `fn` | `push_out_field_overrides` | `pub(super)` | For a read of a local object an earlier stand-in call received by pointer: overrides that |
| `crates/rebyte/src/systems/verify/coverage_search/call_writes.rs` | 189 | `fn` | `push_cell_write_overrides` | `pub(super)` | For a read of memory outside the stack that comes after a stand-in call: overrides that make |
| `crates/rebyte/src/systems/verify/coverage_search/call_writes.rs` | 231 | `struct` | `Refill` | `pub(super)` | A request that a stand-in call fill a field of a stack object which the function had set |
| `crates/rebyte/src/systems/verify/coverage_search/call_writes.rs` | 246 | `fn` | `stack_pointers_of` | `private` | The arguments of a stand-in call through which the callee can write to the stack: position, |
| `crates/rebyte/src/systems/verify/coverage_search/call_writes.rs` | 282 | `fn` | `push_refill_overrides` | `pub(super)` | For a read of a stack slot the function had set itself: requests that a stand-in call which |
| `crates/rebyte/src/systems/verify/coverage_search/candidate_report.rs` | 32 | `struct` | `Tally` | `private` | The counts for one jump. |
| `crates/rebyte/src/systems/verify/coverage_search/candidate_report.rs` | 43 | `fn` | `places` | `private` | `places` as text, the most frequent first: `0x… ×n, 0x… ×m`. |
| `crates/rebyte/src/systems/verify/coverage_search/candidate_report.rs` | 56 | `fn` | `candidates` | `private` | The last stage's candidates for `branch` from the run of `seed` with `base_ov`, or `None` |
| `crates/rebyte/src/systems/verify/coverage_search/candidate_report.rs` | 74 | `fn` | `counted_run` | `private` | What a check's run of `seed` with `ov`, which turns the jump in the game's trace, comes to. |
| `crates/rebyte/src/systems/verify/coverage_search/candidate_report.rs` | 96 | `fn` | `report` | `pub(super)` | Prints one line for each of `frontiers`: how many corpus entries pass the jump and how deep |
| `crates/rebyte/src/systems/verify/coverage_search/concolic.rs` | 25 | `fn` | `build_concolic_overrides` | `pub(super)` | Synthesizes targeted [`Overrides`] by inspecting concrete operands of flag-setting |
| `crates/rebyte/src/systems/verify/coverage_search/concolic.rs` | 37 | `fn` | `is_flag_setter` | `pub(super)` | Whether a traced step of kind `op_kind` sets the flags a branch reads: `cmp`/`test`/`ucomis*` |
| `crates/rebyte/src/systems/verify/coverage_search/concolic.rs` | 47 | `fn` | `compare_of` | `pub(super)` | The step whose flags the conditional jump at step `jump` reads, when `accepts` takes its |
| `crates/rebyte/src/systems/verify/coverage_search/concolic.rs` | 67 | `fn` | `concolic_overrides` | `pub(super)` | [`build_concolic_overrides`] with the choice of flag setters: see [`is_flag_setter`]. With |
| `crates/rebyte/src/systems/verify/coverage_search/concolic.rs` | 243 | `fn` | `candidate_flip_values` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/concolic.rs` | 274 | `fn` | `push_arg_override` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/concolic.rs` | 292 | `fn` | `push_mem_override` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/concolic.rs` | 310 | `fn` | `push_call_override` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/explain.rs` | 21 | `fn` | `enabled` | `pub(super)` | Whether `REBYTE_EXPLAIN_UNREACHED` is set. |
| `crates/rebyte/src/systems/verify/coverage_search/explain.rs` | 28 | `fn` | `place` | `private` | Names where the memory `step` reads lives: a stack object a call filled, a value the function |
| `crates/rebyte/src/systems/verify/coverage_search/explain.rs` | 58 | `fn` | `stored_local` | `private` | For a stack slot the function stored into at `store` and reads at `read`: where it stored |
| `crates/rebyte/src/systems/verify/coverage_search/explain.rs` | 80 | `fn` | `describe` | `private` | What the conditional branch at step `idx` of `traced` depends on. |
| `crates/rebyte/src/systems/verify/coverage_search/explain.rs` | 131 | `fn` | `explain_unreached` | `pub(super)` | Prints one line for each of `frontiers`, the branches of the function at `function` that |
| `crates/rebyte/src/systems/verify/coverage_search/explain.rs` | 169 | `fn` | `report` | `pub(super)` | Prints the report for the function `runner` searched, when it is asked for and something is |
| `crates/rebyte/src/systems/verify/coverage_search/last_stage.rs` | 61 | `struct` | `Added` | `private` | The lists of one traced run, each with a limit of its own so no kind takes another's place. |
| `crates/rebyte/src/systems/verify/coverage_search/last_stage.rs` | 77 | `fn` | `memory` | `private` | For memory a compare depends on, read at step `read` before step `before`: a call that |
| `crates/rebyte/src/systems/verify/coverage_search/last_stage.rs` | 122 | `fn` | `shifted_cell` | `private` | For a cell that reaches the left side of `cmp` a small constant apart (`lea rdi, [rax + |
| `crates/rebyte/src/systems/verify/coverage_search/last_stage.rs` | 154 | `fn` | `argument` | `private` | For an integer entry argument a compare depends on: the values solved through a |
| `crates/rebyte/src/systems/verify/coverage_search/last_stage.rs` | 175 | `fn` | `shifted_solutions` | `private` | Values for an origin that reached the compare shifted by a small constant (`sub eax, 1` once |
| `crates/rebyte/src/systems/verify/coverage_search/last_stage.rs` | 192 | `struct` | `AddedOverrides` | `pub(super)` | What [`added_overrides`] makes of one traced run: overrides to run as they are, and requests |
| `crates/rebyte/src/systems/verify/coverage_search/last_stage.rs` | 200 | `fn` | `added_overrides` | `pub(super)` | The overrides of this stage for one traced run, for the branches of `frontiers` it passes at |
| `crates/rebyte/src/systems/verify/coverage_search/last_stage.rs` | 300 | `fn` | `frontier_pass` | `private` | One pass over the corpus: for each entry not in `visited` that passes a branch still open, |
| `crates/rebyte/src/systems/verify/coverage_search/last_stage.rs` | 381 | `fn` | `switch_pass` | `private` | For each indirect jump of the function a corpus entry passes: every index its range check |
| `crates/rebyte/src/systems/verify/coverage_search/last_stage.rs` | 427 | `fn` | `last_stage` | `pub(super)` | Stage D. Its first pass is [`frontier_pass`] over the corpus the stages before left. When |
| `crates/rebyte/src/systems/verify/coverage_search/pointer_mutations.rs` | 25 | `fn` | `append_pointer_mutations` | `pub(super)` | Appends self-referential pointer (`base ± disp`), 8-byte relational pointer-pair, and |
| `crates/rebyte/src/systems/verify/coverage_search/pointer_mutations.rs` | 156 | `fn` | `append_relational_pair_mutations` | `pub(super)` | Appends 32-bit relational read-pair overrides (`count == capacity`, `count == capacity ± 1`), |
| `crates/rebyte/src/systems/verify/coverage_search/refill.rs` | 30 | `fn` | `borne_out` | `private` | Whether our candidate's run `ours` bears `refill` out. |
| `crates/rebyte/src/systems/verify/coverage_search/refill.rs` | 77 | `fn` | `confirmed_refills` | `pub(super)` | The overrides of `refills`, made from the run of `seed` with `base_ov`, that our candidate's |
| `crates/rebyte/src/systems/verify/coverage_search/repairs.rs` | 20 | `fn` | `looks_bad_ptr` | `private` |  |
| `crates/rebyte/src/systems/verify/coverage_search/repairs.rs` | 26 | `fn` | `repair_faulting_breakthrough` | `pub(super)` | Repairs a run that crossed into unreached instructions and then faulted downstream |
| `crates/rebyte/src/systems/verify/coverage_search/repairs.rs` | 164 | `fn` | `repair_hanging_breakthrough` | `pub(super)` | Repairs a run that crossed into unreached instructions and then hit `Status::Hang` |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 35 | `struct` | `GuidedDiff` | `pub(crate)` | A real divergence uncovered by a coverage-guided run. |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 44 | `enum` | `CoverageOutcome` | `pub(crate)` | Outcome of Phase 2 coverage-guided search so callers distinguish a clean |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 51 | `struct` | `CorpusEntry` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 58 | `fn` | `covers_offset` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 64 | `fn` | `active_frontiers` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 76 | `fn` | `has_reached_indirect_jump` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 82 | `fn` | `encode_int_le` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 86 | `fn` | `canonical_overrides` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 94 | `struct` | `GuidedRunner` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 118 | `fn` | `carries_guess` | `pub(super)` | Whether `overrides` carries one of the `guessed` fills. |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 129 | `fn` | `run_limit` | `pub(super)` | How many guided runs this function may have had by now. |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 133 | `fn` | `budget_left` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 140 | `fn` | `try_run` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 149 | `fn` | `try_run_without_repair` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 158 | `fn` | `try_run_inner` | `private` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 223 | `fn` | `trace_game` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 233 | `fn` | `our_spec` | `private` | The run of our candidate for `seed` with `overrides`. |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 265 | `fn` | `trace_ours_steps` | `pub(super)` | A traced run of our candidate for `seed` with `overrides`, with room for `steps` |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 277 | `fn` | `trace_game_steps` | `pub(super)` | [`Self::trace_game`], with room for `steps` executed instructions in the trace when given. |
| `crates/rebyte/src/systems/verify/coverage_search/search.rs` | 328 | `fn` | `improve_coverage` | `pub(crate)` | Runs Phase 2 coverage-guided seeding after Phase 1 agrees on every run yet leaves |
| `crates/rebyte/src/systems/verify/coverage_search/search_stages.rs` | 18 | `fn` | `ptr_entry_slots` | `private` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search_stages.rs` | 37 | `fn` | `pointer_burst_stage` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search_stages.rs` | 282 | `fn` | `frontier_mutation_stage` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/search_stages.rs` | 372 | `fn` | `random_edit_stage` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/switch_cases.rs` | 30 | `fn` | `range_check` | `private` | The range check of the indirect jump at step `jump`: the nearest compare before it, when a |
| `crates/rebyte/src/systems/verify/coverage_search/switch_cases.rs` | 42 | `fn` | `other_indices` | `private` | The values of an origin that give each other index up to `bound`, when the origin held |
| `crates/rebyte/src/systems/verify/coverage_search/switch_cases.rs` | 54 | `fn` | `width_mask` | `private` |  |
| `crates/rebyte/src/systems/verify/coverage_search/switch_cases.rs` | 65 | `fn` | `switch_overrides` | `pub(super)` | For the indirect jump at `jump_va` that `traced` passes: one override for each index its |
| `crates/rebyte/src/systems/verify/coverage_search/targeted_mutations.rs` | 19 | `struct` | `FrontierHints` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/targeted_mutations.rs` | 28 | `fn` | `collect_hints` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/targeted_mutations.rs` | 77 | `fn` | `callee_wide_mutations` | `pub(super)` | One answer for every stand-in call to a callee, for the callees of the traced run's last |
| `crates/rebyte/src/systems/verify/coverage_search/targeted_mutations.rs` | 124 | `fn` | `build_targeted_mutations` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/trial_inputs.rs` | 16 | `enum` | `Input` | `pub(super)` | One input of a run that a compare depends on. |
| `crates/rebyte/src/systems/verify/coverage_search/trial_inputs.rs` | 34 | `enum` | `Reading` | `pub(super)` | How a number becomes the bits of an input. |
| `crates/rebyte/src/systems/verify/coverage_search/trial_inputs.rs` | 42 | `fn` | `set` | `pub(super)` | `base` with this input set to the number `value`, or `None` when `base` already sets |
| `crates/rebyte/src/systems/verify/coverage_search/trial_inputs.rs` | 131 | `fn` | `inputs_of` | `pub(super)` | The inputs the compare at step `cmp` of `traced` depends on, the nearest first, each with |
| `crates/rebyte/src/systems/verify/coverage_search/trial_solver.rs` | 50 | `struct` | `Branch` | `pub(super)` | A branch of the function: where it stands, where it jumps, and whether that is out of the |
| `crates/rebyte/src/systems/verify/coverage_search/trial_solver.rs` | 58 | `fn` | `of` | `pub(super)` | `branch` of the function at `function`. |
| `crates/rebyte/src/systems/verify/coverage_search/trial_solver.rs` | 70 | `struct` | `Seen` | `private` | What one trace shows of a branch: whether it was taken, and the difference of the two |
| `crates/rebyte/src/systems/verify/coverage_search/trial_solver.rs` | 76 | `fn` | `signed` | `private` | A compared value as a signed number: 32 bits wide when it fits, as most compares are. |
| `crates/rebyte/src/systems/verify/coverage_search/trial_solver.rs` | 85 | `fn` | `passing` | `private` | The first passing of `branch` in `traced`, with the step of its compare. |
| `crates/rebyte/src/systems/verify/coverage_search/trial_solver.rs` | 94 | `fn` | `observe` | `private` |  |
| `crates/rebyte/src/systems/verify/coverage_search/trial_solver.rs` | 125 | `fn` | `next_values` | `private` | The values to try next, from the trials so far (`None` where the run no longer came to the |
| `crates/rebyte/src/systems/verify/coverage_search/trial_solver.rs` | 170 | `fn` | `untried_values` | `pub(super)` | The values of [`next_values`] as the input takes them (whole numbers for an integer |
| `crates/rebyte/src/systems/verify/coverage_search/trial_solver.rs` | 187 | `fn` | `turn_with` | `private` | Tries values of `input`, read as `reading`, until `branch` goes the other way than `first` |
| `crates/rebyte/src/systems/verify/coverage_search/trial_solver.rs` | 233 | `fn` | `turn` | `pub(super)` | An override that turns `branch`, which `traced` (the run of `seed` with `base_ov`) passes, |
| `crates/rebyte/src/systems/verify/coverage_search/trial_solver.rs` | 303 | `fn` | `trial_pass` | `pub(super)` | One pass over the corpus: for each entry not in `visited` that passes a branch still open, |
| `crates/rebyte/src/systems/verify/coverage_search/valid_seed_boost.rs` | 60 | `fn` | `boost_valid_runs` | `pub(crate)` | When Phase 1 reached every instruction (`coverage == 1.0`) yet accumulated fewer than |
| `crates/rebyte/src/systems/verify/coverage_search/valid_seed_boost.rs` | 260 | `fn` | `high_fault_corpus_bootstrap` | `pub(super)` | High-fault corpus bootstrap invoked inside `pointer_burst_stage` when Phase 1 skipped/faulted |
| `crates/rebyte/src/systems/verify/coverage_search/way_back.rs` | 51 | `struct` | `Goal` | `pub(super)` | The open jump being worked on. |
| `crates/rebyte/src/systems/verify/coverage_search/way_back.rs` | 69 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/way_back.rs` | 92 | `struct` | `Run` | `pub(super)` | A run that left the ways to the jump. |
| `crates/rebyte/src/systems/verify/coverage_search/way_back.rs` | 106 | `enum` | `Keep` | `private` | Which runs that left the ways are kept. |
| `crates/rebyte/src/systems/verify/coverage_search/way_back.rs` | 120 | `enum` | `Move` | `pub(super)` | What following a list of inputs comes to. |
| `crates/rebyte/src/systems/verify/coverage_search/way_back.rs` | 132 | `fn` | `follow` | `private` | Traces the game with each of `made`, inputs for the jump at `target` of the run `from`, |
| `crates/rebyte/src/systems/verify/coverage_search/way_back.rs` | 238 | `fn` | `targets_of` | `private` | The jumps to send the other way for `run`: the one it left the ways at, then the nearest |
| `crates/rebyte/src/systems/verify/coverage_search/way_back.rs` | 273 | `fn` | `furthest_first` | `pub(super)` | `most` of `runs`, the ones that came furthest first: half the places go to those, the other |
| `crates/rebyte/src/systems/verify/coverage_search/way_back.rs` | 294 | `fn` | `direct` | `pub(super)` | The first moves for the open jump, from the corpus entry with `base_ov`: its own inputs (the |
| `crates/rebyte/src/systems/verify/coverage_search/way_back.rs` | 396 | `fn` | `way_back` | `pub(super)` | For each run of `level`, which left the ways to the open jump: the inputs for the jump it |
| `crates/rebyte/src/systems/verify/coverage_search/way_mend.rs` | 26 | `fn` | `mend` | `pub(super)` | Works on the run with `overrides`, whose trace `traced` takes the open side of the goal's |
| `crates/rebyte/src/systems/verify/coverage_search/way_moves.rs` | 35 | `enum` | `Fate` | `pub(super)` | What the game's trace with one input shows of a jump. |
| `crates/rebyte/src/systems/verify/coverage_search/way_moves.rs` | 48 | `fn` | `fate` | `pub(super)` | What `steps` show of the conditional jump at `jump`, whose side at `wanted` is the one to |
| `crates/rebyte/src/systems/verify/coverage_search/way_moves.rs` | 76 | `fn` | `steps_on_the_ways` | `pub(super)` | How many instructions the run of `steps` ran before it left the instructions of `ways`. |
| `crates/rebyte/src/systems/verify/coverage_search/way_moves.rs` | 84 | `fn` | `side_taken` | `pub(super)` | Where the run of `steps` goes from its first passing of the jump at `va`. |
| `crates/rebyte/src/systems/verify/coverage_search/way_moves.rs` | 94 | `fn` | `neighbours` | `private` | Values for an input of value `origin` that reaches one side of `cmp` unchanged or a small |
| `crates/rebyte/src/systems/verify/coverage_search/way_moves.rs` | 116 | `fn` | `neighbour_overrides` | `private` | For the integer compare of `branch` in `traced`: each cell, call result and entry argument |
| `crates/rebyte/src/systems/verify/coverage_search/way_moves.rs` | 182 | `struct` | `Candidates` | `pub(super)` | Inputs for one jump of one run. |
| `crates/rebyte/src/systems/verify/coverage_search/way_moves.rs` | 192 | `fn` | `candidates_of` | `pub(super)` | The inputs the last stage makes for `branch` alone from `traced`, the run with `base_ov`, |
| `crates/rebyte/src/systems/verify/coverage_search/way_moves.rs` | 251 | `fn` | `deciding_jumps` | `pub(super)` | The conditional jumps of `traced` that may decide which value the jump at `jump` tests: those |
| `crates/rebyte/src/systems/verify/coverage_search/way_moves.rs` | 293 | `fn` | `bases_without_an_input` | `pub(super)` | `base_ov` without one of the inputs it sets, for each such input the compare of `branch` |
| `crates/rebyte/src/systems/verify/coverage_search/way_moves.rs` | 336 | `fn` | `pointer_fixes` | `pub(super)` | For the jump at `jump` in `traced`, the run with `base_ov`: an object for each pointer cell |
| `crates/rebyte/src/systems/verify/coverage_search/way_moves.rs` | 356 | `fn` | `objects_behind` | `pub(super)` | `base_ov` with an object for each pointer cell the instruction at step `at` of `traced` reads |
| `crates/rebyte/src/systems/verify/coverage_search/way_search.rs` | 58 | `struct` | `Waiting` | `private` | The runs that left the ways to one jump, waiting for their way back. |
| `crates/rebyte/src/systems/verify/coverage_search/way_search.rs` | 66 | `struct` | `WayBudget` | `pub(super)` | What the pass has left of its allowances for one function, and what it has worked on. |
| `crates/rebyte/src/systems/verify/coverage_search/way_search.rs` | 79 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/coverage_search/way_search.rs` | 94 | `fn` | `starting_runs` | `private` | The runs of `specs` (inputs, and the jumps sent the other way to make them) that leave the |
| `crates/rebyte/src/systems/verify/coverage_search/way_search.rs` | 127 | `fn` | `way_pass` | `pub(super)` | One pass over the open jumps. First each gets the inputs for itself, from the first corpus |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/build.rs` | 16 | `fn` | `build_divergence` | `pub` | Builds a rich [`Divergence`] report from traced runs of the orig and our candidate. |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/build.rs` | 27 | `fn` | `build_divergence_with_strict` | `pub(super)` | Like [`build_divergence`], enforcing strict IEEE-754 float comparison when `strict_float` is set. |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/call_lines.rs` | 13 | `fn` | `format_call_line` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/call_lines.rs` | 136 | `fn` | `first_call_divergence` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/call_lines.rs` | 284 | `fn` | `earliest_write_order` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/call_lines.rs` | 300 | `fn` | `format_call_window` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/checkpoints.rs` | 12 | `fn` | `format_hang_loop` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/checkpoints.rs` | 24 | `fn` | `checkpoints_match` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/checkpoints.rs` | 30 | `fn` | `build_region_checkpoints` | `pub(super)` | Produces up to 6 concise region-checkpoint / hang-loop localization lines comparing |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/replay.rs` | 20 | `fn` | `run_traced_pair` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/replay.rs` | 123 | `fn` | `diagnose_seed_with_overrides` | `pub(in crate::systems::verify::emulation_check)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/replay.rs` | 146 | `fn` | `diagnose_single_seed` | `pub` | Replays one specific `seed` on a compiled COFF object and returns its full M1 |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/text.rs` | 11 | `fn` | `format_head_capped` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/text.rs` | 26 | `fn` | `format_tail_capped` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/text.rs` | 42 | `fn` | `format_divergence` | `pub` | Formats a [`Divergence`] report as concise, high-signal markdown for LLM feedback and L3 tools, |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/text.rs` | 47 | `fn` | `format_divergence_with_options` | `pub` | Formats a [`Divergence`] report, toggling `region_checkpoints` rendering via `include_checkpoints`. |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/value_format.rs` | 12 | `fn` | `short_decl_name` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/value_format.rs` | 20 | `fn` | `build_addr_names` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/value_format.rs` | 45 | `fn` | `is_arena_ptr` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/value_format.rs` | 49 | `fn` | `sign_extend` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/value_format.rs` | 58 | `fn` | `format_float32_hint` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/value_format.rs` | 67 | `fn` | `label_address` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/value_format.rs` | 101 | `fn` | `format_value` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/divergence/value_format.rs` | 137 | `fn` | `format_bytes_value` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/cache_key.rs` | 11 | `fn` | `checker_digest` | `pub(crate)` | The checker's own digest: any change to it invalidates the verdict cache. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/cache_key.rs` | 24 | `fn` | `checker_digest_hex` | `pub(crate)` | Hex-encoded [`checker_digest`] (matching `cache.verdicts.checker_digest` and |
| `crates/rebyte/src/systems/verify/emulation_check/runner/cache_key.rs` | 29 | `fn` | `digest_slot` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/cache_key.rs` | 40 | `fn` | `digest_signature` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/check.rs` | 23 | `fn` | `resolve_signatures` | `pub(in crate::systems::verify::emulation_check)` | Resolves the target function's own signature and all direct-callee signatures from demangled |
| `crates/rebyte/src/systems/verify/emulation_check/runner/check.rs` | 105 | `fn` | `handed_objects` | `pub` | What our declarations say of the objects the calls of the function at `found` are handed: |
| `crates/rebyte/src/systems/verify/emulation_check/runner/check.rs` | 123 | `fn` | `check` | `pub` | Runs the orig's function at `address` and the object's version of it side by side. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/coverage_tracker.rs` | 9 | `struct` | `CoverageTracker` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/coverage_tracker.rs` | 17 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/coverage_tracker.rs` | 26 | `fn` | `all_reached` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/coverage_tracker.rs` | 30 | `fn` | `is_reached` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/coverage_tracker.rs` | 36 | `fn` | `missed_count` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/coverage_tracker.rs` | 40 | `fn` | `ratio` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/coverage_tracker.rs` | 44 | `fn` | `has_unreached_in` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/coverage_tracker.rs` | 61 | `fn` | `add_blocks` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/coverage_tracker.rs` | 83 | `fn` | `missed` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/emulation_threads.rs` | 7 | `struct` | `ActiveGuard` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/emulation_threads.rs` | 10 | `fn` | `enter` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/emulation_threads.rs` | 17 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/emulation_threads.rs` | 24 | `fn` | `run_on_emulation_threads` | `pub(super)` | Executes `f` inside the global scheduler's shared emulation thread pool without ever |
| `crates/rebyte/src/systems/verify/emulation_check/runner/float_bank.rs` | 140 | `fn` | `strict_extra_floats` | `pub(super)` | Builds extra memory-seeding float constants so pointer-based float/SSE functions also receive |
| `crates/rebyte/src/systems/verify/emulation_check/runner/float_bank.rs` | 164 | `fn` | `bank_seed_overrides` | `pub` | Returns the deterministic `(seed, overrides)` pair for corner-bank index `idx` in `0..256`. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/float_bank.rs` | 241 | `fn` | `run_strict_float_bank` | `pub(super)` | Executes all [`STRICT_FLOAT_BANK_SEEDS`] deterministic IEEE-754 corner-case inputs. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 14 | `fn` | `is_populated` | `pub(in crate::systems::verify::emulation_check)` | Lock-free check indicating whether any entry has been inserted into the global `orig_cache`. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 32 | `fn` | `estimate_run_bytes` | `private` | Estimates the heap footprint of a `Run` for bounded cache admission and eviction. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 48 | `struct` | `OrigRunKey` | `pub(in crate::systems::verify::emulation_check)` | Lookup key for a cached deterministic `orig` run (never used with `Overrides` or tracing). |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 57 | `struct` | `CachedOrigRun` | `private` | Cached `orig` run plus whether its `covered` block set was recorded during execution. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 64 | `struct` | `CacheShard` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 71 | `fn` | `new` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 79 | `fn` | `next_tick` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 84 | `fn` | `evict_for` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 115 | `fn` | `shards` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 120 | `fn` | `shard_index` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 131 | `fn` | `compute_orig_context_hash` | `pub(in crate::systems::verify::emulation_check)` | Computes a 128-bit context hash over every input that affects deterministic `orig` execution. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 208 | `fn` | `hash_indirect_hints` | `pub(in crate::systems::verify::emulation_check)` | Deterministic 64-bit hash of indirect call-site hints (`0` when empty or all `None`). |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 237 | `fn` | `get` | `pub(in crate::systems::verify::emulation_check)` | Looks up a cached `orig` run; returns `Some` iff the entry satisfies `need_coverage`. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/orig_cache.rs` | 258 | `fn` | `insert` | `pub(in crate::systems::verify::emulation_check)` | Inserts a cached `orig` run, upgrading an existing coverage-less entry when `has_coverage` is `true`. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/report.rs` | 8 | `struct` | `Options` | `pub` | How a check runs: how many seeds, how much agreement and coverage a verdict needs. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/report.rs` | 19 | `fn` | `default` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/report.rs` | 33 | `enum` | `DivergenceKind` | `pub` | Which observation of a failing seed differs first between the game and our candidate. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/report.rs` | 52 | `fn` | `as_str` | `pub` | The kind's name as it appears in reports and run totals. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/report.rs` | 70 | `struct` | `Divergence` | `pub` | Rich diagnostic report for the first failing seed: |
| `crates/rebyte/src/systems/verify/emulation_check/runner/report.rs` | 105 | `struct` | `Report` | `pub` | One check's verdict and the evidence for it. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/report.rs` | 133 | `struct` | `Target` | `pub` | One check's inputs: which function, and where its context lives. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/report.rs` | 149 | `struct` | `ProgressCallback` | `pub` | Live tick `(completed, total)` every 250 runs, for the dashboard's emulator |
| `crates/rebyte/src/systems/verify/emulation_check/runner/report.rs` | 152 | `fn` | `fmt` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_accumulator.rs` | 12 | `struct` | `RunAccumulator` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_accumulator.rs` | 23 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_accumulator.rs` | 35 | `fn` | `record_status` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_accumulator.rs` | 44 | `fn` | `fault_count` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_accumulator.rs` | 48 | `fn` | `statuses_map` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_accumulator.rs` | 59 | `fn` | `build_diff_report` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_accumulator.rs` | 86 | `fn` | `apply` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_diff.rs` | 12 | `fn` | `on_stack` | `pub(in crate::systems::verify::emulation_check)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_diff.rs` | 20 | `fn` | `indirect_slot_value` | `pub(in crate::systems::verify::emulation_check)` | Extracts and masks the `position`-th Win64 ABI argument value of `slot` from an |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_diff.rs` | 42 | `fn` | `slot_location` | `pub(in crate::systems::verify::emulation_check)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_diff.rs` | 59 | `fn` | `f32_ulp_distance` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_diff.rs` | 76 | `fn` | `f64_ulp_distance` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_diff.rs` | 94 | `fn` | `format_strict_float_detail` | `pub(in crate::systems::verify::emulation_check)` | Formats bit-exact IEEE-754 float/double mismatch details (hex bits, decoded values, ULP or kind). |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_diff.rs` | 130 | `fn` | `float_differs` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_diff.rs` | 142 | `fn` | `differences` | `pub` | What differs between the orig's run and recomp, as model feedback. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/run_diff.rs` | 148 | `fn` | `differences_with_options` | `pub` | Like [`differences`], enforcing bit-exact IEEE-754 float/double equality (rejecting `-0.0` |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 16 | `enum` | `SeedOutcome` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 35 | `fn` | `seed` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 44 | `struct` | `SeedContext` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 67 | `enum` | `OrigRun` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 76 | `fn` | `deref` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 86 | `fn` | `take_covered` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 97 | `fn` | `eval_seed` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 106 | `fn` | `indirect_hints_from_calls` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 121 | `fn` | `run_orig_maybe_cached` | `private` | Runs `orig` at `block_limit`, bypassing the global `orig_cache` mutex on fast native `FastVM` |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 161 | `fn` | `count_seeding` | `pub(crate)` | Whether objects are seeded with reference counts for a function that counts references |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 166 | `fn` | `eval_seed_with_overrides` | `pub(crate)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 180 | `fn` | `seed_specs` | `private` | The two runs of one seed: the game's code and ours, on the same inputs. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_eval.rs` | 242 | `fn` | `compare_runs` | `private` | Runs both versions of one seed and judges them: skipped, agreed, or differs. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_loop.rs` | 27 | `fn` | `run_all` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_loop.rs` | 393 | `struct` | `SerialBatch` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_loop.rs` | 400 | `fn` | `run_serial_batch` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_loop.rs` | 451 | `fn` | `guided_diff_report` | `private` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_loop.rs` | 480 | `fn` | `round3` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_trace.rs` | 17 | `fn` | `reads_of` | `private` | The memory outside the stack a traced run reads: the reading instruction and the address of |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_trace.rs` | 38 | `fn` | `only_reads` | `private` | The first reads of `mine` at addresses `theirs` never reads, as `instruction:address`. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_trace.rs` | 51 | `fn` | `last_jumps` | `private` | The last conditional jumps of a traced run, each once and in the order passed, with the two |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_trace.rs` | 80 | `fn` | `runs_apart` | `private` | For two runs of one seed that end or are judged differently: how long each trace is, the |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_trace.rs` | 98 | `fn` | `arguments_of` | `private` | What each call of a run got in the four integer argument registers and, where the call site |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_trace.rs` | 114 | `fn` | `traced_function` | `private` | The function `REBYTE_TRACE_CALLS` names, and the callee it narrows the output to. |
| `crates/rebyte/src/systems/verify/emulation_check/runner/seed_trace.rs` | 131 | `fn` | `trace_seed` | `pub(super)` | Debugging aid (`REBYTE_TRACE_CALLS`): runs both versions once more for this seed, the game's |
| `crates/rebyte/src/systems/verify/emulation_check/runner/verdict_record.rs` | 16 | `fn` | `fingerprint` | `pub` | A verdict's cache key: the checker, the address, the parameters, the linked code, |
| `crates/rebyte/src/systems/verify/emulation_check/runner/verdict_record.rs` | 44 | `fn` | `fingerprint_with_strict` | `pub` | Like [`fingerprint`], incorporating a strict-float domain separator when `strict_float` is |
| `crates/rebyte/src/systems/verify/emulation_check/runner/verdict_record.rs` | 94 | `fn` | `report_from_verdict_record` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/emulation_check/runner/verdict_record.rs` | 121 | `fn` | `verdict_record_from_report` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/library_check/archive.rs` | 16 | `struct` | `ParsedArchive` | `pub` | A parsed Microsoft COFF `.lib` archive (`!<arch>\n`), storing member byte ranges |
| `crates/rebyte/src/systems/verify/library_check/archive.rs` | 24 | `fn` | `from_bytes` | `pub` | Parses a COFF `.lib` archive from raw bytes. |
| `crates/rebyte/src/systems/verify/library_check/archive.rs` | 75 | `fn` | `load` | `pub` | Loads and parses a `.lib` archive from disk. |
| `crates/rebyte/src/systems/verify/library_check/archive.rs` | 84 | `fn` | `len` | `pub` | Number of non-linker archive members. |
| `crates/rebyte/src/systems/verify/library_check/archive.rs` | 89 | `fn` | `is_empty` | `pub` | Whether the archive contains no object members. |
| `crates/rebyte/src/systems/verify/library_check/archive.rs` | 94 | `fn` | `coff_member` | `pub` | Returns the raw bytes and name of member `index` when it is an x64 COFF object (`0x8664`). |
| `crates/rebyte/src/systems/verify/library_check/archive.rs` | 105 | `fn` | `find_coff_with_symbol` | `pub` | Fallback lookup when a member index moved across compiler patch versions: scans |
| `crates/rebyte/src/systems/verify/library_check/archive.rs` | 122 | `fn` | `cached_archive` | `pub(crate)` | Process-wide cache of parsed `.lib` archives so verification reads each `.lib` once. |
| `crates/rebyte/src/systems/verify/library_check/archive.rs` | 140 | `fn` | `parse_msvc_source` | `pub` | Parses `"msvc:<lib_spec>#<member_index>"` into `(<lib_spec>, <member_index>)`. |
| `crates/rebyte/src/systems/verify/library_check/archive.rs` | 151 | `fn` | `msvc_lib_dir` | `pub` | Locates the pinned MSVC x64 `.lib` directory alongside the pinned `cl.exe`. |
| `crates/rebyte/src/systems/verify/library_check/archive.rs` | 176 | `fn` | `msvc_ucrt_lib_dir` | `pub(crate)` | Locates the latest Windows SDK UCRT x64 lib directory under `.rebyte/tools/msvc/Windows Kits/10/Lib/`. |
| `crates/rebyte/src/systems/verify/library_check/archive.rs` | 193 | `fn` | `resolve_msvc_lib` | `pub` | Resolves `"msvc:<lib_spec>"` to an on-disk `.lib` path inside `.rebyte/tools/msvc/`. |
| `crates/rebyte/src/systems/verify/library_check/compare_function.rs` | 11 | `struct` | `LibraryCompare` | `pub` | Result of comparing one library COFF function against the orig executable. |
| `crates/rebyte/src/systems/verify/library_check/compare_function.rs` | 21 | `fn` | `trim_padding` | `pub(crate)` | Trims trailing x64 alignment padding (`int3` and multi-byte `nop`) from function bytes. |
| `crates/rebyte/src/systems/verify/library_check/compare_function.rs` | 26 | `fn` | `verify_jump_table` | `pub(crate)` | Verifies that an orig jump table at `resolved_va` matches every relative target offset in `rel_targets`. |
| `crates/rebyte/src/systems/verify/library_check/compare_function.rs` | 53 | `fn` | `literal_bytes` | `pub(crate)` | Returns read-only literal bytes referenced by `symbol` in `coff` when its section holds no code or relocs. |
| `crates/rebyte/src/systems/verify/library_check/compare_function.rs` | 67 | `fn` | `compare_library_function` | `pub` | Compares one COFF function against the orig bytes at `(address, size)` with full |
| `crates/rebyte/src/systems/verify/library_check/compare_function.rs` | 80 | `fn` | `compare_library_function_with_vtables` | `pub(crate)` | Compares one COFF function against orig using an explicit `vtables_by_va` lookup map. |
| `crates/rebyte/src/systems/verify/library_check/known_rows.rs` | 21 | `fn` | `file_stamp` | `private` |  |
| `crates/rebyte/src/systems/verify/library_check/known_rows.rs` | 26 | `fn` | `library_rows_cache` | `private` |  |
| `crates/rebyte/src/systems/verify/library_check/known_rows.rs` | 34 | `fn` | `invalidate_library_rows_cache` | `pub` | Clears the process-wide cache of recorded `library` rows so subsequent lookups observe |
| `crates/rebyte/src/systems/verify/library_check/known_rows.rs` | 42 | `fn` | `load_library_rows_from_disk` | `pub(crate)` | Loads all recorded `library` rows across configured library areas sorted by orig address. |
| `crates/rebyte/src/systems/verify/library_check/known_rows.rs` | 71 | `fn` | `cached_library_rows` | `pub(super)` | Process-wide cache of recorded `library` rows for the active repository root, keyed by |
| `crates/rebyte/src/systems/verify/library_check/known_rows.rs` | 112 | `fn` | `resolve_library_symbols_from` | `pub` | Resolves proven `(symbol_name -> orig_va)` bindings for a compiled vendor COFF object |
| `crates/rebyte/src/systems/verify/library_check/known_rows.rs` | 183 | `fn` | `resolve_library_symbols` | `pub` | Resolves proven `(symbol_name -> orig_va)` bindings when checking an emulator-verified |
| `crates/rebyte/src/systems/verify/library_check/verify_msvc_row.rs` | 22 | `fn` | `file_stamp` | `private` |  |
| `crates/rebyte/src/systems/verify/library_check/verify_msvc_row.rs` | 29 | `fn` | `cached_member_coff` | `private` | Parses and caches a COFF object member per `(canonical_lib_path, file_stamp, member_index)` |
| `crates/rebyte/src/systems/verify/library_check/verify_msvc_row.rs` | 56 | `fn` | `verify_msvc_row` | `pub` | Verifies a single unit row backed by `msvc:<lib>#<member>` directly against the |
| `crates/rebyte/src/systems/verify/library_check/verify_msvc_row.rs` | 62 | `fn` | `verify_msvc_row_with_seconds` | `pub` | Verifies a single unit row backed by `msvc:<lib>#<member>` directly against the |
| `crates/rebyte/src/systems/verify/library_check/vftable.rs` | 8 | `fn` | `cached_vtables_by_va` | `pub(crate)` | Process-wide cache of `vftable_va -> class_name` loaded from the Ghidra database. |
| `crates/rebyte/src/systems/verify/library_check/vftable.rs` | 14 | `fn` | `vftable_symbol_matches_class` | `pub` | Checks whether an MSVC mangled vftable symbol (`??_7<Class>@@6B...`) matches a |
| `crates/rebyte/src/systems/verify/library_check/vftable.rs` | 89 | `fn` | `is_eh_funclet` | `pub(crate)` | Returns whether a mangled symbol is an MSVC EH funclet (`?dtor$`, `?catch$`, `?fin$`, `?filt$`). |
| `crates/rebyte/src/systems/verify/non_code/globals.rs` | 20 | `fn` | `data_symbol_address` | `pub` | Extracts the virtual address from a `DAT_14xxxxxxx` or `PTR_14xxxxxxx` symbol name. |
| `crates/rebyte/src/systems/verify/non_code/globals.rs` | 43 | `fn` | `check_globals_and_rdata` | `pub` | Checks initialized `DAT_14...`/`PTR_14...` definitions and `.rdata` constants (`??_C@`, |
| `crates/rebyte/src/systems/verify/non_code/globals.rs` | 143 | `fn` | `verify_addressed_global` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/globals.rs` | 293 | `fn` | `rdata_constant_len` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 25 | `enum` | `FindingSeverity` | `pub` | Severity of a non-code verification finding. |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 35 | `enum` | `NonCodeCategory` | `pub` | Non-code COFF artifact category inspected against `OrigImage` and `analysis.db`. |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 43 | `struct` | `NonCodeFinding` | `pub` | One diagnostic finding produced during non-code verification. |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 55 | `struct` | `CategoryCounts` | `pub` | Per-category tally of inspected non-code items. |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 63 | `fn` | `merge` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 73 | `struct` | `NonCodeReport` | `pub` | Structured summary returned by non-code COFF verification across one or more units. |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 84 | `fn` | `has_mismatches` | `pub` | Returns `true` when any build failure or error-severity mismatch was detected. |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 92 | `fn` | `exit_code` | `pub` | Exit code matching `rebyte verify`: `0` on pass, `1` on mismatch. |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 97 | `fn` | `format_text` | `pub` | Formats a concise human-readable text report. |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 137 | `fn` | `to_json` | `pub` | Serializes this report as pretty-printed JSON. |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 141 | `fn` | `merge` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 153 | `struct` | `NonCodeOptions` | `pub` | Configuration for running non-code verification. |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 162 | `fn` | `inspect_object` | `pub` | Inspects one already-compiled COFF object for vtable, global/`.rdata`, and `.pdata`/`.xdata` |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 193 | `fn` | `run` | `pub` | Resolves named areas/classes (or all units with source) and runs non-code COFF verification. |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 217 | `fn` | `run_on_units` | `pub` | Runs non-code verification across pre-selected units, printing the structured summary and |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 268 | `fn` | `emit_report` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/mod.rs` | 277 | `fn` | `inspect_unit` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/unwind.rs` | 22 | `struct` | `UnwindSummary` | `pub` | Parsed summary of a PE64/COFF `UNWIND_INFO` header and unwind-code stream. |
| `crates/rebyte/src/systems/verify/non_code/unwind.rs` | 34 | `fn` | `parse_unwind_info` | `pub` | Parses an x64 `UNWIND_INFO` record, returning `None` if truncated or malformed. |
| `crates/rebyte/src/systems/verify/non_code/unwind.rs` | 130 | `fn` | `check_unwind_metadata` | `pub` | Checks `.pdata`/`.xdata` unwind metadata for each `(address, decorated_symbol)` in `functions` |
| `crates/rebyte/src/systems/verify/non_code/unwind.rs` | 199 | `fn` | `compare_unwind_pair` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/unwind.rs` | 301 | `fn` | `extract_coff_pdata` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/unwind.rs` | 332 | `fn` | `resolve_rva_reloc` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/vtables.rs` | 18 | `struct` | `CompiledVftable` | `private` | Parsed representation of one compiled `??_7...` vftable symbol inside a COFF object. |
| `crates/rebyte/src/systems/verify/non_code/vtables.rs` | 30 | `fn` | `check_vtables` | `pub` | Checks all compiled `??_7...` vftables in `coff` against `analysis.db` (`export_db`) and `orig`. |
| `crates/rebyte/src/systems/verify/non_code/vtables.rs` | 52 | `fn` | `check_vtables_with_lookup` | `pub` | Pure testable entry point checking compiled `??_7...` vftables using an injected vtable lookup. |
| `crates/rebyte/src/systems/verify/non_code/vtables.rs` | 99 | `fn` | `verify_single_vtable` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/vtables.rs` | 214 | `fn` | `extract_compiled_vftables` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/vtables.rs` | 304 | `fn` | `select_matching_vtable` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/vtables.rs` | 343 | `fn` | `extract_vftable_class_name` | `pub(super)` | Extracts the C++ class name of a `??_7...@@6B...` symbol from its demangled declaration, |
| `crates/rebyte/src/systems/verify/non_code/vtables.rs` | 390 | `fn` | `is_purecall_symbol` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/vtables.rs` | 394 | `fn` | `orig_pointer_at` | `private` |  |
| `crates/rebyte/src/systems/verify/non_code/vtables.rs` | 399 | `fn` | `orig_has_rtti_col` | `private` |  |
| `crates/rebyte/src/systems/verify/objdiff/mod.rs` | 18 | `struct` | `ObjdiffOptions` | `pub` | Configuration for [`export_objdiff`]. |
| `crates/rebyte/src/systems/verify/objdiff/mod.rs` | 29 | `struct` | `ObjdiffExport` | `pub` | Summary of exported `objdiff` artifacts. |
| `crates/rebyte/src/systems/verify/objdiff/mod.rs` | 40 | `fn` | `find_unit_for_address` | `private` |  |
| `crates/rebyte/src/systems/verify/objdiff/mod.rs` | 52 | `fn` | `resolve_include_dirs` | `private` |  |
| `crates/rebyte/src/systems/verify/objdiff/mod.rs` | 72 | `fn` | `export_objdiff` | `pub` | Exports `target.obj`, optional `base.obj`, and `objdiff.json` for `opts.address`. |
| `crates/rebyte/src/systems/verify/selftest/mod.rs` | 22 | `struct` | `PlantedBug` | `pub` | One planted bug: a small wrong edit to an accepted function that the checker must reject as |
| `crates/rebyte/src/systems/verify/selftest/mod.rs` | 30 | `fn` | `load_bugs` | `pub` | Reads the planted-bug corpus from the operation log, in the order the bugs were added. |
| `crates/rebyte/src/systems/verify/selftest/mod.rs` | 47 | `fn` | `parse_address` | `pub` | Parses a hexadecimal orig address with an optional `0x` / `0X` prefix. |
| `crates/rebyte/src/systems/verify/selftest/mod.rs` | 60 | `fn` | `python_repr` | `pub` | Formats a short snippet as a quoted string literal with escaped backslashes, quotes, and |
| `crates/rebyte/src/systems/verify/selftest/mod.rs` | 98 | `fn` | `head` | `private` | Returns the first `keep` characters of `text`. |
| `crates/rebyte/src/systems/verify/selftest/mod.rs` | 104 | `fn` | `apply_bug` | `private` | Applies one planted edit inside the address's `// ---- 0x…` source block first, falling back |
| `crates/rebyte/src/systems/verify/selftest/mod.rs` | 138 | `fn` | `plant` | `private` | Checks one planted bug, returning its formatted label and resulting verdict. |
| `crates/rebyte/src/systems/verify/selftest/mod.rs` | 212 | `fn` | `run` | `pub` | Runs the planted-bug self-test, returning `0` only when every bug is rejected as `differs`. |
| `crates/rebyte/src/systems/verify/service/cache_io.rs` | 23 | `struct` | `CachedFunctionVerdict` | `private` | Serializable subset of [`FunctionCheck`] cached inside `cache.obj_cache_index::verdict_json`. |
| `crates/rebyte/src/systems/verify/service/cache_io.rs` | 40 | `fn` | `from_check` | `private` |  |
| `crates/rebyte/src/systems/verify/service/cache_io.rs` | 53 | `fn` | `into_check` | `private` |  |
| `crates/rebyte/src/systems/verify/service/cache_io.rs` | 72 | `fn` | `is_valid_amd64_coff_bytes` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/service/cache_io.rs` | 78 | `fn` | `wanted_addresses` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/service/cache_io.rs` | 90 | `fn` | `encode_verdict_map` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/service/cache_io.rs` | 105 | `fn` | `decode_verdict_map_covering` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/service/cache_io.rs` | 122 | `fn` | `now_unix_secs` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/service/cache_io.rs` | 129 | `fn` | `write_blob_atomic` | `pub(super)` |  |
| `crates/rebyte/src/systems/verify/service/local.rs` | 17 | `struct` | `LocalVerifier` | `pub` | Direct local MSVC + emulation verifier with zero network or portable-cache overhead. |
| `crates/rebyte/src/systems/verify/service/local.rs` | 20 | `fn` | `compile_and_check` | `private` |  |
| `crates/rebyte/src/systems/verify/service/local.rs` | 70 | `fn` | `compile_only` | `private` |  |
| `crates/rebyte/src/systems/verify/service/local.rs` | 81 | `fn` | `check_object` | `private` |  |
| `crates/rebyte/src/systems/verify/service/local.rs` | 92 | `fn` | `check_siblings` | `private` |  |
| `crates/rebyte/src/systems/verify/service/local.rs` | 117 | `fn` | `diagnose_seed` | `private` |  |
| `crates/rebyte/src/systems/verify/service/mod.rs` | 27 | `enum` | `VerifyCacheHit` | `pub` | Source that satisfied a [`Verifier::compile_and_check`] request. |
| `crates/rebyte/src/systems/verify/service/mod.rs` | 38 | `struct` | `VerifyRequest` | `pub` | Request inputs for [`Verifier::compile_and_check`]. |
| `crates/rebyte/src/systems/verify/service/mod.rs` | 59 | `fn` | `new` | `pub` | Builds a standard request for `source` with default MSVC flags and `RUNS` emulator seeds. |
| `crates/rebyte/src/systems/verify/service/mod.rs` | 79 | `struct` | `VerifyResponse` | `pub` | Output of [`Verifier::compile_and_check`]. |
| `crates/rebyte/src/systems/verify/service/mod.rs` | 94 | `fn` | `coff` | `pub` | Borrows the loaded COFF object when the build succeeded. |
| `crates/rebyte/src/systems/verify/service/mod.rs` | 99 | `fn` | `obj_path` | `pub` | Borrows the retained `.obj` path on disk when the build succeeded. |
| `crates/rebyte/src/systems/verify/service/mod.rs` | 106 | `trait` | `Verifier` | `pub` | Service interface abstracting compilation, COFF equivalence checking, settled-sibling checks, |
| `crates/rebyte/src/systems/verify/service/mod.rs` | 156 | `fn` | `default_verifier` | `pub` | Returns the default workspace verifier (`CachedPeerVerifier<LocalVerifier>` when a workspace |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 32 | `struct` | `PeerFetchedBlob` | `pub` | Remote `.obj` + optional verdict payload returned by a [`PeerBlobFetcher`]. |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 49 | `trait` | `PeerBlobFetcher` | `pub` | Decoupled network hook allowing `systems/peer_sync` to supply live P2P cache lookups to |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 57 | `fn` | `install_peer_blob_fetcher` | `pub` | Installs or clears the process-wide live P2P cache fetcher (used by daemon startup/shutdown). |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 63 | `fn` | `active_peer_blob_fetcher` | `pub` | Returns the currently installed process-wide P2P cache fetcher, if any. |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 71 | `struct` | `PeerCacheConfig` | `pub` | Configuration for [`CachedPeerVerifier`]. |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 87 | `fn` | `for_workspace` | `pub` | Builds a workspace configuration pointing at `<main>/.rebyte/db/state.db` and |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 101 | `struct` | `CachedPeerVerifier` | `pub` | [`Verifier`] decorator adding portable cross-OS `.obj` / verdict cache lookup and recording |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 109 | `fn` | `new` | `pub` | Wraps `inner` with portable cache storage configured by `config`. |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 118 | `fn` | `with_remote` | `pub` | Wraps `inner` with explicit `remote` peer blob fetcher (overrides process-wide hook). |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 131 | `fn` | `for_workspace` | `pub` | Wraps `inner` using the active workspace's database and `.rebyte/cache/peer_objs/`. |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 136 | `fn` | `inner` | `pub` | Borrows the inner [`Verifier`]. |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 140 | `fn` | `portable_key_for` | `private` |  |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 149 | `fn` | `effective_remote` | `private` |  |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 153 | `fn` | `read_index` | `private` |  |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 164 | `fn` | `write_index` | `private` |  |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 178 | `fn` | `blob_path` | `private` |  |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 194 | `fn` | `load_verified_local_blob` | `private` |  |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 214 | `fn` | `try_fetch_remote_blob` | `private` |  |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 243 | `fn` | `record_local_compile` | `private` |  |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 276 | `fn` | `compile_and_check` | `private` |  |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 337 | `fn` | `compile_only` | `private` |  |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 364 | `fn` | `check_object` | `private` |  |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 376 | `fn` | `check_siblings` | `private` |  |
| `crates/rebyte/src/systems/verify/service/peer_cached.rs` | 395 | `fn` | `diagnose_seed` | `private` |  |
| `crates/rebyte/src/systems/verify/unit_check/attempt_feedback.rs` | 9 | `fn` | `no_function_feedback` | `private` | Formats actionable symbol diagnostics when a unit compiles cleanly (`no-function`) |
| `crates/rebyte/src/systems/verify/unit_check/attempt_feedback.rs` | 79 | `fn` | `divergence_hints` | `pub` | Returns targeted codegen hints when an emulator `differs` verdict matches |
| `crates/rebyte/src/systems/verify/unit_check/attempt_feedback.rs` | 167 | `fn` | `is_semantic_diff_line` | `private` |  |
| `crates/rebyte/src/systems/verify/unit_check/attempt_feedback.rs` | 177 | `fn` | `compact_diff_lines` | `private` |  |
| `crates/rebyte/src/systems/verify/unit_check/attempt_feedback.rs` | 214 | `fn` | `feedback_for` | `pub` | Formats feedback for the next attempt after a failure: build errors with hints, |
| `crates/rebyte/src/systems/verify/unit_check/attempt_feedback.rs` | 220 | `fn` | `feedback_for_with_context` | `pub` | Like [`feedback_for`], enriched with `existing_source` (for `C2371`/`C2040`/`C2556` |
| `crates/rebyte/src/systems/verify/unit_check/attempt_feedback.rs` | 231 | `fn` | `feedback_for_with_options` | `pub` | Like [`feedback_for_with_context`], additionally toggling region-checkpoint / hang-loop lines. |
| `crates/rebyte/src/systems/verify/unit_check/compile.rs` | 11 | `fn` | `tail` | `pub(super)` | Returns the last `keep` characters of `text`. |
| `crates/rebyte/src/systems/verify/unit_check/compile.rs` | 20 | `struct` | `RetainedObj` | `pub` | RAII handle holding a loaded COFF object alongside its on-disk scratch `.obj` path so |
| `crates/rebyte/src/systems/verify/unit_check/compile.rs` | 26 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/systems/verify/unit_check/compile.rs` | 31 | `fn` | `compile_unit_to_disk` | `private` |  |
| `crates/rebyte/src/systems/verify/unit_check/compile.rs` | 73 | `fn` | `compile_object_with_flags` | `pub` | Compiles `source` for `unit` using `flags` and loads its COFF object, or returns |
| `crates/rebyte/src/systems/verify/unit_check/compile.rs` | 91 | `fn` | `compile_object_retained_with_flags` | `pub` | Compiles `source` for `unit` with explicit compiler `flags` and retains the scratch `.obj` |
| `crates/rebyte/src/systems/verify/unit_check/compile.rs` | 113 | `fn` | `compile_object_retained` | `pub` | Compiles `source` for `unit` with default compiler flags and retains the scratch `.obj` |
| `crates/rebyte/src/systems/verify/unit_check/compile.rs` | 124 | `fn` | `compile_object` | `pub` | Compiles `source` for `unit` with default compiler flags and loads its COFF object, |
| `crates/rebyte/src/systems/verify/unit_check/function_identity.rs` | 18 | `fn` | `demangle_coff` | `pub(in crate::systems::verify)` | Demangles all address-bearing symbols, vftables, and `extra_targets` present in `coff`. |
| `crates/rebyte/src/systems/verify/unit_check/function_identity.rs` | 42 | `fn` | `function_identities` | `pub` | Content identity of each compiled function in `coff` (its linked code/data blobs, call-site |
| `crates/rebyte/src/systems/verify/unit_check/object_check.rs` | 22 | `fn` | `judge_coff` | `pub` | Checks `addresses` (or every row pointing to the unit's default `.cpp`) from an |
| `crates/rebyte/src/systems/verify/unit_check/object_check.rs` | 31 | `struct` | `PendingFn` | `private` |  |
| `crates/rebyte/src/systems/verify/unit_check/object_check.rs` | 39 | `fn` | `judge_coff_with_seconds` | `pub` | Checks `addresses` from an already-compiled COFF object with an optional per-call |
| `crates/rebyte/src/systems/verify/unit_check/object_check.rs` | 360 | `struct` | `CheckInputs` | `private` | Inputs for one in-process emulation check of a single compiled function. |
| `crates/rebyte/src/systems/verify/unit_check/object_check.rs` | 376 | `fn` | `check_function` | `private` | Runs the in-process emulation check for one function against the cached orig image and |
| `crates/rebyte/src/systems/verify/unit_check/object_check.rs` | 407 | `fn` | `checked_size` | `pub(in crate::systems::verify)` | The size a function is checked over: its real code size, or for a library function the |
| `crates/rebyte/src/systems/verify/unit_check/seed_diagnosis.rs` | 16 | `fn` | `diagnose_coff_seed` | `pub` | Replays one `seed` on an already-compiled COFF object for `address` in `unit`, |
| `crates/rebyte/src/systems/verify/unit_check/shadow_tu.rs` | 21 | `fn` | `build_shadow_source` | `pub` | Builds a minimal Shadow TU containing the unit preamble before the first `// ---- 0x` |
| `crates/rebyte/src/systems/verify/unit_check/siblings.rs` | 12 | `struct` | `SiblingCheckResult` | `pub` | Result of checking previously settled sibling functions in a candidate COFF object. |
| `crates/rebyte/src/systems/verify/unit_check/siblings.rs` | 21 | `fn` | `demangle_fun_overloads` | `pub` | Demangles only the clashing `FUN_14...` symbols of `coff` (zero cost when no overload clash |
| `crates/rebyte/src/systems/verify/unit_check/siblings.rs` | 42 | `fn` | `preflight_settled_baseline` | `pub` | Compiles `source_path` once before any model call to populate `baseline_identities` and detect |
| `crates/rebyte/src/systems/verify/unit_check/siblings.rs` | 95 | `fn` | `check_settled_siblings` | `pub` | Ensures `baseline_identities` contains every address in `settled` (compiling `source_path` |
| `crates/rebyte/src/systems/verify/unit_check/siblings.rs` | 108 | `fn` | `check_settled_siblings_for_target` | `pub` | Like [`check_settled_siblings`], also forcing re-verification of any settled sibling whose |
| `crates/rebyte/src/systems/verify/unit_check/siblings.rs` | 127 | `fn` | `check_settled_siblings_inner` | `private` |  |
| `crates/rebyte/src/systems/verify/unit_check/siblings.rs` | 190 | `fn` | `siblings_referencing_target` | `private` |  |
| `crates/rebyte/src/systems/verify/unit_check/source_check.rs` | 15 | `fn` | `judge_with_flags_and_seconds` | `pub` | Compiles `source` with explicit `flags` and an optional wall-clock time budget override in |
| `crates/rebyte/src/systems/verify/unit_check/source_check.rs` | 76 | `fn` | `judge_with_flags` | `pub` | Compiles `source` with explicit `flags` and returns verdicts for `addresses` (or all rows |
| `crates/rebyte/src/systems/verify/unit_check/source_check.rs` | 90 | `fn` | `judge_with_seconds` | `pub` | Compiles `source` with default flags and an optional wall-clock time budget override in |
| `crates/rebyte/src/systems/verify/unit_check/source_check.rs` | 113 | `fn` | `judge` | `pub` | Compiles `source` with default flags and returns verdicts for `addresses` (or all rows |
| `crates/rebyte/src/systems/verify/unit_check/state_rules.rs` | 8 | `fn` | `holds` | `pub` | Returns whether `verdict` keeps a function's recorded `state` valid. |
| `crates/rebyte/src/systems/verify/unit_check/state_rules.rs` | 23 | `fn` | `state_for` | `pub` | Returns the unit state earned by `verdict`, or `None` when the function stays unchanged. |
| `crates/rebyte/src/systems/verify/unit_check/state_rules.rs` | 33 | `fn` | `parse_waiver` | `pub` | Parses a comma-separated waiver cell (`0x1413ab910, 0x1413ab920`) into orig addresses. |
| `crates/rebyte/src/systems/verify/waiver/commands/inspect.rs` | 14 | `fn` | `inspect_cmd` | `pub` | Inspects unreached instructions of `review` (or `--only`) functions across `names`. |
| `crates/rebyte/src/systems/verify/waiver/commands/list.rs` | 11 | `fn` | `list_cmd` | `pub` | Lists signed waivers and audits the units for unsigned waiver cells, exiting `1` if any |
| `crates/rebyte/src/systems/verify/waiver/commands/mod.rs` | 22 | `fn` | `row_compile_spec` | `pub(super)` | Resolves a row's source path, effective compiler flags, and optional custom object stem. |
| `crates/rebyte/src/systems/verify/waiver/commands/mod.rs` | 55 | `fn` | `resolve_single_unit` | `private` | Resolves `name` to the unique unit containing `address`, failing when zero or multiple match. |
| `crates/rebyte/src/systems/verify/waiver/commands/revoke.rs` | 10 | `fn` | `revoke_cmd` | `pub` | Removes the waiver for `address` in `name` from the ledger and unit file, re-checking and |
| `crates/rebyte/src/systems/verify/waiver/commands/sign.rs` | 16 | `struct` | `SignOptions` | `pub` | Options for signing a waiver on one function. |
| `crates/rebyte/src/systems/verify/waiver/commands/sign.rs` | 27 | `fn` | `sign_cmd` | `pub` | Checks unwaived coverage for the target function, records a signed waiver in the operation log |
| `crates/rebyte/src/systems/verify/waiver/ledger/mod.rs` | 17 | `struct` | `WaiverEntry` | `pub` | One signed waiver. |
| `crates/rebyte/src/systems/verify/waiver/ledger/mod.rs` | 33 | `fn` | `unit_key` | `pub` | Returns the canonical `<area>/<stem>` unit key used in waiver records. |
| `crates/rebyte/src/systems/verify/waiver/ledger/mod.rs` | 38 | `fn` | `format_addr_list` | `pub` | Formats instruction addresses as a sorted, deduplicated comma-separated hex list. |
| `crates/rebyte/src/systems/verify/waiver/ledger/mod.rs` | 50 | `fn` | `sanitize_field` | `pub(in crate::systems::verify::waiver)` | Collapses runs of whitespace in a single waiver text field to single spaces. |
| `crates/rebyte/src/systems/verify/waiver/ledger/mod.rs` | 55 | `fn` | `utc_today` | `pub` | Returns today's UTC date formatted as `YYYY-MM-DD`. |
| `crates/rebyte/src/systems/verify/waiver/ledger/mod.rs` | 75 | `fn` | `load_ledger` | `pub` | Loads all signed waivers from the checkout's freshness-checked cache in `rebyte.db`. |
| `crates/rebyte/src/systems/verify/waiver/ledger/mod.rs` | 98 | `fn` | `save_ledger` | `pub` | Makes `entries` the project's waivers: every difference to the log becomes a `waiver.sign` or |
| `crates/rebyte/src/systems/verify/waiver/ledger/signed_check.rs` | 12 | `enum` | `WaiverCheck` | `pub` | Outcome of validating a row's waiver against a `not-covered` emulator report. |
| `crates/rebyte/src/systems/verify/waiver/ledger/signed_check.rs` | 21 | `fn` | `parse_validated_missed` | `private` |  |
| `crates/rebyte/src/systems/verify/waiver/ledger/signed_check.rs` | 58 | `fn` | `check_signed_waiver_with_entries` | `pub` | Validates whether `row_waiver` promotes `report` from `not-covered` to `equivalent` against |
| `crates/rebyte/src/systems/verify/waiver/ledger/signed_check.rs` | 88 | `fn` | `check_signed_waiver` | `pub` | Validates whether `row_waiver` promotes `report` from `not-covered` to `equivalent`, |
