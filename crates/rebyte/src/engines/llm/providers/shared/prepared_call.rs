//! What a call sends: the `CallRequest` a caller builds, and the `PreparedCall` a provider turns
//! it into without I/O (the dry run), with placeholders for values only execution knows.

use std::path::Path;

use serde_json::{Map, Value, json};

use super::reply::{CallErrorKind, ModelReply, PromptMode};
use crate::engines::llm::catalog::{ModelRef, Profile, resolve};

/// Stands in for the shared empty working folder of subprocess callers.
pub const CALL_CWD_PLACEHOLDER: &str = "<call-cwd>";
/// Stands in for a freshly generated session id.
pub const SESSION_PLACEHOLDER: &str = "<session-id>";
/// Stands in for the per-try reply file inside the function's work folder.
pub const OUT_PLACEHOLDER: &str = "<out>/reply-01.json";
/// Replaces secret header values (API keys).
pub const REDACTED: &str = "<redacted>";

/// One model call as the caller states it.
#[derive(Debug, Clone, PartialEq)]
pub struct CallRequest {
    pub model: ModelRef,
    /// Resolved settings of `model`.
    pub profile: Profile,
    /// System prompt for `mode` (empty when the profile sends none in that mode).
    pub system: &'static str,
    /// The page or follow-up text of this turn.
    pub user: String,
    pub mode: PromptMode,
    /// Backend session to continue; `None` starts a fresh one.
    pub session: Option<String>,
}

impl CallRequest {
    /// A call to `model` with its resolved profile and that profile's system prompt for `mode`.
    pub fn new(model: ModelRef, mode: PromptMode, user: &str, session: Option<&str>) -> Self {
        let profile = resolve(&model);
        let system = match mode {
            PromptMode::CodeBlocksOnly => profile.system.text,
            PromptMode::AgentToolLoop if profile.system_in_agent_mode => profile.agent_system.text,
            PromptMode::AgentToolLoop => "",
        };
        Self {
            model,
            profile,
            system,
            user: user.to_string(),
            mode,
            session: session.map(str::to_string),
        }
    }

    /// Model string the backend is sent.
    pub fn backend_model(&self) -> String {
        self.model.backend_model()
    }

    /// Wall-clock limit of the call.
    pub fn timeout(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.profile.timeout_secs)
    }
}

/// How a prepared call reaches its backend.
#[derive(Debug, Clone, PartialEq)]
pub enum Transport {
    /// A child process: `argv[0]` is the program; `stdin` is written then closed.
    Subprocess {
        argv: Vec<String>,
        env: Vec<(String, String)>,
        stdin: Option<String>,
    },
    /// One HTTPS POST of a JSON body; secret header values are [`REDACTED`].
    Https {
        url: String,
        headers: Vec<(String, String)>,
        body: Value,
    },
}

/// Exact system text, user text and transport of one call, built without I/O.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedCall {
    /// Text sent as the system prompt; empty when it travels inside the user text or is absent.
    pub system: String,
    /// User text after every provider transformation.
    pub prompt: String,
    pub transport: Transport,
    /// Places where a real call may differ from this request, and why.
    pub notes: Vec<String>,
    /// The request this call was prepared from.
    pub input: CallRequest,
}

impl PreparedCall {
    /// The transport as JSON: program/argv/env/stdin, or method/url/headers/body.
    pub fn request(&self) -> Value {
        match &self.transport {
            Transport::Subprocess { argv, env, stdin } => json!({
                "transport": "subprocess",
                "program": argv.first().cloned().unwrap_or_default(),
                "argv": argv.get(1..).unwrap_or_default(),
                "cwd": CALL_CWD_PLACEHOLDER,
                "env": string_map(env),
                "stdin": stdin,
            }),
            Transport::Https { url, headers, body } => json!({
                "transport": "https",
                "method": "POST",
                "url": url,
                "headers": string_map(headers),
                "body": body,
            }),
        }
    }
}

fn string_map(pairs: &[(String, String)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(key, value)| (key.clone(), Value::String(value.clone())))
        .collect()
}

/// Owned `(name, value)` pairs from borrowed ones.
pub(in crate::engines::llm::providers) fn owned_pairs(
    pairs: &[(&str, &str)],
) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
        .collect()
}

/// Where a call writes its raw reply.
#[derive(Debug, Clone, Copy)]
pub struct CallSink<'a> {
    /// Reply file inside the try's work folder.
    pub out: &'a Path,
}

/// Why a call could not be prepared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallError {
    pub kind: CallErrorKind,
    pub detail: String,
}

impl CallError {
    /// The failure as an error reply.
    pub fn into_reply(self) -> ModelReply {
        ModelReply {
            result: self.detail,
            is_error: true,
            error_kind: self.kind,
            ..ModelReply::default()
        }
    }
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detail)
    }
}
