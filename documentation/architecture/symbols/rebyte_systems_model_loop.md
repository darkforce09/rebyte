# Symbols — `rebyte_systems_model_loop`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite.rs` | 44 | `struct` | `RewriteVariant` | `pub` | One deterministic C++ micro-rewrite candidate produced by [`generate_nmrewrite_variants`]. |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite.rs` | 52 | `struct` | `NmRewriteMatch` | `pub` | Successful byte-identical promotion returned by [`try_nmrewrite_to_identical`]. |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite.rs` | 66 | `fn` | `diff_insn_count` | `pub` | Returns total differing instruction count from [`DiffMetrics`]. |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite.rs` | 71 | `fn` | `is_eligible_diff_distance` | `pub` | Returns `true` when `diff_insns` falls inside the near-miss window (`1..=10`). |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite.rs` | 77 | `fn` | `generate_nmrewrite_variants` | `pub` | Generates up to [`MAX_NMREWRITE_VARIANTS`] (`12`) deduplicated deterministic MSVC 14.43 |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite.rs` | 83 | `fn` | `generate_nmrewrite_variants_with_hints` | `pub` | Like [`generate_nmrewrite_variants`], prioritizing rules that match symptoms observed in |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite.rs` | 137 | `fn` | `rule_priority` | `private` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite.rs` | 171 | `fn` | `try_nmrewrite_to_identical` | `pub` | Attempts to promote an already-`equivalent` candidate within `1..=10` differing instructions |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite.rs` | 276 | `fn` | `include_search_dirs` | `private` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_rules.rs` | 10 | `fn` | `rewrite_inc_pre_post` | `pub(super)` | Rule 6: `++i` <-> `i++` (and `--i` <-> `i--`) in standalone step/expression positions. |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_rules.rs` | 44 | `fn` | `rewrite_temp_split_return` | `pub(super)` | Rule 7: Explicit temporary split on a non-trivial `return <expr>;` for register allocation. |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_rules.rs` | 66 | `fn` | `rewrite_while_do_while_guard` | `pub(super)` | Rule 8: `while (cond) { body }` -> `if (cond) { do { body } while (cond); }`. |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_rules.rs` | 90 | `fn` | `rewrite_zero_literal_unsigned` | `pub(super)` | Rule 9: Toggle `0u`/`0U` <-> `0` in comparisons and initializers. |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_rules.rs` | 115 | `fn` | `rewrite_member_addr_pin` | `pub(super)` | Rule 10: Alias-pin `p->field` -> `(&p->field)[0]` to prevent MSVC `/O2` load hoisting. |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_rules.rs` | 145 | `fn` | `rewrite_early_return_polarity` | `pub(super)` | Rule 11: Flip `if (cond) return a; return b;` -> `if (!(cond)) return b; return a;`. |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_rules.rs` | 174 | `fn` | `rewrite_interlocked_exchange_add` | `pub(super)` | Rule 12: `_InterlockedDecrement(p)` <-> `_InterlockedExchangeAdd(p, -1)` (and Increment / +1). |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 4 | `fn` | `is_ident_byte` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 8 | `fn` | `is_simple_expr` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 20 | `fn` | `find_matching_paren` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 38 | `fn` | `find_matching_brace` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 56 | `fn` | `find_keyword` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 77 | `fn` | `skip_ws` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 84 | `fn` | `replace_span` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 92 | `fn` | `scan_simple_expr_left` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 107 | `fn` | `scan_simple_expr_right` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 122 | `fn` | `mask_comments_and_strings` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 178 | `fn` | `rewrite_loop_bound_lt_ne` | `pub(super)` | Rule 1: `for (...; i < n; ...)` <-> `for (...; i != n; ...)`. |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 209 | `fn` | `rewrite_loop_counter_sign` | `pub(super)` | Rule 2: `for (int i = ...)` <-> `for (unsigned int i = ...)` (and `int32_t` <-> `uint32_t`). |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 238 | `fn` | `rewrite_if_else_ternary` | `pub(super)` | Rule 3: `if (c) a = x; else a = y;` <-> `a = (c) ? (x) : (y);`. |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 307 | `fn` | `split_simple_assign` | `private` |  |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 330 | `fn` | `rewrite_commutative_add_eq` | `pub(super)` | Rule 4: Commutative operand swap `a + b` <-> `b + a` or `a == b` <-> `b == a`. |
| `crates/rebyte/src/systems/model_loop/fixers/nmrewrite_scan.rs` | 370 | `fn` | `rewrite_ptr_null_explicit` | `pub(super)` | Rule 5: `if (ptr != nullptr)` <-> `if (ptr)` (and `== nullptr` <-> `!ptr`). |
| `crates/rebyte/src/systems/model_loop/on_accepted/mod.rs` | 12 | `fn` | `commit_model_loop_accept` | `pub(super)` | Persists an accepted model-loop candidate and, when `clone_image` is `Some`, |
| `crates/rebyte/src/systems/model_loop/runners/attempt_loop.rs` | 28 | `fn` | `run_escalation_loop` | `pub(super)` | Runs the shared escalation-step and per-attempt retry loop with cached base-page rendering, |
| `crates/rebyte/src/systems/model_loop/runners/attempt_stages.rs` | 28 | `fn` | `prepare_step_state` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/attempt_stages.rs` | 164 | `fn` | `invoke_with_warm_fallback` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/attempt_stages.rs` | 246 | `fn` | `handle_reply_failure` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/attempt_stages.rs` | 310 | `fn` | `evaluate_and_prepare_retry` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/attempt_stages.rs` | 420 | `fn` | `save_warm_session` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 19 | `struct` | `EscalationContext` | `pub(super)` | Immutable function-level inputs shared across all escalation steps and retries. |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 32 | `struct` | `AttemptEvalInput` | `pub(super)` | Per-attempt inputs handed to the serial or parallel candidate evaluator. |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 42 | `struct` | `AttemptEvalOutput` | `pub(super)` | Evaluation result returned by a serial or parallel candidate evaluator. |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 49 | `trait` | `AttemptEvaluator` | `pub(super)` | Mode-specific candidate evaluation hook implemented by serial and parallel runners. |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 55 | `struct` | `EscalationOutcome` | `pub(super)` | Final outcome after finishing or short-circuiting the escalation loop for one function. |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 67 | `fn` | `render_cached_page` | `pub(super)` | Renders the function page once per function (built for `profile`) and adds the prior |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 97 | `struct` | `LoopCarry` | `pub(super)` | Passive cross-step accumulator carried across ladder steps for one target function. |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 112 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 135 | `fn` | `finish` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 155 | `struct` | `StepState` | `pub(super)` | Passive per-step retry session state owned by one ladder step. |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 177 | `enum` | `ReplyErrorFlow` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 182 | `struct` | `AttemptDecision` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/attempt_types.rs` | 192 | `fn` | `clear_warm` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/best_of_n.rs` | 27 | `struct` | `BestOfNResult` | `pub(super)` | Outcome of a Best-of-N parallel Step-1 sampling batch: the chosen reply and its sample index. |
| `crates/rebyte/src/systems/model_loop/runners/best_of_n.rs` | 33 | `struct` | `SampleLog` | `pub(super)` | Where a model-loop call sits in its run, for its `calls` row. |
| `crates/rebyte/src/systems/model_loop/runners/best_of_n.rs` | 46 | `fn` | `record` | `pub(super)` | The call record of `reply` at this position. |
| `crates/rebyte/src/systems/model_loop/runners/best_of_n.rs` | 74 | `fn` | `try_step1_best_of_n` | `pub(super)` | Entry point from `attempt_loop`: runs Best-of-N on the first try of the first step when the |
| `crates/rebyte/src/systems/model_loop/runners/best_of_n.rs` | 105 | `struct` | `Sample` | `private` | One sample's reply and what became of it. |
| `crates/rebyte/src/systems/model_loop/runners/best_of_n.rs` | 115 | `fn` | `record_samples` | `private` | Records every sample except `chosen` as its own `calls` row with the outcome it ended under. |
| `crates/rebyte/src/systems/model_loop/runners/best_of_n.rs` | 148 | `struct` | `DraftCandidate` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/best_of_n.rs` | 159 | `fn` | `run_best_of_n_sample` | `pub(super)` | Dispatches one draft per model of `samples` in parallel, compiles them in one `/MP` micro-batch, evaluates |
| `crates/rebyte/src/systems/model_loop/runners/commit_area.rs` | 15 | `fn` | `commit_area_with_message` | `pub(in crate::systems::model_loop)` | Stages and commits changes strictly scoped to `area`'s existing `engine/{src,include}/<area>` |
| `crates/rebyte/src/systems/model_loop/runners/commit_area.rs` | 39 | `fn` | `commit_area` | `pub` | Records dirty units and commits the area's files when they changed; never pushes. |
| `crates/rebyte/src/systems/model_loop/runners/commit_area.rs` | 70 | `fn` | `mark_data_state` | `private` | Records the current data state (`state.mark`) and returns its id for the commit trailer. |
| `crates/rebyte/src/systems/model_loop/runners/function_parallel.rs` | 24 | `struct` | `ParallelEvaluator` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_parallel.rs` | 35 | `fn` | `unit` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_parallel.rs` | 39 | `fn` | `evaluate` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_parallel.rs` | 319 | `fn` | `work_function_parallel` | `pub(super)` | Runs the model loop and candidate-only unit check for one function against |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 21 | `struct` | `SerialEvaluator` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 34 | `fn` | `unit` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 38 | `fn` | `evaluate` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 65 | `fn` | `work_function` | `pub` | Runs the model loop on one open function and returns its outcome label. |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 83 | `struct` | `PatternStage` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 86 | `fn` | `name` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 90 | `fn` | `enabled` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 94 | `fn` | `run` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 107 | `struct` | `ModelEscalationStage` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 110 | `fn` | `name` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 114 | `fn` | `enabled` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 118 | `fn` | `run` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 178 | `struct` | `AgentEscalationStage` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 181 | `fn` | `name` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 185 | `fn` | `enabled` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 189 | `fn` | `run` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/function_serial.rs` | 207 | `fn` | `work_function_with_baseline` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/parallel_functions.rs` | 21 | `fn` | `dependency_layers` | `pub` | Partitions `takes` into callee-first dependency layers inside a unit: every |
| `crates/rebyte/src/systems/model_loop/runners/parallel_functions.rs` | 56 | `struct` | `ParallelCandidate` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/parallel_functions.rs` | 68 | `struct` | `HeaderHunk` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/parallel_functions.rs` | 74 | `fn` | `split_header_lines` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/parallel_functions.rs` | 86 | `fn` | `diff_line_hunks` | `private` | Computes minimal line-level edit hunks transforming `base` into `edited`. |
| `crates/rebyte/src/systems/model_loop/runners/parallel_functions.rs` | 158 | `fn` | `merge_headers_three_way` | `pub(in crate::systems::model_loop)` | Three-way line merge of concurrent parallel header edits (`base` -> `current` and |
| `crates/rebyte/src/systems/model_loop/runners/parallel_functions.rs` | 235 | `fn` | `commit_parallel_candidate` | `pub(super)` | Rebases a passing parallel candidate onto the unit's live in-memory header and source, |
| `crates/rebyte/src/systems/model_loop/runners/run.rs` | 28 | `fn` | `run` | `pub` | Runs the model loop over the named areas and classes, returning exit code `0`, `1`, `2`, or `3`. |
| `crates/rebyte/src/systems/model_loop/runners/run.rs` | 42 | `fn` | `run_single_pass` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/runners/staged_waves.rs` | 18 | `fn` | `describe_steps` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/staged_waves.rs` | 36 | `fn` | `partition_waves` | `pub(in crate::systems::model_loop)` | Partitions `steps` into ordered pure per-`ModelRef` waves preserving every step's exact size |
| `crates/rebyte/src/systems/model_loop/runners/staged_waves.rs` | 58 | `fn` | `run_staged_waves` | `pub(super)` | Runs decoupled effort-tiered waves when the ladder has `>= 2` distinct model/effort waves. |
| `crates/rebyte/src/systems/model_loop/runners/unit_run.rs` | 23 | `fn` | `work_unit` | `pub` | Runs the model loop over every function of one unit the job's filter takes |
| `crates/rebyte/src/systems/model_loop/runners/unit_run.rs` | 39 | `fn` | `outcome_wrote_unit_files` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/unit_run.rs` | 46 | `fn` | `still_wanted` | `private` |  |
| `crates/rebyte/src/systems/model_loop/runners/unit_run.rs` | 55 | `fn` | `work_unit_inner` | `private` |  |
| `crates/rebyte/src/systems/model_loop/stages/agent_escalation.rs` | 17 | `fn` | `maybe_escalate_to_agent` | `pub(in crate::systems::model_loop)` | Hands off a function to the ladder's agent stage when the run escalates to it |
| `crates/rebyte/src/systems/model_loop/stages/c2_hints.rs` | 18 | `fn` | `maybe_append_c2_hints` | `pub(crate)` | Appends traced compiler decisions (`rebyte c2 why`) to retry feedback when `context.c2_hints` |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 27 | `trait` | `ContextProvider` | `pub(crate)` | Trait implemented by modular prompt context providers placed below `# Task`. |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 34 | `enum` | `BuiltinProvider` | `pub(crate)` | Static descriptor for built-in context providers (used for deterministic attribution ordering). |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 51 | `fn` | `id` | `private` |  |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 69 | `fn` | `enabled` | `private` |  |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 87 | `struct` | `ProviderMetric` | `pub(crate)` | Measured contribution of one context provider recorded in `telemetry.calls.context_providers_json`. |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 96 | `struct` | `TargetContextBundle` | `pub(crate)` | Rendered target-specific context sections placed strictly below `# Task`. |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 113 | `struct` | `BaseFunctionPage` | `pub(crate)` | Rendered function prompt page together with its context attribution JSON and original Kuna C. |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 122 | `fn` | `collect_target_context` | `pub(crate)` | Evaluates all configured target-specific context providers (placed strictly below `# Task`) |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 342 | `fn` | `resolve_pseudoc` | `private` |  |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 401 | `fn` | `format_kuna_pseudoc` | `pub(crate)` | Formats Kuna typed pseudo-C (optionally paired with Ghidra pseudo-C when `include_ghidra`). |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 420 | `fn` | `maybe_append_kuna_obj_diff` | `pub(crate)` | Appends a Kuna COFF `.obj` structural C diff to retry feedback when `context.kuna_obj_diff` |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 462 | `fn` | `compute_match_pct` | `pub(crate)` | Computes `telemetry.calls.match_pct` (`0.0..=100.0`) from a [`judge::FunctionCheck`]. |
| `crates/rebyte/src/systems/model_loop/stages/context_providers.rs` | 478 | `fn` | `format_diff_summary_json` | `pub(crate)` | Serializes structured instruction-diff counts into `telemetry.calls.diff_summary_json`. |
| `crates/rebyte/src/systems/model_loop/stages/continuation_page.rs` | 23 | `fn` | `build_continuation_prompt` | `pub(in crate::systems::model_loop)` | Builds a compact delta prompt for subsequent functions inside a resumed intra-unit |
| `crates/rebyte/src/systems/model_loop/stages/continuation_page.rs` | 100 | `fn` | `build_cross_unit_continuation_prompt` | `pub(in crate::systems::model_loop)` | Builds a cross-unit warm continuation prompt that switches cleanly to a new `(area, stem)` |
| `crates/rebyte/src/systems/model_loop/stages/continuation_page.rs` | 239 | `fn` | `append_file_scope_decls` | `private` |  |
| `crates/rebyte/src/systems/model_loop/stages/continuation_page.rs` | 260 | `fn` | `append_file_scope_decls_filtered` | `private` |  |
| `crates/rebyte/src/systems/model_loop/stages/continuation_page.rs` | 283 | `fn` | `append_task_body` | `private` |  |
| `crates/rebyte/src/systems/model_loop/stages/function_check.rs` | 24 | `struct` | `CandidateCheck` | `pub(in crate::systems::model_loop)` | Result of compiling, checking, and (when accepted) committing one attempt. |
| `crates/rebyte/src/systems/model_loop/stages/function_check.rs` | 36 | `fn` | `check_serial_candidate` | `pub(in crate::systems::model_loop)` | Writes the trial files, compiles with MSVC, runs unit emulation, verifies accepted |
| `crates/rebyte/src/systems/model_loop/stages/function_page.rs` | 21 | `fn` | `task_context_notes` | `pub(super)` |  |
| `crates/rebyte/src/systems/model_loop/stages/function_page.rs` | 63 | `fn` | `prefix_sections_for_unit` | `pub(in crate::systems::model_loop)` | Computes the target-independent `(header, layout, source)` prefix sections placed above |
| `crates/rebyte/src/systems/model_loop/stages/function_page.rs` | 120 | `fn` | `build_base_function_page_with_context` | `pub(crate)` | Renders the reusable base function page of `profile` using pluggable context providers |
| `crates/rebyte/src/systems/model_loop/stages/function_page.rs` | 329 | `fn` | `with_prior_step_summary` | `pub(in crate::systems::model_loop)` | Appends a non-empty prior-step summary to a cached base function page. |
| `crates/rebyte/src/systems/model_loop/stages/function_page.rs` | 345 | `fn` | `function_listing` | `pub(crate)` | Annotated machine-code listing of the function and the data addresses it references, |
| `crates/rebyte/src/systems/model_loop/stages/function_page.rs` | 371 | `fn` | `first_try_function_page_with_context` | `pub(crate)` | Renders the page a fresh first try at the first escalation step sends for `address`, |
| `crates/rebyte/src/systems/model_loop/stages/pipeline.rs` | 15 | `enum` | `StageOutcome` | `pub(in crate::systems::model_loop)` | Outcome of executing one [`Stage`] on a target function. |
| `crates/rebyte/src/systems/model_loop/stages/pipeline.rs` | 23 | `struct` | `StageContext` | `pub(in crate::systems::model_loop)` | Mutable per-function context threaded across pipeline stages. |
| `crates/rebyte/src/systems/model_loop/stages/pipeline.rs` | 37 | `trait` | `Stage` | `pub(in crate::systems::model_loop)` | Composable reconstruction stage gated by the active [`Ladder`]. |
| `crates/rebyte/src/systems/model_loop/stages/pipeline.rs` | 45 | `struct` | `StagePipeline` | `pub(in crate::systems::model_loop)` | Ordered sequence of [`Stage`]s executed for one target function until handled. |
| `crates/rebyte/src/systems/model_loop/stages/pipeline.rs` | 51 | `fn` | `new` | `pub(in crate::systems::model_loop)` | Builds a pipeline from an ordered list of stages. |
| `crates/rebyte/src/systems/model_loop/stages/pipeline.rs` | 57 | `fn` | `execute` | `pub(in crate::systems::model_loop)` | Runs each enabled stage in order, returning the first [`StageOutcome::Handled`] label |
| `crates/rebyte/src/systems/model_loop/stages/serial_commit.rs` | 16 | `fn` | `commit_serial_accepted` | `pub(super)` | Commits an accepted serial candidate (`identical`, `equivalent`, or `not-covered`), updating |
| `crates/rebyte/src/systems/model_loop/stages/skeleton_split.rs` | 31 | `fn` | `should_use_skeleton_split` | `pub(crate)` | Returns `true` when warm-session `HOLE_0x...` skeleton-first splitting should activate. |
| `crates/rebyte/src/systems/model_loop/stages/skeleton_split.rs` | 43 | `fn` | `maybe_prepare_phase_a_prompt` | `pub(crate)` | Appends Phase A skeleton-first instructions to `base_page` when `should_use_skeleton_split` |
| `crates/rebyte/src/systems/model_loop/stages/skeleton_split.rs` | 67 | `fn` | `append_skeleton_phase_a_instructions` | `pub(crate)` | Appends the Phase A skeleton-first protocol instructions (and `# Region Decomposition Map` |
| `crates/rebyte/src/systems/model_loop/stages/skeleton_split.rs` | 100 | `fn` | `build_skeleton_phase_b_prompt` | `pub(crate)` | Builds one compact Phase B warm continuation prompt instructing the model to fill the next |
| `crates/rebyte/src/systems/model_loop/stages/skeleton_split.rs` | 136 | `struct` | `SkeletonFillResult` | `pub(crate)` | Aggregated result of running Phase B warm hole-filling turns on a Phase A skeleton draft. |
| `crates/rebyte/src/systems/model_loop/stages/skeleton_split.rs` | 147 | `fn` | `drive_warm_skeleton_fill` | `pub(crate)` | Drives Phase B warm continuation turns inside `session` whenever `initial_code` contains |
| `crates/rebyte/src/systems/model_loop/stages/timeout_retry.rs` | 18 | `struct` | `RetryGate` | `private` |  |
| `crates/rebyte/src/systems/model_loop/stages/timeout_retry.rs` | 23 | `fn` | `retry_gate` | `private` |  |
| `crates/rebyte/src/systems/model_loop/stages/timeout_retry.rs` | 31 | `struct` | `RetrySlotGuard` | `private` |  |
| `crates/rebyte/src/systems/model_loop/stages/timeout_retry.rs` | 34 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/systems/model_loop/stages/timeout_retry.rs` | 43 | `fn` | `acquire_retry_slot` | `private` |  |
| `crates/rebyte/src/systems/model_loop/stages/timeout_retry.rs` | 76 | `fn` | `maybe_retry_timed_out_candidate` | `pub(in crate::systems::model_loop)` | When a parallel run (`parallel_jobs > 1`) produces a timed-out `equivalent` or |
| `crates/rebyte/src/systems/model_loop/stages/try_report.rs` | 12 | `fn` | `record_and_report_try` | `pub(in crate::systems::model_loop)` | Logs the completed attempt to the `calls` table, emits its stdout progress line, |
| `crates/rebyte/src/systems/model_loop/stages/try_report.rs` | 68 | `fn` | `divergence_kind` | `pub(in crate::systems::model_loop)` | What the emulator found the candidate to differ on first, when its check got that far. |
| `crates/rebyte/src/systems/model_loop/stages/try_report.rs` | 80 | `fn` | `unsolved_outcome` | `pub(in crate::systems::model_loop)` | The outcome an unsolved function ends under. A `differs` names what the last try differed |
| `crates/rebyte/src/systems/model_loop/state/event_bus.rs` | 12 | `enum` | `LoopEvent` | `pub` | Typed model-loop lifecycle events published on [`EventBus`]. |
| `crates/rebyte/src/systems/model_loop/state/event_bus.rs` | 41 | `trait` | `EventSubscriber` | `pub` | Synchronous listener registered with an [`EventBus`]. |
| `crates/rebyte/src/systems/model_loop/state/event_bus.rs` | 47 | `struct` | `EventBus` | `pub` | Thread-safe synchronous pub-sub bus for model-loop lifecycle events. |
| `crates/rebyte/src/systems/model_loop/state/event_bus.rs` | 53 | `fn` | `new` | `pub` | Creates an empty isolated [`EventBus`]. |
| `crates/rebyte/src/systems/model_loop/state/event_bus.rs` | 58 | `fn` | `subscribe` | `pub` | Registers a subscriber to receive all subsequent published events in subscription order. |
| `crates/rebyte/src/systems/model_loop/state/event_bus.rs` | 67 | `fn` | `publish` | `pub` | Delivers `event` synchronously to every registered subscriber. |
| `crates/rebyte/src/systems/model_loop/state/event_bus.rs` | 79 | `fn` | `subscriber_count` | `pub` | Number of currently registered subscribers. |
| `crates/rebyte/src/systems/model_loop/state/event_bus.rs` | 90 | `fn` | `global_event_bus` | `pub` | Returns the process-wide synchronous [`EventBus`] used by model-loop runners. |
| `crates/rebyte/src/systems/model_loop/state/event_bus.rs` | 95 | `fn` | `publish_event` | `pub(in crate::systems::model_loop)` | Convenience helper publishing `event` onto [`global_event_bus`]. |
| `crates/rebyte/src/systems/model_loop/state/header_coordinator.rs` | 17 | `struct` | `HeaderCoordinator` | `pub` | Serializes concurrent header commits per `(area, stem)` across worker threads. |
| `crates/rebyte/src/systems/model_loop/state/header_coordinator.rs` | 23 | `fn` | `new` | `pub` | Creates an empty [`HeaderCoordinator`]. |
| `crates/rebyte/src/systems/model_loop/state/header_coordinator.rs` | 28 | `fn` | `mutex_for` | `pub` | Returns the per-header mutex for `(area, stem)`, creating it on first use. |
| `crates/rebyte/src/systems/model_loop/state/header_coordinator.rs` | 41 | `fn` | `global_header_coordinator` | `pub` | Returns the process-wide [`HeaderCoordinator`]. |
| `crates/rebyte/src/systems/model_loop/state/header_coordinator.rs` | 47 | `fn` | `find_header_dependents` | `pub` | Scans `engine/src/<edited_area>/*.cpp` for other units (`stem != edited_stem`) whose source |
| `crates/rebyte/src/systems/model_loop/state/header_coordinator.rs` | 92 | `fn` | `verify_header_dependents` | `pub(in crate::systems::model_loop)` | Re-compiles any external unit `.cpp` in `edited_area` that `#include`s the edited header |
| `crates/rebyte/src/systems/model_loop/state/options.rs` | 18 | `struct` | `PriorSummaries` | `pub` | Shared cross-wave handoff table storing each unsolved function's formatted prior-wave summary |
| `crates/rebyte/src/systems/model_loop/state/options.rs` | 25 | `fn` | `get` | `pub` | Returns the stored prior-wave summary for `address`, if any. |
| `crates/rebyte/src/systems/model_loop/state/options.rs` | 33 | `fn` | `insert` | `pub` | Records the formatted prior-wave summary for `address` so later waves build on it. |
| `crates/rebyte/src/systems/model_loop/state/options.rs` | 40 | `fn` | `remove` | `pub` | Removes any stored prior-wave summary once `address` has been accepted. |
| `crates/rebyte/src/systems/model_loop/state/options.rs` | 47 | `fn` | `mark_aborted` | `pub` | Marks `address` as fast-aborted so subsequent staged waves skip it at zero tokens. |
| `crates/rebyte/src/systems/model_loop/state/options.rs` | 54 | `fn` | `is_aborted` | `pub` | Returns `true` if an earlier staged wave fast-aborted `address`. |
| `crates/rebyte/src/systems/model_loop/state/options.rs` | 64 | `struct` | `RunArgs` | `pub` | Arguments of `rebyte run`, parsed by clap and carried unchanged as the job's parameters. |
| `crates/rebyte/src/systems/model_loop/state/options.rs` | 103 | `fn` | `options` | `pub` | The run these arguments describe, its ladder checked against the catalog. |
| `crates/rebyte/src/systems/model_loop/state/options.rs` | 127 | `struct` | `RunOptions` | `pub` | Options for running the model loop over one selection. |
| `crates/rebyte/src/systems/model_loop/state/options.rs` | 151 | `struct` | `JobOptions` | `pub` | Resolved per-unit worker options. |
| `crates/rebyte/src/systems/model_loop/state/options.rs` | 169 | `struct` | `Job` | `pub` | One unit's work item submitted to the worker pool. |
| `crates/rebyte/src/systems/model_loop/state/resumed_session.rs` | 12 | `struct` | `WarmSessionLimits` | `pub(in crate::systems::model_loop)` | Resolved warm-session limits from a model's [`Profile`]. |
| `crates/rebyte/src/systems/model_loop/state/resumed_session.rs` | 21 | `enum` | `WarmReuseKind` | `pub(in crate::systems::model_loop)` | How an active [`ResumedSession`] matches the next target function. |
| `crates/rebyte/src/systems/model_loop/state/resumed_session.rs` | 29 | `struct` | `ResumedSession` | `pub(in crate::systems::model_loop)` |  |
| `crates/rebyte/src/systems/model_loop/state/resumed_session.rs` | 41 | `fn` | `warm_session_limits` | `pub(in crate::systems::model_loop)` | Resolves warm-session limits from `profile.warm_session`. |
| `crates/rebyte/src/systems/model_loop/state/resumed_session.rs` | 64 | `fn` | `match_warm_session` | `pub(in crate::systems::model_loop)` | Checks whether `warm` may be reused for `(model, area, stem, raw_header)` under `limits`. |
| `crates/rebyte/src/systems/model_loop/state/resumed_session.rs` | 96 | `fn` | `next_warm_session` | `pub(in crate::systems::model_loop)` | Builds the carried [`ResumedSession`] after a completed attempt (accepted or cleanly failed |
| `crates/rebyte/src/systems/model_loop/state/resumed_session.rs` | 142 | `fn` | `bump_worker_warm_epoch` | `pub(in crate::systems::model_loop)` | Invalidates every thread-local cross-unit warm session across all worker threads |
| `crates/rebyte/src/systems/model_loop/state/resumed_session.rs` | 150 | `fn` | `take_worker_warm_session` | `pub(in crate::systems::model_loop)` | Takes any live cross-unit warm session carried on the current worker thread for the active pass. |
| `crates/rebyte/src/systems/model_loop/state/resumed_session.rs` | 160 | `fn` | `store_worker_warm_session` | `pub(in crate::systems::model_loop)` | Stores `session` on the current worker thread for cross-unit carry to the next unit, |
| `crates/rebyte/src/systems/model_loop/state/yield_queue.rs` | 20 | `struct` | `UnitYieldKey` | `pub(in crate::systems::model_loop)` | Computed priority score for one candidate unit in the global work queue. |
| `crates/rebyte/src/systems/model_loop/state/yield_queue.rs` | 30 | `fn` | `sort_units_by_yield` | `pub(in crate::systems::model_loop)` | Orders `units` in-place by expected reconstruction yield so clone-cluster representatives, |
| `crates/rebyte/src/systems/model_loop/state/yield_queue.rs` | 109 | `fn` | `unit_yield_key` | `private` |  |
| `crates/rebyte/src/systems/model_loop/state/yield_queue.rs` | 169 | `fn` | `effective_unit_jobs` | `pub(in crate::systems::model_loop)` | Computes effective intra-unit concurrency, strictly honoring explicit `--unit-jobs M`. |
