# agent_session

Multi-turn tool-using agent session (`rebyte agent` and ladder escalation target) for difficult functions that benefit from iterative disassembly, memory inspection, seed diagnosis, and targeted emulator probes.

## Structure

- **tools/**: Tool-call JSON parser (`tool_call.rs`), read-only inspection tools (`inspect_tools.rs`), `check`/`finish_review` verifier bridge (`check_tool.rs`), and read-only loop guard (`loop_guard.rs`).
- **session/**: Single-function turn loop (`turn_loop.rs`, `tool_turn.rs`), initial prompt page assembly (`page.rs`), outcome settlement (`outcome.rs`), mutable session/best-attempt state (`session_state.rs`), and standalone batch runner (`batch_run.rs`).
- **tests/**: Unit tests for tool parsing, loop guards, best-attempt tracking, and fake-caller agent sessions.
