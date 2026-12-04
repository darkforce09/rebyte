//! Model backends behind one [`Provider`] trait: each folder holds one provider's transport,
//! model table and reply parser; `shared/` holds what they have in common.

mod agy;
mod claude;
mod gemini_api;
mod muse;
mod muse_api;
mod shared;

use std::time::Instant;

use crate::engines::llm::catalog::{Effort, Model, ProviderId, Tuning};
use crate::runtime::slot_scheduler;

pub(in crate::engines::llm) use gemini_api::GEMINI_API_BASE;
pub use gemini_api::gemini_api_keys;
pub(in crate::engines::llm) use shared::https_post_json_blocking;
pub use shared::{
    ApiMessage, CALL_CWD_PLACEHOLDER, CallError, CallErrorKind, CallRequest, CallSink, ModelReply,
    OUT_PLACEHOLDER, PreparedCall, PromptMode, REDACTED, SESSION_PLACEHOLDER, SentCall,
    SessionKind, Transport, Usage, redact_secrets,
};

/// One model backend: its catalog entry and how a call reaches it.
pub trait Provider: Sync {
    /// The provider's id.
    fn id(&self) -> ProviderId;
    /// Where the provider differs from `catalog::GLOBAL`.
    fn defaults(&self) -> Tuning;
    /// Models the provider serves.
    fn models(&self) -> &'static [Model];
    /// The model string the backend is sent for `model` at `effort`.
    fn backend_model(&self, model: &Model, effort: Option<Effort>) -> String {
        match effort {
            None => model.backend_id.to_string(),
            Some(effort) => format!("{}:{effort}", model.backend_id),
        }
    }
    /// Builds the exact call for `request` without I/O: argv and stdin, or URL, headers and body.
    fn prepare(&self, request: &CallRequest) -> Result<PreparedCall, CallError>;
    /// Sends `prepared`, writing the raw reply to `sink`.
    fn execute(&self, prepared: PreparedCall, sink: &CallSink<'_>) -> ModelReply;
}

/// The provider `id` names.
pub fn provider(id: ProviderId) -> &'static dyn Provider {
    match id {
        ProviderId::Claude => &claude::Claude,
        ProviderId::Agy => &agy::Agy,
        ProviderId::Muse => &muse::Muse,
        ProviderId::MuseApi => &muse_api::MuseApi,
        ProviderId::GeminiApi => &gemini_api::GeminiApi,
    }
}

/// Builds the call `request` would make without sending it.
pub fn prepare(request: &CallRequest) -> Result<PreparedCall, CallError> {
    provider(request.model.provider).prepare(request)
}

/// Drops all idle pooled provider child processes immediately (e.g. when the daemon becomes idle,
/// cancels/pauses jobs with `--now`, or shuts down).
pub fn drain_child_pools() -> usize {
    agy::drain_pool()
}

/// Reaps any idle pooled provider child processes whose idle TTL has elapsed.
pub fn prune_idle_child_pools() -> usize {
    agy::prune_expired_idle()
}

/// Makes one call: a canned reply when `REBYTE_FAKE_CALLS` is set, otherwise `prepare` then
/// `execute` on the request's provider. Waits first for a call slot of the model's quota group
/// while the profile's `max_concurrent` calls of the group are in flight. Sets the reply's wall-clock seconds and the record of
/// what was sent, with the raw reply file's content.
pub fn call(request: &CallRequest, sink: &CallSink<'_>) -> ModelReply {
    let started = Instant::now();
    let group = request.model.quota_group();
    let Some(_slot) =
        slot_scheduler::acquire_model_call(&group, request.profile.max_concurrent.cap(), || {
            rebyte_core::job_context::is_stop_requested()
                || shared::stop_requested_for(Some(&group))
        })
    else {
        return ModelReply {
            result: "stopped before model call".to_string(),
            is_error: true,
            error_kind: CallErrorKind::TimedOut,
            ..ModelReply::default()
        };
    };
    let backend = provider(request.model.provider);
    let prepared = backend.prepare(request);
    let mut sent = SentCall::new(request, prepared.as_ref().ok());
    let _ = std::fs::remove_file(sink.out);
    let mut reply = match shared::fake_caller::pop_fake_call(sink.out, request.session.as_deref()) {
        Some(reply) => reply,
        None => match prepared {
            Ok(prepared) => backend.execute(prepared, sink),
            Err(error) => error.into_reply(),
        },
    };
    reply.seconds = (started.elapsed().as_secs_f64() * 10.0).round() / 10.0;
    sent.reply_raw = std::fs::read_to_string(sink.out).ok();
    reply.sent = Some(Box::new(sent));
    reply
}

#[cfg(test)]
mod tests;
