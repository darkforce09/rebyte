//! Unified LLM turn driver, seamless same-model [`WarmCarry`] escalation, and shared
//! pre-compile / read-only inspection guards shared by `model_loop` and `agent_session`.

mod driver;
mod guards;
mod warm_carry;

#[cfg(test)]
mod tests;

pub use driver::{
    TurnReplyClass, TurnRequest, classify_reply, context_tokens_of, invoke_turn,
    invoke_turn_with_warm_fallback, invoke_with_warm_fallback_using,
    is_warm_resume_recoverable_error,
};
pub use guards::{
    ACTIVE_HEADER_NOTE, InspectLoopGuard, InspectLoopVerdict, MAX_CONSECUTIVE_READONLY_TURNS,
    MAX_INSPECT_TURNS, PreCompileRejection, ReadOnlyKey, StopBudget, check_candidate_guards,
    check_stopped,
};
pub use warm_carry::{SessionMode, WarmCarry};
