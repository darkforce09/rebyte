//! Unified single-turn model invocation, activity tracking, and warm-to-cold fallback driver
//! shared by `model_loop` ([`SessionMode::OneShot`]) and `agent_session` ([`SessionMode::ToolAgent`]).

use std::path::Path;

use super::warm_carry::SessionMode;
use crate::engines::llm::catalog::ModelRef;
use crate::engines::llm::providers::{
    self as callers, CallErrorKind, CallRequest, CallSink, ModelReply,
};
use crate::runtime::slot_scheduler;

/// Parameters for invoking one LLM turn through the unified session driver.
#[derive(Debug, Clone, Copy)]
pub struct TurnRequest<'a> {
    /// Session execution mode (`OneShot` vs `ToolAgent`).
    pub mode: SessionMode,
    /// Model reference to call.
    pub model: ModelRef,
    /// Unit area name (for live scheduler activity display).
    pub area: &'a str,
    /// Unit stem name (for live scheduler activity display).
    pub stem: &'a str,
    /// Target function address.
    pub address: u64,
    /// Stage label recorded in live scheduler activity (e.g. `"low"`, `"high"`, `"L3"`).
    pub stage_label: &'a str,
    /// 1-based attempt or turn number.
    pub turn: u64,
    /// Prompt text sent on this turn.
    pub prompt: &'a str,
    /// Existing provider session ID when continuing a warm conversation, or `None` for cold start.
    pub session_id: Option<&'a str>,
    /// Raw reply sink path under `.rebyte/trials/`.
    pub reply_path: &'a Path,
}

/// Classification of a raw [`ModelReply`] returned by a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnReplyClass {
    /// Valid non-empty reply ready for parsing/evaluation.
    Ready,
    /// Output truncated at provider max-output-token cap (recoverable; not an outage).
    MaxOutputTokens,
    /// Provider call error or empty reply.
    ErrorOrEmpty,
}

/// Classifies `reply` into [`TurnReplyClass`].
pub fn classify_reply(reply: &ModelReply) -> TurnReplyClass {
    if reply.error_kind == CallErrorKind::MaxOutputTokens {
        TurnReplyClass::MaxOutputTokens
    } else if reply.is_error || reply.result.is_empty() {
        TurnReplyClass::ErrorOrEmpty
    } else {
        TurnReplyClass::Ready
    }
}

/// Returns `true` when a failed warm-session resume reply should transparently fall back to a
/// cold full prompt (stale/evicted provider session — NOT quota exhaustion or timeout).
pub fn is_warm_resume_recoverable_error(reply: &ModelReply) -> bool {
    (reply.is_error || reply.result.is_empty())
        && !matches!(
            reply.error_kind,
            CallErrorKind::QuotaExceeded | CallErrorKind::TimedOut
        )
}

/// Returns the observed context window occupancy (`input + cache_read`) of `reply`.
pub fn context_tokens_of(reply: &ModelReply) -> u64 {
    reply.usage.input.saturating_add(reply.usage.cache_read)
}

/// Invokes a single model turn with live [`slot_scheduler::record_agent_activity`] tracking.
pub fn invoke_turn(req: &TurnRequest<'_>) -> ModelReply {
    let _activity = slot_scheduler::record_agent_activity(
        req.area,
        req.stem,
        req.address,
        req.stage_label,
        req.turn as usize,
    );
    callers::call(
        &CallRequest::new(
            req.model,
            req.mode.prompt_mode(),
            req.prompt,
            req.session_id,
        ),
        &CallSink {
            out: req.reply_path,
        },
    )
}

/// Invokes a single model turn via [`invoke_turn`], transparently falling back to a fresh cold
/// prompt (`session_id = None`) when `is_warm` is true and the warm resume failed with a
/// non-quota, non-timeout error.
///
/// Returns `(reply, fell_back_to_cold)`.
pub fn invoke_turn_with_warm_fallback<F>(
    req: &TurnRequest<'_>,
    is_warm: bool,
    build_cold_prompt: F,
) -> Result<(ModelReply, bool), crate::Error>
where
    F: FnOnce() -> Result<String, crate::Error>,
{
    invoke_with_warm_fallback_using(req, is_warm, build_cold_prompt, invoke_turn)
}

/// Injectable-caller core of [`invoke_turn_with_warm_fallback`] used by both production callers
/// and unit tests.
pub fn invoke_with_warm_fallback_using<F, C>(
    req: &TurnRequest<'_>,
    is_warm: bool,
    build_cold_prompt: F,
    mut caller: C,
) -> Result<(ModelReply, bool), crate::Error>
where
    F: FnOnce() -> Result<String, crate::Error>,
    C: FnMut(&TurnRequest<'_>) -> ModelReply,
{
    let first = caller(req);
    if is_warm && is_warm_resume_recoverable_error(&first) {
        let cold_prompt = build_cold_prompt()?;
        let cold_req = TurnRequest {
            prompt: &cold_prompt,
            session_id: None,
            ..*req
        };
        let second = caller(&cold_req);
        return Ok((second, true));
    }
    Ok((first, false))
}
