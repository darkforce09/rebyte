# session

Unified LLM turn driver, seamless same-model `WarmCarry` escalation state, and shared pre-compile / read-only loop guards used by both `systems/model_loop/` (`OneShot`) and `systems/agent_session/` (`ToolAgent`).

## Architecture & DAG Placement

`systems/session/` sits strictly **below** `systems/model_loop/` and `systems/agent_session/` in the downward `systems/` DAG. It imports only `engines/`, `runtime/`, `rebyte_core`, and `rebyte_storage` — never `model_loop`, `agent_session`, `daemon`, or `cli`.

## Modules

- **warm_carry.rs**: `SessionMode` (`OneShot`, `ToolAgent { max_turns, check_budget }`), `WarmCarry` handoff snapshot (`model`, `provider_session_id`, `prior_feedback`, `best_code`, `best_header`, `last_turn_context_tokens`, `last_outcome`), eligibility checks (`can_continue`), and compact tool-unlock continuation prompt builder.
- **driver.rs**: Shared single-turn invocation (`TurnRequest`, `invoke_turn`, `invoke_turn_with_warm_fallback`), activity tracking, reply classification (`MaxOutputTokens` vs recoverable warm-resume failure vs call error), and context-token accounting.
- **guards.rs**: Deduplicated `InspectLoopGuard` / `ReadOnlyKey` / `InspectLoopVerdict`, shared pre-compile code/header guard (`check_candidate_guards`), and unified stop-rule budget checks (`StopBudget`, `check_stopped`).
- **tests.rs**: Unit tests for same-model `WarmCarry` continuation, model-mismatch and context-cap fallback, warm-to-cold fallback driver behavior, loop guard caps, and pre-compile candidate guards.
