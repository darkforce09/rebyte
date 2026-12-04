# Symbols — `rebyte_systems_workstation_setup`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/workstation_setup/kuna_setup.rs` | 27 | `fn` | `run_checked` | `private` |  |
| `crates/rebyte/src/systems/workstation_setup/kuna_setup.rs` | 56 | `fn` | `locate_or_clone_kuna_src` | `private` |  |
| `crates/rebyte/src/systems/workstation_setup/kuna_setup.rs` | 114 | `fn` | `copy_compiled_x86_specs` | `private` |  |
| `crates/rebyte/src/systems/workstation_setup/kuna_setup.rs` | 155 | `fn` | `ensure_kuna` | `pub(super)` | Ensures the mandatory pinned Kuna binary and pre-compiled x86 `.sla` specs exist under |
| `crates/rebyte/src/systems/workstation_setup/migrate.rs` | 12 | `fn` | `migrate_legacy_config_files` | `pub(super)` | Copies legacy `.workstation/rebyte/config/{pipeline.json,peer.key,peer.json}` into |
| `crates/rebyte/src/systems/workstation_setup/migrate.rs` | 48 | `fn` | `migrate_legacy_toolchains` | `pub(super)` | Moves legacy `.workstation/{msvc,msvc-wine,wineprefix}` and `.workstation/rebyte/wine-shards` |
| `crates/rebyte/src/systems/workstation_setup/mod.rs` | 40 | `struct` | `SetupOptions` | `pub` | Options for `rebyte setup`. |
| `crates/rebyte/src/systems/workstation_setup/mod.rs` | 51 | `fn` | `export_sha256` | `pub` | The SHA-256 of the export: its tables and every .c file, in sorted path order, |
| `crates/rebyte/src/systems/workstation_setup/mod.rs` | 94 | `fn` | `run_checked` | `private` |  |
| `crates/rebyte/src/systems/workstation_setup/mod.rs` | 119 | `fn` | `ensure_compiler` | `private` |  |
| `crates/rebyte/src/systems/workstation_setup/mod.rs` | 198 | `fn` | `discover_game` | `pub` | Discovers the target executable and Ghidra export folder using flag, env, saved config, or sibling checkout. |
| `crates/rebyte/src/systems/workstation_setup/mod.rs` | 222 | `fn` | `discover_game_with_env` | `pub` | Discovers the target executable and Ghidra export folder with injectable environment values. |
| `crates/rebyte/src/systems/workstation_setup/mod.rs` | 324 | `fn` | `run` | `pub` | Runs setup; returns the process exit code (0 ok, 2 pin mismatch). |
| `crates/rebyte/src/systems/workstation_setup/mod.rs` | 331 | `fn` | `ensure_rebyte_layout` | `pub(crate)` | Creates the self-contained `.rebyte/` directory tree |
| `crates/rebyte/src/systems/workstation_setup/mod.rs` | 357 | `fn` | `run_at` | `pub` | Runs workstation setup for `root`; returns exit code `0` on success or `2` on pin mismatch. |
