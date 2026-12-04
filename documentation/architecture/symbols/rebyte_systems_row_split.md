# Symbols — `rebyte_systems_row_split`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/row_split/mod.rs` | 19 | `struct` | `BlockSplit` | `pub` | Division of a row's byte range into its own contiguous run and a separate jumped-to block. |
| `crates/rebyte/src/systems/row_split/mod.rs` | 30 | `enum` | `Outcome` | `pub` | What [`plan`] finds for one row. |
| `crates/rebyte/src/systems/row_split/mod.rs` | 41 | `struct` | `RowExtents` | `pub` | Every function row across all units indexed by address with its recorded byte count. |
| `crates/rebyte/src/systems/row_split/mod.rs` | 45 | `fn` | `of` | `pub` | Builds a row-extent map covering every function in `units`. |
| `crates/rebyte/src/systems/row_split/mod.rs` | 55 | `fn` | `next` | `private` | Where the next row after an address starts. |
| `crates/rebyte/src/systems/row_split/mod.rs` | 64 | `fn` | `holds` | `private` | Whether an address lies in the run of a row: from the row's address to the end of its |
| `crates/rebyte/src/systems/row_split/mod.rs` | 81 | `fn` | `plan` | `pub` | Divides the bytes of a row that runs into the next row. |
| `crates/rebyte/src/systems/row_split/mod.rs` | 180 | `fn` | `apply` | `pub` | Writes a block split into `unit`: the original row keeps its own run and state, and the |
| `crates/rebyte/src/systems/row_split/mod.rs` | 195 | `fn` | `split_cmd` | `pub` | Splits every row of the named areas or classes whose byte range runs into the next row. |
