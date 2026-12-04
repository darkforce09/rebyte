# Symbols — `rebyte_systems_status`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/status/table.rs` | 11 | `struct` | `StateTotals` | `private` |  |
| `crates/rebyte/src/systems/status/table.rs` | 17 | `fn` | `index` | `private` |  |
| `crates/rebyte/src/systems/status/table.rs` | 29 | `fn` | `add_row` | `private` |  |
| `crates/rebyte/src/systems/status/table.rs` | 35 | `fn` | `merge` | `private` |  |
| `crates/rebyte/src/systems/status/table.rs` | 42 | `fn` | `count` | `private` |  |
| `crates/rebyte/src/systems/status/table.rs` | 46 | `fn` | `byte_total` | `private` |  |
| `crates/rebyte/src/systems/status/table.rs` | 50 | `fn` | `all_bytes` | `private` |  |
| `crates/rebyte/src/systems/status/table.rs` | 54 | `fn` | `done_bytes` | `private` |  |
| `crates/rebyte/src/systems/status/table.rs` | 65 | `fn` | `status_main` | `pub` | `rebyte status [name]`: functions and bytes per state. Returns the process exit code. |
| `crates/rebyte/src/systems/status/table.rs` | 93 | `fn` | `status_render` | `pub` | Formats the per-area/class function and byte status table into `out`. |
| `crates/rebyte/src/systems/status/table.rs` | 135 | `fn` | `write_status_line` | `private` |  |
| `crates/rebyte/src/systems/status/table.rs` | 149 | `fn` | `stale_render` | `private` | Appends the stale functions when there are any. |
