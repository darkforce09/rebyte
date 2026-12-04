# Symbols — `rebyte_systems_insights`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/insights/miner.rs` | 16 | `struct` | `PatternSpec` | `private` |  |
| `crates/rebyte/src/systems/insights/miner.rs` | 75 | `struct` | `DiffSummaryPeek` | `private` |  |
| `crates/rebyte/src/systems/insights/miner.rs` | 86 | `fn` | `spec_for` | `private` |  |
| `crates/rebyte/src/systems/insights/miner.rs` | 90 | `fn` | `is_accepted_call` | `private` |  |
| `crates/rebyte/src/systems/insights/miner.rs` | 94 | `fn` | `is_mineable_failure` | `private` |  |
| `crates/rebyte/src/systems/insights/miner.rs` | 104 | `fn` | `contains_any` | `pub(super)` |  |
| `crates/rebyte/src/systems/insights/miner.rs` | 108 | `fn` | `contains_word` | `private` |  |
| `crates/rebyte/src/systems/insights/miner.rs` | 128 | `fn` | `contains_any_word` | `private` |  |
| `crates/rebyte/src/systems/insights/miner.rs` | 132 | `fn` | `parse_diff_summary` | `private` |  |
| `crates/rebyte/src/systems/insights/miner.rs` | 139 | `fn` | `classify_failed_call` | `pub(crate)` | Classifies one failing telemetry call (with optional feedback text) into a canonical MSVC 14.43 |
| `crates/rebyte/src/systems/insights/miner.rs` | 279 | `struct` | `PatternBucket` | `private` |  |
| `crates/rebyte/src/systems/insights/miner.rs` | 291 | `fn` | `mine_from_calls` | `pub` | Mines recurring `(failed_call -> later_accepted_call)` recovery patterns on the same address |
| `crates/rebyte/src/systems/insights/miner.rs` | 388 | `fn` | `mine_from_db` | `pub` | Mines compiler insights from `telemetry.calls` (plus stored feedback traces when present) and |
| `crates/rebyte/src/systems/insights/mod.rs` | 24 | `fn` | `inspect_insights` | `pub` | `rebyte inspect insights [--mine] [--limit N] [--json]`: displays (and optionally re-mines) |
| `crates/rebyte/src/systems/insights/mod.rs` | 99 | `fn` | `load_prompt_insights` | `pub` | Loads up to `max_items` relevant cached compiler insights from `cache.compiler_insights` and |
| `crates/rebyte/src/systems/insights/prompt.rs` | 16 | `fn` | `select_relevant_insights` | `pub` | Selects up to `max_items` cached compiler insights ranked by symptom match against the target |
| `crates/rebyte/src/systems/insights/prompt.rs` | 77 | `fn` | `format_insights_for_prompt` | `pub` | Renders mined compiler insights into a concise Markdown prompt block strictly bounded to at |
| `crates/rebyte/src/systems/insights/prompt.rs` | 114 | `fn` | `truncate_utf8` | `private` |  |
