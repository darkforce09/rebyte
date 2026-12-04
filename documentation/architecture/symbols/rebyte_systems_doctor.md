# Symbols — `rebyte_systems_doctor`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/doctor/checks.rs` | 19 | `enum` | `CheckStatus` | `pub` | Outcome severity of one `rebyte doctor` probe. |
| `crates/rebyte/src/systems/doctor/checks.rs` | 27 | `struct` | `CheckResult` | `pub` | Result of one named diagnostic probe. |
| `crates/rebyte/src/systems/doctor/checks.rs` | 37 | `struct` | `DoctorReport` | `pub` | Aggregated result of `rebyte doctor`. |
| `crates/rebyte/src/systems/doctor/checks.rs` | 49 | `fn` | `run_checks` | `pub` | Runs all diagnostic checks against `root` without mutating any repository or database files. |
| `crates/rebyte/src/systems/doctor/checks.rs` | 71 | `fn` | `check_kuna` | `private` |  |
| `crates/rebyte/src/systems/doctor/checks.rs` | 95 | `fn` | `check_msvc` | `private` |  |
| `crates/rebyte/src/systems/doctor/checks.rs` | 132 | `fn` | `check_databases` | `private` |  |
| `crates/rebyte/src/systems/doctor/checks.rs` | 190 | `fn` | `check_daemon` | `private` |  |
| `crates/rebyte/src/systems/doctor/checks.rs` | 252 | `fn` | `check_workspace` | `private` |  |
| `crates/rebyte/src/systems/doctor/checks.rs` | 292 | `fn` | `check_stale_reviews` | `private` |  |
| `crates/rebyte/src/systems/doctor/checks.rs` | 385 | `fn` | `reconcile_stale_reviews` | `pub(super)` | Re-verifies units with stale `review` rows via `rebyte verify --update` (Law 2: only the |
| `crates/rebyte/src/systems/doctor/mod.rs` | 16 | `struct` | `DoctorArgs` | `pub` | Arguments for `rebyte doctor`. |
| `crates/rebyte/src/systems/doctor/mod.rs` | 27 | `fn` | `run` | `pub` | Runs all workstation health checks (and optional `--fix-stale` reconciliation), returning |
| `crates/rebyte/src/systems/doctor/mod.rs` | 51 | `fn` | `format_report_text` | `pub` | Renders a human-readable summary of a [`DoctorReport`]. |
