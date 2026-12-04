# Symbols — `rebyte_systems_selection`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/selection/mod.rs` | 20 | `enum` | `WorkState` | `pub` | A function state a model or agent may work on. |
| `crates/rebyte/src/systems/selection/mod.rs` | 31 | `fn` | `state` | `pub` | The stored function state. |
| `crates/rebyte/src/systems/selection/mod.rs` | 40 | `fn` | `parse_address` | `private` |  |
| `crates/rebyte/src/systems/selection/mod.rs` | 47 | `struct` | `Selection` | `pub` | Which functions a command works on. |
| `crates/rebyte/src/systems/selection/mod.rs` | 89 | `struct` | `SelectionDefaults` | `pub` | What a command takes when the selection does not say. |
| `crates/rebyte/src/systems/selection/mod.rs` | 118 | `struct` | `FunctionFilter` | `pub` | The per-function test a resolved selection applies. |
| `crates/rebyte/src/systems/selection/mod.rs` | 131 | `fn` | `wants` | `pub` | Whether the function's state and address are selected (its size is checked apart). |
| `crates/rebyte/src/systems/selection/mod.rs` | 140 | `fn` | `fits` | `pub` | Whether `bytes` lies in the selected size range. |
| `crates/rebyte/src/systems/selection/mod.rs` | 145 | `fn` | `takes` | `pub` | Whether the function is selected. |
| `crates/rebyte/src/systems/selection/mod.rs` | 150 | `fn` | `size_text` | `pub` | The size range as log lines print it. |
| `crates/rebyte/src/systems/selection/mod.rs` | 162 | `struct` | `Picked` | `pub` | A selection resolved against the unit files. |
| `crates/rebyte/src/systems/selection/mod.rs` | 170 | `fn` | `function_count` | `pub` | Number of functions the filter takes across the units. |
| `crates/rebyte/src/systems/selection/mod.rs` | 181 | `fn` | `function` | `pub` | One function, every state and size. |
| `crates/rebyte/src/systems/selection/mod.rs` | 189 | `fn` | `size_range` | `private` | The size range the selection asks for, `defaults` filling what it leaves open. |
| `crates/rebyte/src/systems/selection/mod.rs` | 217 | `fn` | `states` | `private` |  |
| `crates/rebyte/src/systems/selection/mod.rs` | 228 | `fn` | `units_of_functions` | `private` |  |
| `crates/rebyte/src/systems/selection/mod.rs` | 245 | `fn` | `resolve` | `pub` | Finds the units and builds the filter; `defaults` fill the states and sizes left open. |
| `crates/rebyte/src/systems/selection/mod.rs` | 323 | `fn` | `first_functions` | `private` | The first `limit` selected functions in unit order, compiler-written ones not named by |
