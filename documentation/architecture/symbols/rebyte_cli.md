# Symbols — `rebyte_cli`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/cli/agent.rs` | 9 | `fn` | `run` | `pub(super)` | Dispatches agent-session runs either to the daemon or in-process in standalone mode. |
| `crates/rebyte/src/cli/arguments.rs` | 23 | `struct` | `Cli` | `pub(crate)` | Reconstruct the engine's C++ and check every function against the game. |
| `crates/rebyte/src/cli/arguments.rs` | 44 | `enum` | `Command` | `pub(crate)` |  |
| `crates/rebyte/src/cli/c2.rs` | 21 | `struct` | `TargetCli` | `pub(crate)` | What to trace and how. |
| `crates/rebyte/src/cli/c2.rs` | 41 | `fn` | `args` | `private` |  |
| `crates/rebyte/src/cli/c2.rs` | 51 | `fn` | `options` | `private` |  |
| `crates/rebyte/src/cli/c2.rs` | 61 | `struct` | `SelfTestCli` | `pub(crate)` | Self-test target for setup and doctor. |
| `crates/rebyte/src/cli/c2.rs` | 69 | `enum` | `C2Action` | `pub(crate)` | `rebyte c2` subcommands. |
| `crates/rebyte/src/cli/c2.rs` | 197 | `fn` | `parse_hex_u32` | `private` |  |
| `crates/rebyte/src/cli/c2.rs` | 202 | `fn` | `self_test_args` | `private` |  |
| `crates/rebyte/src/cli/c2.rs` | 210 | `fn` | `traced` | `private` |  |
| `crates/rebyte/src/cli/c2.rs` | 234 | `fn` | `emit_report` | `private` |  |
| `crates/rebyte/src/cli/c2.rs` | 251 | `fn` | `print_checks` | `private` |  |
| `crates/rebyte/src/cli/c2.rs` | 258 | `fn` | `run` | `pub(super)` |  |
| `crates/rebyte/src/cli/claim.rs` | 12 | `struct` | `ClaimArgs` | `pub(crate)` | Parsed CLI options for the `claim` command. |
| `crates/rebyte/src/cli/claim.rs` | 41 | `fn` | `run` | `pub(super)` | Dispatches `claim` mutations to the daemon or runs read-only/standalone queries locally. |
| `crates/rebyte/src/cli/config.rs` | 12 | `fn` | `run` | `pub(super)` |  |
| `crates/rebyte/src/cli/config.rs` | 49 | `fn` | `parse_key` | `private` |  |
| `crates/rebyte/src/cli/daemon.rs` | 18 | `fn` | `run_daemon_cmd` | `pub(super)` | Dispatches `rebyte daemon`, `rebyte daemon status`, `rebyte daemon stop [--now]`, and `rebyte daemon config`. |
| `crates/rebyte/src/cli/daemon.rs` | 36 | `fn` | `status_cmd` | `private` |  |
| `crates/rebyte/src/cli/daemon.rs` | 108 | `fn` | `stop_cmd` | `private` |  |
| `crates/rebyte/src/cli/daemon.rs` | 144 | `fn` | `config_cmd` | `private` |  |
| `crates/rebyte/src/cli/data.rs` | 12 | `enum` | `DataAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/data.rs` | 47 | `fn` | `run` | `pub(super)` |  |
| `crates/rebyte/src/cli/diff.rs` | 16 | `struct` | `DiffTargetArgs` | `pub(crate)` | Which function, which compiled side, and how to split it into regions. |
| `crates/rebyte/src/cli/diff.rs` | 38 | `enum` | `DiffAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/diff.rs` | 68 | `fn` | `emit` | `private` |  |
| `crates/rebyte/src/cli/diff.rs` | 83 | `fn` | `load` | `private` |  |
| `crates/rebyte/src/cli/diff.rs` | 102 | `fn` | `run` | `pub(super)` |  |
| `crates/rebyte/src/cli/doctor.rs` | 5 | `fn` | `run` | `pub(super)` |  |
| `crates/rebyte/src/cli/embed.rs` | 9 | `fn` | `run` | `pub(super)` |  |
| `crates/rebyte/src/cli/generate.rs` | 13 | `struct` | `GenerateArgs` | `pub(crate)` | Parsed CLI options for the pattern-generator command. |
| `crates/rebyte/src/cli/generate.rs` | 32 | `fn` | `run` | `pub(super)` | Dispatches pattern generation either to the daemon or in-process in standalone mode. |
| `crates/rebyte/src/cli/graph.rs` | 11 | `enum` | `GraphAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/graph.rs` | 54 | `struct` | `RequeueJson` | `private` |  |
| `crates/rebyte/src/cli/graph.rs` | 65 | `struct` | `ReadyJson` | `private` |  |
| `crates/rebyte/src/cli/graph.rs` | 81 | `struct` | `LevelJson` | `private` |  |
| `crates/rebyte/src/cli/graph.rs` | 90 | `fn` | `run` | `pub(super)` |  |
| `crates/rebyte/src/cli/graph.rs` | 237 | `fn` | `truncate` | `private` |  |
| `crates/rebyte/src/cli/inspect.rs` | 7 | `fn` | `run` | `pub(super)` |  |
| `crates/rebyte/src/cli/job_show.rs` | 16 | `struct` | `Progress` | `private` | Calls a job made, summed. |
| `crates/rebyte/src/cli/job_show.rs` | 24 | `fn` | `progress` | `private` |  |
| `crates/rebyte/src/cli/job_show.rs` | 45 | `fn` | `live_workers` | `private` | Live workers of job `id` from one status event of a running daemon (`None`: no daemon). |
| `crates/rebyte/src/cli/job_show.rs` | 72 | `fn` | `run` | `pub(super)` | Prints job `id`. |
| `crates/rebyte/src/cli/jobs.rs` | 14 | `fn` | `run_jobs` | `pub(super)` | Lists persistent jobs from `rebyte.db` read-only (never auto-starts `rebyte daemon`). |
| `crates/rebyte/src/cli/jobs.rs` | 77 | `fn` | `run_control` | `pub(super)` | Sends a 3-scope (`--job`, `--worktree`, `--all`) x 2-speed (default graceful, or `--now`) control. |
| `crates/rebyte/src/cli/jobs.rs` | 133 | `fn` | `run_resume_job` | `pub(super)` | Resumes paused job `id` with a new worker count and/or ladder. |
| `crates/rebyte/src/cli/jobs.rs` | 159 | `fn` | `run_pools` | `pub(super)` | Implements `rebyte pools [list \| clear <group>]` against the running daemon. |
| `crates/rebyte/src/cli/jobs.rs` | 190 | `fn` | `run_worktree` | `pub(super)` | Implements `rebyte worktree list [--json]` and `rebyte worktree remove <NAME>`. |
| `crates/rebyte/src/cli/library.rs` | 15 | `struct` | `LibraryArgs` | `pub(crate)` | Parsed CLI options for the `library` command. |
| `crates/rebyte/src/cli/library.rs` | 55 | `fn` | `run` | `pub(super)` | Dispatches `library` either to the daemon or in-process in standalone mode. |
| `crates/rebyte/src/cli/llm.rs` | 17 | `enum` | `StageArg` | `pub(crate)` | Stage whose first model turn `llm prompt` builds. |
| `crates/rebyte/src/cli/llm.rs` | 24 | `enum` | `LlmAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/llm.rs` | 67 | `struct` | `LadderShow` | `pub(crate)` | What `llm ladder show` prints. |
| `crates/rebyte/src/cli/llm.rs` | 79 | `enum` | `LadderAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/llm.rs` | 97 | `fn` | `run` | `pub(super)` |  |
| `crates/rebyte/src/cli/llm.rs` | 147 | `fn` | `run_prompt` | `private` |  |
| `crates/rebyte/src/cli/llm.rs` | 194 | `fn` | `request_text` | `private` |  |
| `crates/rebyte/src/cli/llm.rs` | 198 | `fn` | `render_dump` | `private` |  |
| `crates/rebyte/src/cli/llm.rs` | 207 | `fn` | `write_dump` | `private` |  |
| `crates/rebyte/src/cli/mod.rs` | 55 | `struct` | `RunContext` | `pub(super)` | Shared global CLI flags passed to individual command dispatchers. |
| `crates/rebyte/src/cli/mod.rs` | 62 | `fn` | `finish_code` | `private` |  |
| `crates/rebyte/src/cli/mod.rs` | 71 | `fn` | `run` | `pub` | Parses the command line and executes the selected subcommand. |
| `crates/rebyte/src/cli/objdiff.rs` | 13 | `struct` | `ObjdiffArgs` | `pub(crate)` | Arguments for `rebyte objdiff`. |
| `crates/rebyte/src/cli/objdiff.rs` | 26 | `fn` | `run` | `pub(super)` |  |
| `crates/rebyte/src/cli/peer.rs` | 11 | `enum` | `PeerAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/peer.rs` | 59 | `enum` | `PeerCacheAction` | `pub(crate)` | Subcommands of `rebyte peer cache`. |
| `crates/rebyte/src/cli/peer.rs` | 76 | `fn` | `run` | `pub(super)` |  |
| `crates/rebyte/src/cli/peer.rs` | 103 | `fn` | `run_relay` | `pub(super)` | `rebyte relay`: runs the relay server in the foreground. |
| `crates/rebyte/src/cli/run.rs` | 9 | `fn` | `run` | `pub(super)` | Dispatches `run` either to the daemon or in-process in standalone mode. |
| `crates/rebyte/src/cli/setup.rs` | 11 | `struct` | `SetupArgs` | `pub(crate)` | Parsed CLI options for the `setup` command. |
| `crates/rebyte/src/cli/setup.rs` | 33 | `fn` | `run` | `pub(super)` | Runs workstation setup with the parsed CLI flags. |
| `crates/rebyte/src/cli/split.rs` | 10 | `fn` | `run` | `pub(super)` | Dispatches `split` either to the daemon or in-process in standalone mode. |
| `crates/rebyte/src/cli/status.rs` | 6 | `fn` | `run` | `pub(super)` | Runs `rebyte status [name]`. |
| `crates/rebyte/src/cli/subcommand_arguments.rs` | 9 | `enum` | `DaemonAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/subcommand_arguments.rs` | 34 | `enum` | `WorktreeAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/subcommand_arguments.rs` | 49 | `enum` | `WaiveAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/subcommand_arguments.rs` | 95 | `enum` | `ConfigAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/subcommand_arguments.rs` | 106 | `enum` | `InspectAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/subcommand_arguments.rs` | 237 | `enum` | `EmbedAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/subcommand_arguments.rs` | 256 | `enum` | `DebugAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/subcommand_arguments.rs` | 265 | `enum` | `JobsAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/subcommand_arguments.rs` | 277 | `enum` | `PoolsAction` | `pub(crate)` |  |
| `crates/rebyte/src/cli/submit_job.rs` | 10 | `fn` | `submit_client_job` | `pub(super)` | Submits one mutating/heavy job over IPC to headless `rebyte daemon` (auto-starting it if absent). |
| `crates/rebyte/src/cli/sweep.rs` | 9 | `fn` | `run` | `pub(super)` | Dispatches `sweep` sub-actions (`list` or a size-band sweep). |
| `crates/rebyte/src/cli/trial.rs` | 5 | `fn` | `run` | `pub(super)` |  |
| `crates/rebyte/src/cli/ui.rs` | 9 | `fn` | `launch_ui` | `pub` | Launches the native Iced UI window connected via `subscribe` to headless `rebyte daemon` |
| `crates/rebyte/src/cli/value_parsers.rs` | 4 | `fn` | `parse_address` | `pub(super)` | Parses a hexadecimal orig address as written in unit files, with or without `0x`. |
| `crates/rebyte/src/cli/value_parsers.rs` | 10 | `fn` | `parse_positive_usize` | `pub(super)` | Parses a strictly positive (`>= 1`) `usize` CLI argument. |
| `crates/rebyte/src/cli/verify.rs` | 13 | `struct` | `VerifyArgs` | `pub(crate)` | Parsed CLI options for the `verify` command. |
| `crates/rebyte/src/cli/verify.rs` | 59 | `fn` | `run` | `pub(super)` | Dispatches `verify` either to the daemon or in-process in standalone mode. |
| `crates/rebyte/src/cli/waive.rs` | 11 | `fn` | `run` | `pub(super)` | Dispatches `waive <list\|inspect\|sign\|revoke>` subcommands. |
| `crates/rebyte/src/cli/watch.rs` | 16 | `fn` | `run` | `pub(super)` | Resolves the repository root (or uses `repo`) and runs `rebyte watch`. |
| `crates/rebyte/src/cli/watch.rs` | 28 | `fn` | `run_watch_blocking` | `pub(super)` |  |
| `crates/rebyte/src/cli/watch.rs` | 43 | `fn` | `run_watch_once` | `private` |  |
| `crates/rebyte/src/cli/watch.rs` | 61 | `fn` | `run_watch_stream` | `private` | Streams JSON progress snapshots from `rebyte daemon` `subscribe`. |
