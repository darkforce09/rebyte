# Symbols — `rebyte_systems_call_debug`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/call_debug/inspect.rs` | 11 | `fn` | `emit_json` | `private` |  |
| `crates/rebyte/src/systems/call_debug/inspect.rs` | 16 | `fn` | `inspect_stats` | `pub` | `rebyte inspect stats`: summary counts of units, functions, calls, verdicts, and embeddings. |
| `crates/rebyte/src/systems/call_debug/inspect.rs` | 85 | `fn` | `inspect_unit` | `pub` | `rebyte inspect unit`: prints one unit or area's rows from `rebyte.db`. |
| `crates/rebyte/src/systems/call_debug/inspect.rs` | 136 | `fn` | `inspect_fn` | `pub` | `rebyte inspect fn`: inspects one function across `rebyte.db` and `ghidra.db`. |
| `crates/rebyte/src/systems/call_debug/inspect.rs` | 224 | `fn` | `inspect_verdict` | `pub` | `rebyte inspect verdict`: lists cached emulator verdicts for `address`. |
| `crates/rebyte/src/systems/call_debug/inspect.rs` | 270 | `fn` | `inspect_claims` | `pub` | `rebyte inspect claims`: lists contributor claims from `rebyte.db`. |
| `crates/rebyte/src/systems/call_debug/inspect.rs` | 293 | `fn` | `inspect_waivers` | `pub` | `rebyte inspect waivers`: lists signed waivers from `rebyte.db`. |
| `crates/rebyte/src/systems/call_debug/inspect.rs` | 334 | `fn` | `inspect_worktrees` | `pub` | `rebyte inspect worktrees`: lists registered worktrees in `rebyte.db`. |
| `crates/rebyte/src/systems/call_debug/inspect.rs` | 349 | `fn` | `inspect_similar` | `pub` | `rebyte inspect similar`: prints top similar verified functions for `address`. |
| `crates/rebyte/src/systems/call_debug/logs.rs` | 14 | `fn` | `shown` | `pub(super)` | Whether a log line is printed: `DEBUG` lines only with `debug`. |
| `crates/rebyte/src/systems/call_debug/logs.rs` | 18 | `fn` | `job_is_live` | `private` |  |
| `crates/rebyte/src/systems/call_debug/logs.rs` | 29 | `fn` | `show_job_log` | `pub` | Prints job `job_id`'s log; see the module docs. |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 26 | `enum` | `CallPart` | `pub` | The stored text `inspect call` prints instead of the summary. |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 34 | `fn` | `kind` | `private` |  |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 46 | `struct` | `TuningQuery` | `pub` | Which rows `inspect tuning` reads. |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 55 | `fn` | `open_with_trace` | `private` | Opens `rebyte.db` read-only with its `trace.db` attached when that file exists. |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 61 | `fn` | `opt` | `private` |  |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 67 | `fn` | `utc` | `private` |  |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 74 | `fn` | `call_line` | `private` | One call as a single line: id, time, job, function, stage, step, model, tokens, outcome. |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 100 | `fn` | `emit_rows` | `private` |  |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 109 | `fn` | `list_calls` | `pub` | `inspect calls`: rows matching `filter`, oldest first. |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 116 | `fn` | `history` | `pub` | `inspect history`: every call on the function at `address`, in order. |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 132 | `fn` | `show_call` | `pub` | `inspect call`: one call's row and the kinds and sizes of its stored texts, or with `part` |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 188 | `fn` | `parse_since` | `private` | Unix time of UTC midnight at the start of `date` (`YYYY-MM-DD`). |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 197 | `fn` | `tuning` | `pub` | `inspect tuning`: figures per group of `dims` over the rows `query` selects. |
| `crates/rebyte/src/systems/call_debug/mod.rs` | 250 | `fn` | `prune` | `pub` | `debug prune`: deletes the stored texts of calls older than `days` days and every text no |
| `crates/rebyte/src/systems/call_debug/tuning.rs` | 17 | `enum` | `Dim` | `pub` | A dimension rows are grouped by. |
| `crates/rebyte/src/systems/call_debug/tuning.rs` | 28 | `fn` | `as_str` | `pub` | The dimension's name in `--by`. |
| `crates/rebyte/src/systems/call_debug/tuning.rs` | 40 | `fn` | `parse_list` | `pub` | Parses a comma-separated `--by` list. |
| `crates/rebyte/src/systems/call_debug/tuning.rs` | 64 | `fn` | `value` | `private` |  |
| `crates/rebyte/src/systems/call_debug/tuning.rs` | 86 | `fn` | `band_of` | `private` | The first whole-engine band whose `[min_bytes, max_bytes)` range holds `bytes`. |
| `crates/rebyte/src/systems/call_debug/tuning.rs` | 95 | `struct` | `StepCounts` | `pub` | Calls and accepted calls of one ladder step. |
| `crates/rebyte/src/systems/call_debug/tuning.rs` | 102 | `struct` | `TuningRow` | `pub` | Figures of one group. |
| `crates/rebyte/src/systems/call_debug/tuning.rs` | 125 | `fn` | `ratio` | `private` |  |
| `crates/rebyte/src/systems/call_debug/tuning.rs` | 130 | `fn` | `aggregate` | `pub` | Groups `rows` by `dims` and computes each group's figures, groups in key order. |
