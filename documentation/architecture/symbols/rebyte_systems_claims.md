# Symbols — `rebyte_systems_claims`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/claims/command.rs` | 14 | `fn` | `run` | `pub` | Runs `rebyte claim`. Returns the process exit code, matching Python's `main`. |
| `crates/rebyte/src/systems/claims/inventory.rs` | 13 | `struct` | `AreaEntry` | `pub` | Computes the full claimed + unclaimed breakdown across all areas in `[lo, hi)`. |
| `crates/rebyte/src/systems/claims/inventory.rs` | 26 | `struct` | `Inventory` | `pub` | The full `claim list` / `claim free` inventory. Field order matches Python. |
| `crates/rebyte/src/systems/claims/inventory.rs` | 37 | `struct` | `ClaimOptions` | `pub` | Options for `rebyte claim`, mirroring the Python flags name-for-name. |
| `crates/rebyte/src/systems/claims/inventory.rs` | 51 | `fn` | `inventory` | `pub` | Computes the claim inventory across all areas for `[lo, hi)`. |
| `crates/rebyte/src/systems/claims/inventory.rs` | 57 | `fn` | `inventory_with` | `pub` | Live `inventory` with injectable rows (reads units, areas, and claims |
| `crates/rebyte/src/systems/claims/inventory.rs` | 92 | `struct` | `InventoryInputs` | `pub` | Inputs for a hermetic inventory over explicit units. |
| `crates/rebyte/src/systems/claims/inventory.rs` | 105 | `fn` | `inventory_at` | `pub` | Hermetic inventory over explicit units (test seam). |
| `crates/rebyte/src/systems/claims/inventory.rs` | 120 | `fn` | `inventory_from_units` | `private` |  |
| `crates/rebyte/src/systems/claims/inventory_text.rs` | 8 | `fn` | `render_inventory` | `pub` | Renders the `claim list` / `claim free` table exactly like Python's `_print_inventory`. |
| `crates/rebyte/src/systems/claims/inventory_text.rs` | 125 | `fn` | `inventory_json` | `pub` | Serializes the inventory exactly like Python's `json.dumps(inv, indent=2)`. |
| `crates/rebyte/src/systems/claims/rules.rs` | 10 | `fn` | `overlaps` | `pub(super)` |  |
| `crates/rebyte/src/systems/claims/rules.rs` | 14 | `fn` | `is_wildcard` | `pub(super)` |  |
| `crates/rebyte/src/systems/claims/rules.rs` | 19 | `fn` | `engine_set` | `pub` | Engine areas: all areas minus the skipped library/deferred sweep areas. |
| `crates/rebyte/src/systems/claims/rules.rs` | 29 | `fn` | `claim_owner_of_rows` | `pub` | Returns the owner name covering `(area, size)`, or `""` when unclaimed. |
| `crates/rebyte/src/systems/claims/rules.rs` | 57 | `fn` | `claim_owner_of` | `pub` | Live `claim_owner_of`: queries freshness-checked `rebyte.db`. |
| `crates/rebyte/src/systems/claims/rules.rs` | 76 | `fn` | `blocker_for_rows` | `pub` | Why `(area, size)` is off-limits to `owner`, or empty when workable. |
| `crates/rebyte/src/systems/claims/rules.rs` | 98 | `fn` | `blocker_for` | `pub` | Why `(area, size)` is off-limits to `owner`, or empty when workable. |
| `crates/rebyte/src/systems/claims/rules.rs` | 103 | `fn` | `blocker_for_with` | `pub` | Live `blocker_for` with injectable rows (test seam). |
| `crates/rebyte/src/systems/claims/rules.rs` | 122 | `fn` | `areas_overlap` | `pub(super)` |  |
| `crates/rebyte/src/systems/claims/rules.rs` | 129 | `fn` | `conflicts_for_rows` | `pub` | Existing claims by OTHER owners (or deferred) whose area and `[lo, hi)` band overlap. |
| `crates/rebyte/src/systems/claims/rules.rs` | 150 | `fn` | `conflicts_for` | `pub` | Live `conflicts_for`: reads from `rebyte.db`. |
| `crates/rebyte/src/systems/claims/rules.rs` | 177 | `fn` | `same_area_other_bands_rows` | `pub` | Active claims by another owner on the SAME area in a non-overlapping band. |
| `crates/rebyte/src/systems/claims/saved_claims.rs` | 7 | `fn` | `load` | `pub` | Reads all claim rows from freshness-checked `rebyte.db`. |
| `crates/rebyte/src/systems/claims/saved_claims.rs` | 15 | `fn` | `save` | `pub` | Makes `rows` the project's claims: every difference to the log becomes a `claim.add` or |
