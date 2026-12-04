# Symbols — `rebyte_systems_agent_session`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/agent_session/mod.rs` | 19 | `struct` | `AgentOptions` | `pub` | Configuration for running an interactive agent session on a single function. |
| `crates/rebyte/src/systems/agent_session/mod.rs` | 30 | `struct` | `AgentArgs` | `pub` | Arguments of `rebyte agent`, parsed by clap and carried unchanged as the job's parameters. |
| `crates/rebyte/src/systems/agent_session/mod.rs` | 57 | `fn` | `options` | `pub` | The batch these arguments describe, its ladder checked against the catalog. |
| `crates/rebyte/src/systems/agent_session/mod.rs` | 75 | `struct` | `AgentBatchOptions` | `pub` | Configuration for running a standalone batch of agent sessions across units. |
| `crates/rebyte/src/systems/agent_session/session/batch_run.rs` | 25 | `fn` | `run_agent_batch` | `pub` | Runs interactive agent sessions across matching units and functions, returning exit code `0`, `1`, `2`, or `3`. |
| `crates/rebyte/src/systems/agent_session/session/batch_run.rs` | 33 | `fn` | `run_batch` | `private` |  |
| `crates/rebyte/src/systems/agent_session/session/mod.rs` | 37 | `fn` | `run_agent_session` | `pub` | Runs the interactive tool-using agent session on one function (`address`, `size` B). |
| `crates/rebyte/src/systems/agent_session/session/mod.rs` | 62 | `fn` | `run_agent_session_with_warm` | `pub` | Runs the interactive tool-using agent session on one function, optionally continuing a warm |
| `crates/rebyte/src/systems/agent_session/session/outcome.rs` | 12 | `enum` | `TurnFinish` | `pub(super)` | Control outcome after recording and reporting a tool-executing turn. |
| `crates/rebyte/src/systems/agent_session/session/outcome.rs` | 24 | `fn` | `record_and_report_turn` | `pub(super)` | Records the turn's `CallRecord`, prints its progress summary, checks acceptance or early exit, |
| `crates/rebyte/src/systems/agent_session/session/outcome.rs` | 97 | `fn` | `finalize_session` | `pub(super)` | Finalizes an unaccepted session after budget exhaustion, `give_up`, or `loop-stopped`: |
| `crates/rebyte/src/systems/agent_session/session/page.rs` | 22 | `struct` | `SessionContext` | `pub(super)` | Immutable per-function context prepared once before the multi-turn agent loop starts. |
| `crates/rebyte/src/systems/agent_session/session/page.rs` | 36 | `fn` | `prepare_session_context` | `pub(super)` | Prepares the agent work folder, ensures the unit `.cpp` exists, renders and writes |
| `crates/rebyte/src/systems/agent_session/session/page.rs` | 117 | `struct` | `AgentPageInputs` | `pub(crate)` | Function, unit and checkout inputs of the initial agent page. |
| `crates/rebyte/src/systems/agent_session/session/page.rs` | 131 | `fn` | `render_agent_page` | `pub(crate)` | Renders the initial `AGENT_PAGE` for one function, appending a prior `stuck_note` when present. |
| `crates/rebyte/src/systems/agent_session/session/session_state.rs` | 18 | `struct` | `BestAttempt` | `pub` | Best candidate observed across all `check` calls in one agent session. |
| `crates/rebyte/src/systems/agent_session/session/session_state.rs` | 32 | `fn` | `rank_of` | `pub` | Computes the comparison rank `(tier, agreeing_runs, identical_bytes)` so |
| `crates/rebyte/src/systems/agent_session/session/session_state.rs` | 49 | `struct` | `ReviewCandidate` | `pub(in crate::systems::agent_session)` | A full-5,000-run `not-covered` candidate verified with 0 broken siblings, |
| `crates/rebyte/src/systems/agent_session/session/session_state.rs` | 58 | `struct` | `SessionState` | `pub(in crate::systems::agent_session)` | Mutable state carried across turns of a single function agent session. |
| `crates/rebyte/src/systems/agent_session/session/session_state.rs` | 80 | `fn` | `truncate_listing` | `pub(super)` | Truncates a large disassembly listing to `max_lines` so the initial agent prompt |
| `crates/rebyte/src/systems/agent_session/session/session_state.rs` | 97 | `fn` | `persist_best` | `pub(in crate::systems::agent_session)` | Persists the current best attempt under `<folder>/l3/best.{cpp,h,json}`. |
| `crates/rebyte/src/systems/agent_session/session/session_state.rs` | 124 | `fn` | `format_not_covered_feedback` | `pub(in crate::systems::agent_session)` | Formats feedback for a `not-covered` candidate inside an agent session so the model |
| `crates/rebyte/src/systems/agent_session/session/session_state.rs` | 159 | `fn` | `build_stateless_agent_prompt` | `pub(in crate::systems::agent_session)` | Builds a compact stateless prompt for a turn with no session to continue, preserving the static `base_page` prefix plus the |
| `crates/rebyte/src/systems/agent_session/session/tool_turn.rs` | 17 | `struct` | `ToolTurnResult` | `pub(super)` | Aggregated tool outputs, summary labels, and verdict from executing one turn's tool calls. |
| `crates/rebyte/src/systems/agent_session/session/tool_turn.rs` | 25 | `fn` | `is_readonly_inspect` | `private` |  |
| `crates/rebyte/src/systems/agent_session/session/tool_turn.rs` | 35 | `fn` | `run_readonly_inspect` | `private` |  |
| `crates/rebyte/src/systems/agent_session/session/tool_turn.rs` | 67 | `fn` | `execute_tool_calls` | `pub(super)` | Runs each tool call in `calls` against the image, Ghidra data, workspace files, or checker. |
| `crates/rebyte/src/systems/agent_session/session/turn_loop.rs` | 20 | `enum` | `TurnStep` | `pub(super)` | Next control action produced after calling the model and validating its reply. |
| `crates/rebyte/src/systems/agent_session/session/turn_loop.rs` | 39 | `fn` | `run_model_turn` | `pub(super)` | Runs stop checks, invokes the model caller in `AgentToolLoop` mode, handles truncation, |
| `crates/rebyte/src/systems/agent_session/tools/audit_tool.rs` | 18 | `fn` | `audit_parts` | `pub(in crate::systems::agent_session)` | Every part name the tool accepts (the audit's parts plus `kuna`). |
| `crates/rebyte/src/systems/agent_session/tools/audit_tool.rs` | 24 | `fn` | `capped` | `private` |  |
| `crates/rebyte/src/systems/agent_session/tools/audit_tool.rs` | 36 | `fn` | `tool_audit` | `pub(in crate::systems::agent_session)` | Runs `audit` on the last compiled candidate (`coff`, its object bytes `obj`). |
| `crates/rebyte/src/systems/agent_session/tools/check_tool.rs` | 25 | `fn` | `execute_check` | `pub(in crate::systems::agent_session)` | Evaluates one `check` tool call against MSVC and the emulator. |
| `crates/rebyte/src/systems/agent_session/tools/check_tool.rs` | 352 | `fn` | `execute_finish_review` | `pub(in crate::systems::agent_session)` | Commits the held verified `not-covered` candidate as `review`. |
| `crates/rebyte/src/systems/agent_session/tools/inspect_tools.rs` | 12 | `fn` | `disasm_target_address` | `pub(super)` | Resolves the target virtual address for a `disasm` call. |
| `crates/rebyte/src/systems/agent_session/tools/inspect_tools.rs` | 31 | `fn` | `tool_disasm` | `pub` | Disassembles a window of the orig executable plus referenced data descriptions. |
| `crates/rebyte/src/systems/agent_session/tools/inspect_tools.rs` | 59 | `fn` | `tool_data` | `pub` | Inspects raw bytes, typed scalar interpretations, and ASCII preview at `address`. |
| `crates/rebyte/src/systems/agent_session/tools/inspect_tools.rs` | 124 | `fn` | `tool_pseudo` | `pub(in crate::systems::agent_session)` | Fetches Ghidra pseudo-C for `address` (clamped for prompt safety). |
| `crates/rebyte/src/systems/agent_session/tools/inspect_tools.rs` | 145 | `fn` | `tool_read_file` | `pub` | Sandboxed reader restricted strictly to files under `<root>/include/` and `<root>/src/`. |
| `crates/rebyte/src/systems/agent_session/tools/loop_guard.rs` | 14 | `fn` | `read_only_key_from_call` | `pub(in crate::systems::agent_session)` | Maps a parsed agent [`ToolCall`] to its canonical [`ReadOnlyKey`], or `None` for action tools. |
| `crates/rebyte/src/systems/agent_session/tools/loop_guard.rs` | 56 | `fn` | `tool_call_label` | `pub(in crate::systems::agent_session)` |  |
| `crates/rebyte/src/systems/agent_session/tools/tool_call.rs` | 22 | `enum` | `ToolCall` | `pub` | One parsed tool invocation from an agent model reply. |
| `crates/rebyte/src/systems/agent_session/tools/tool_call.rs` | 64 | `fn` | `parse_json_address` | `private` | Parses a hex or decimal address from a JSON value (`"0x14..."`, `"14..."`, or integer). |
| `crates/rebyte/src/systems/agent_session/tools/tool_call.rs` | 83 | `fn` | `extract_tool_blocks` | `private` | Extracts all fenced ```` ```tool ```` blocks from `reply`. |
| `crates/rebyte/src/systems/agent_session/tools/tool_call.rs` | 127 | `fn` | `parse_tool_calls` | `pub` | Parses every tool call in `reply`. |
