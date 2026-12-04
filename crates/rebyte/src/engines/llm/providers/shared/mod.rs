//! Code every provider shares: request and reply types, the record of what a call sent, the
//! subprocess runner, the HTTPS POST helper, session ids and history, and the file-backed fake
//! caller.

pub(super) mod fake_caller;
pub(super) mod https_post;
mod prepared_call;
mod reply;
pub(super) mod run_child;
mod sent_call;
mod session;

pub(in crate::engines::llm) use https_post::https_post_json_blocking;
pub(super) use https_post::{block_on_api, https_post_json_with_timeout};
pub(super) use prepared_call::owned_pairs;
pub use prepared_call::{
    CALL_CWD_PLACEHOLDER, CallError, CallRequest, CallSink, OUT_PLACEHOLDER, PreparedCall,
    REDACTED, SESSION_PLACEHOLDER, Transport,
};
pub use reply::{CallErrorKind, ModelReply, PromptMode, Usage};
pub(super) use reply::{cost_text, parsed_with_stderr, with_stderr_detail};
pub(super) use run_child::run_with_timeout_env;
pub use sent_call::{SentCall, SessionKind, redact_secrets};
pub use session::ApiMessage;
pub(super) use session::{History, fresh_session_id, lock, stop_requested_for};

/// Path of the shared empty folder subprocess callers run in (the caller creates it).
#[allow(clippy::result_large_err)]
pub(super) fn call_cwd() -> Result<std::path::PathBuf, ModelReply> {
    rebyte_core::workspace::call_cwd_dir()
        .map_err(|error| ModelReply::failure(CallErrorKind::Fatal, error.to_string()))
}

#[cfg(test)]
mod tests;
