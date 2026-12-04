# Symbols — `rebyte_systems_session`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/session/driver.rs` | 15 | `struct` | `TurnRequest` | `pub` | Parameters for invoking one LLM turn through the unified session driver. |
| `crates/rebyte/src/systems/session/driver.rs` | 40 | `enum` | `TurnReplyClass` | `pub` | Classification of a raw [`ModelReply`] returned by a provider. |
| `crates/rebyte/src/systems/session/driver.rs` | 50 | `fn` | `classify_reply` | `pub` | Classifies `reply` into [`TurnReplyClass`]. |
| `crates/rebyte/src/systems/session/driver.rs` | 62 | `fn` | `is_warm_resume_recoverable_error` | `pub` | Returns `true` when a failed warm-session resume reply should transparently fall back to a |
| `crates/rebyte/src/systems/session/driver.rs` | 71 | `fn` | `context_tokens_of` | `pub` | Returns the observed context window occupancy (`input + cache_read`) of `reply`. |
| `crates/rebyte/src/systems/session/driver.rs` | 76 | `fn` | `invoke_turn` | `pub` | Invokes a single model turn with live [`slot_scheduler::record_agent_activity`] tracking. |
| `crates/rebyte/src/systems/session/driver.rs` | 102 | `fn` | `invoke_turn_with_warm_fallback` | `pub` | Invokes a single model turn via [`invoke_turn`], transparently falling back to a fresh cold |
| `crates/rebyte/src/systems/session/driver.rs` | 115 | `fn` | `invoke_with_warm_fallback_using` | `pub` | Injectable-caller core of [`invoke_turn_with_warm_fallback`] used by both production callers |
| `crates/rebyte/src/systems/session/guards.rs` | 30 | `enum` | `ReadOnlyKey` | `pub` | Canonical fingerprint of a read-only inspection tool call used to detect |
| `crates/rebyte/src/systems/session/guards.rs` | 47 | `enum` | `InspectLoopVerdict` | `pub` | Decision returned by [`InspectLoopGuard`] after observing one non-check turn. |
| `crates/rebyte/src/systems/session/guards.rs` | 60 | `struct` | `InspectLoopGuard` | `pub` | Guards a tool-using session against runaway read-only tool loops: |
| `crates/rebyte/src/systems/session/guards.rs` | 68 | `fn` | `new` | `pub` | Creates a fresh read-only loop guard with zero counters. |
| `crates/rebyte/src/systems/session/guards.rs` | 73 | `fn` | `record_productive_turn` | `pub` | Resets consecutive read-only counters and seen keys after a productive check/action turn. |
| `crates/rebyte/src/systems/session/guards.rs` | 79 | `fn` | `record_no_tool_turn` | `pub` | Records a turn that emitted neither a valid tool call nor a code block. |
| `crates/rebyte/src/systems/session/guards.rs` | 84 | `fn` | `record_readonly_turn` | `pub` | Records a pure read-only inspection turn and decides whether to continue or abort. |
| `crates/rebyte/src/systems/session/guards.rs` | 125 | `enum` | `PreCompileRejection` | `pub` | Pre-compile rejection produced by [`check_candidate_guards`]. |
| `crates/rebyte/src/systems/session/guards.rs` | 140 | `fn` | `outcome_label` | `pub` | Returns the canonical outcome label stored in telemetry for this rejection. |
| `crates/rebyte/src/systems/session/guards.rs` | 150 | `fn` | `feedback` | `pub` | Returns the human-readable diagnostic message returned to the model. |
| `crates/rebyte/src/systems/session/guards.rs` | 164 | `fn` | `check_candidate_guards` | `pub` | Runs the shared pre-compile candidate guards (`// UNIT` presence, `raw_offsets`, |
| `crates/rebyte/src/systems/session/guards.rs` | 195 | `struct` | `StopBudget` | `pub` | Shared stop-rule budget parameters checked before every model turn. |
| `crates/rebyte/src/systems/session/guards.rs` | 208 | `fn` | `check_stopped` | `pub` | Returns `Ok(true)` if any stop condition (user stop, quota outage, deadline, or token budget) |
| `crates/rebyte/src/systems/session/warm_carry.rs` | 10 | `enum` | `SessionMode` | `pub` | Execution mode of one unified LLM session turn. |
| `crates/rebyte/src/systems/session/warm_carry.rs` | 24 | `fn` | `prompt_mode` | `pub` | Returns the provider [`PromptMode`] corresponding to this session mode. |
| `crates/rebyte/src/systems/session/warm_carry.rs` | 36 | `struct` | `WarmCarry` | `pub` | Live provider session state carried out of an exhausted `model_loop` step so `agent_session` |
| `crates/rebyte/src/systems/session/warm_carry.rs` | 55 | `fn` | `max_context_tokens_for` | `pub` | Returns the model profile's maximum context token cap for warm session reuse (`0` = no cap). |
| `crates/rebyte/src/systems/session/warm_carry.rs` | 67 | `fn` | `can_continue` | `pub` | Returns `true` when this warm session may be continued directly for `target_model` under |
| `crates/rebyte/src/systems/session/warm_carry.rs` | 79 | `fn` | `build_tool_unlock_prompt` | `pub` | Renders a compact tool-unlock continuation prompt for L3 turn 1 on a live warm session. |
| `crates/rebyte/src/systems/session/warm_carry.rs` | 122 | `fn` | `format_cold_prior_context` | `pub` | Formats `best_code` and `prior_feedback` for a cold-start `AGENT_PAGE` when `WarmCarry` |
