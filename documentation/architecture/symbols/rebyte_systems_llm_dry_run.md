# Symbols — `rebyte_systems_llm_dry_run`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/llm_dry_run/catalog_view.rs` | 11 | `fn` | `catalog_list` | `pub` | Providers, their models and efforts, and the local ladder names. |
| `crates/rebyte/src/systems/llm_dry_run/catalog_view.rs` | 49 | `fn` | `catalog_show` | `pub` | Resolved profile of `model_ref`, each field with the layer it came from. |
| `crates/rebyte/src/systems/llm_dry_run/catalog_view.rs` | 85 | `fn` | `ladder_view` | `pub` | The steps of `ladder` for a function of `size` bytes (every step when `size` is `None`), |
| `crates/rebyte/src/systems/llm_dry_run/catalog_view.rs` | 97 | `fn` | `bytes_text` | `private` |  |
| `crates/rebyte/src/systems/llm_dry_run/catalog_view.rs` | 101 | `fn` | `ladder_text` | `private` |  |
| `crates/rebyte/src/systems/llm_dry_run/catalog_view.rs` | 153 | `fn` | `model_json` | `private` |  |
| `crates/rebyte/src/systems/llm_dry_run/catalog_view.rs` | 157 | `fn` | `ladder_json` | `private` |  |
| `crates/rebyte/src/systems/llm_dry_run/catalog_view.rs` | 191 | `fn` | `set_ladders` | `pub` | Replaces this machine's `.rebyte/config/pipeline.json` from `file` and/or changes its |
| `crates/rebyte/src/systems/llm_dry_run/catalog_view.rs` | 206 | `fn` | `reset_ladders` | `pub` | Overwrites this machine's `.rebyte/config/pipeline.json` with the compiled default ladders. |
| `crates/rebyte/src/systems/llm_dry_run/catalog_view.rs` | 210 | `fn` | `read_pipeline` | `private` |  |
| `crates/rebyte/src/systems/llm_dry_run/catalog_view.rs` | 220 | `fn` | `save_checked_pipeline` | `private` |  |
| `crates/rebyte/src/systems/llm_dry_run/mod.rs` | 24 | `enum` | `DryRunStage` | `pub` | Model-calling stage whose first turn is built. |
| `crates/rebyte/src/systems/llm_dry_run/mod.rs` | 35 | `fn` | `as_str` | `pub` | CLI and file label of the stage. |
| `crates/rebyte/src/systems/llm_dry_run/mod.rs` | 46 | `struct` | `PromptDump` | `pub` | System text, first-turn user text and request JSON of one dry-run call. |
| `crates/rebyte/src/systems/llm_dry_run/mod.rs` | 54 | `enum` | `DryRunOutcome` | `pub` | Result of a dry run: the call, or why the stage does not apply to the function. |
| `crates/rebyte/src/systems/llm_dry_run/mod.rs` | 60 | `fn` | `prompt_dump` | `pub` | Builds the first-turn call `ladder` would make at `stage` for the function at `address`. |
| `crates/rebyte/src/systems/llm_dry_run/mod.rs` | 202 | `fn` | `unit_texts` | `private` | Reads the unit's header and source as a real run would see them, without creating either: |
| `crates/rebyte/src/systems/llm_dry_run/ping.rs` | 12 | `struct` | `PingReport` | `pub` | Result of one ping call. |
| `crates/rebyte/src/systems/llm_dry_run/ping.rs` | 19 | `fn` | `ping` | `pub` | Sends one tiny call to `model` (`provider/model[:effort]`) and renders the reply, token |
