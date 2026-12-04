# Symbols — `rebyte_systems_band_sweep`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/band_sweep/mod.rs` | 30 | `struct` | `SweepArgs` | `pub` | Arguments of `rebyte sweep`, parsed by clap and carried unchanged as the job's parameters. |
| `crates/rebyte/src/systems/band_sweep/mod.rs` | 59 | `fn` | `options` | `pub` | The sweep these arguments describe, its ladder checked against the catalog. |
| `crates/rebyte/src/systems/band_sweep/mod.rs` | 74 | `fn` | `parse_sweep_phase` | `private` | Validates a phase or group name against the configured size bands. |
| `crates/rebyte/src/systems/band_sweep/mod.rs` | 90 | `struct` | `SweepOptions` | `pub` | Options for running the `sweep` command across one size band or compound band group. |
| `crates/rebyte/src/systems/band_sweep/mod.rs` | 102 | `fn` | `warm_wineserver` | `pub` | Keeps a persistent wineserver running on Linux so concurrent workers do not cold-start Wine. |
| `crates/rebyte/src/systems/band_sweep/mod.rs` | 107 | `fn` | `run` | `pub` | Runs `rebyte sweep` across the requested size band or group. |
| `crates/rebyte/src/systems/band_sweep/progress_table.rs` | 19 | `struct` | `BandStats` | `pub` | Progress counters for one function-size band. |
| `crates/rebyte/src/systems/band_sweep/progress_table.rs` | 39 | `struct` | `Snapshot` | `pub` | Sweep progress snapshot across size bands and areas for `rebyte sweep list`. |
| `crates/rebyte/src/systems/band_sweep/progress_table.rs` | 53 | `fn` | `collect_snapshot` | `pub` | Collects the snapshot `rebyte sweep list` prints. |
| `crates/rebyte/src/systems/band_sweep/progress_table.rs` | 73 | `fn` | `collect_snapshot_in` | `pub(super)` |  |
| `crates/rebyte/src/systems/band_sweep/progress_table.rs` | 196 | `fn` | `count_band_row` | `private` |  |
| `crates/rebyte/src/systems/band_sweep/progress_table.rs` | 229 | `fn` | `render_table` | `pub` | Renders the `rebyte sweep list` table. |
| `crates/rebyte/src/systems/band_sweep/progress_table.rs` | 286 | `fn` | `show_table` | `pub` | Prints the `rebyte sweep list` table. |
| `crates/rebyte/src/systems/band_sweep/skipped_functions.rs` | 14 | `fn` | `engine_areas_from_db` | `pub(super)` | Computes active engine areas from an already-open read-only `rebyte.db` connection. |
| `crates/rebyte/src/systems/band_sweep/skipped_functions.rs` | 30 | `fn` | `skipped_addresses` | `pub` | Returns compiler-generated and 6-byte import thunk addresses, cached in `rebyte.db` (`skipped_addrs`). |
| `crates/rebyte/src/systems/band_sweep/skipped_functions.rs` | 43 | `fn` | `skipped_addresses_with_db` | `pub(super)` | Returns cached skipped addresses using an already-open read-only DB (and optional preloaded docs), |
