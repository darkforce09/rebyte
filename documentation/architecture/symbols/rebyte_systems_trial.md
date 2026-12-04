# Symbols — `rebyte_systems_trial`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/trial/mod.rs` | 28 | `fn` | `parse_hex_va` | `private` |  |
| `crates/rebyte/src/systems/trial/mod.rs` | 37 | `fn` | `parse_positive_usize` | `private` |  |
| `crates/rebyte/src/systems/trial/mod.rs` | 49 | `struct` | `TrialArgs` | `pub` | Arguments for `rebyte trial`. |
| `crates/rebyte/src/systems/trial/mod.rs` | 83 | `fn` | `run` | `pub` | Runs the fixed-dataset A/B trial matrix and writes `<out>/report.md`. |
| `crates/rebyte/src/systems/trial/report.rs` | 9 | `struct` | `FunctionTrialResult` | `pub` | Outcome of running one target function under one variant. |
| `crates/rebyte/src/systems/trial/report.rs` | 28 | `struct` | `VariantSummary` | `pub` | Aggregated statistics for one variant across the benchmark dataset. |
| `crates/rebyte/src/systems/trial/report.rs` | 55 | `fn` | `summarize_variant` | `pub` | Computes aggregated metrics for one variant from its per-function trial results. |
| `crates/rebyte/src/systems/trial/report.rs` | 144 | `fn` | `render_markdown_report` | `pub` | Formats the full Markdown A/B comparison report (variant scoreboard + per-function matrix). |
| `crates/rebyte/src/systems/trial/report.rs` | 244 | `fn` | `pct` | `private` |  |
| `crates/rebyte/src/systems/trial/report.rs` | 252 | `fn` | `on_off` | `private` |  |
| `crates/rebyte/src/systems/trial/runner.rs` | 28 | `fn` | `run_variant` | `pub(super)` | Executes `variant` across all `snapshots` using up to `jobs` worker threads. |
| `crates/rebyte/src/systems/trial/runner.rs` | 105 | `fn` | `run_single_function` | `private` |  |
| `crates/rebyte/src/systems/trial/runner.rs` | 323 | `fn` | `evaluate_trial_attempt` | `private` |  |
| `crates/rebyte/src/systems/trial/spec.rs` | 21 | `struct` | `VariantSpec` | `pub` | One A/B benchmark configuration variant. |
| `crates/rebyte/src/systems/trial/spec.rs` | 30 | `struct` | `TrialTarget` | `pub` | One resolved benchmark function target. |
| `crates/rebyte/src/systems/trial/spec.rs` | 40 | `fn` | `parse_variant` | `pub` | Parses one `--variant` spec (`name` or `name=k:v,k:v,...`). |
| `crates/rebyte/src/systems/trial/spec.rs` | 147 | `fn` | `parse_bool_toggle` | `private` |  |
| `crates/rebyte/src/systems/trial/spec.rs` | 158 | `fn` | `parse_suite_text` | `pub` | Parses newline/comma/whitespace-delimited hex addresses from a `--suite` file (`#` comments ignored). |
| `crates/rebyte/src/systems/trial/spec.rs` | 191 | `fn` | `stratify_sample` | `pub(super)` | Deterministically selects `sample_n` targets stratified across byte-size buckets (`<64`, |
| `crates/rebyte/src/systems/trial/spec.rs` | 231 | `fn` | `resolve_targets` | `pub(super)` | Resolves target functions from explicit `--fn` addresses, `--suite` file, or stratified `--sample`. |
| `crates/rebyte/src/systems/trial/spec.rs` | 311 | `fn` | `strip_target_section` | `pub(super)` | Strips any existing `// ---- 0x<address>` section from `source` so A/B runs on `review` |
| `crates/rebyte/src/systems/trial/spec.rs` | 336 | `struct` | `TargetSnapshot` | `pub(super)` | Immutable baseline inputs captured once before running any variant so every variant sees |
| `crates/rebyte/src/systems/trial/spec.rs` | 349 | `fn` | `load_snapshots` | `pub(super)` | Captures immutable snapshots for every target, stripping any existing section for the target |
