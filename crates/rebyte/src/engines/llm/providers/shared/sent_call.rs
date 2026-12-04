//! What one call actually sent, kept on its reply for the call log: provider, effort, profile
//! hash, session kind, the exact system and prompt text, and the request with secrets removed.

use serde_json::{Value, json};

use super::prepared_call::{CallRequest, PreparedCall, REDACTED};
use crate::engines::llm::catalog::SessionMode;

/// Name segments (split at `-`, `_` and `.`) that mark a header, environment variable or URL
/// query parameter as a secret.
const SECRET_SEGMENTS: [&str; 7] = [
    "key",
    "apikey",
    "token",
    "secret",
    "authorization",
    "password",
    "auth",
];

/// How a call relates to the backend's conversation state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    /// First turn of a fresh session.
    Cold,
    /// A turn that continues an existing session.
    Warm,
    /// The provider keeps no session; every turn stands alone.
    Stateless,
}

impl SessionKind {
    /// Stored `calls.session_kind` string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cold => "cold",
            Self::Warm => "warm",
            Self::Stateless => "stateless",
        }
    }

    fn of(request: &CallRequest) -> Self {
        if request.session.is_some() {
            Self::Warm
        } else if request.profile.session == SessionMode::None {
            Self::Stateless
        } else {
            Self::Cold
        }
    }
}

/// The record of one sent call.
#[derive(Debug, Clone, PartialEq)]
pub struct SentCall {
    /// Catalog provider id.
    pub provider: &'static str,
    /// Effort name, when the model reference names one.
    pub effort: Option<&'static str>,
    /// SHA-256 of the serialized resolved profile.
    pub profile_hash: String,
    pub session_kind: SessionKind,
    /// System text sent (empty when absent or carried inside the prompt).
    pub system: String,
    /// Prompt text sent in this turn.
    pub prompt: String,
    /// Model reference, profile and transport as pretty JSON, with secrets replaced.
    pub request: String,
    /// Raw reply the backend returned (the reply file's content), when it wrote one.
    pub reply_raw: Option<String>,
}

impl SentCall {
    /// The record of `request` as `prepared` sends it, or as the request states it when
    /// preparing failed.
    pub fn new(request: &CallRequest, prepared: Option<&PreparedCall>) -> Self {
        let profile = serde_json::to_value(request.profile).unwrap_or(Value::Null);
        let profile_text = serde_json::to_string(&profile).unwrap_or_default();
        let (system, prompt, transport) = match prepared {
            Some(prepared) => (
                prepared.system.clone(),
                prepared.prompt.clone(),
                prepared.request(),
            ),
            None => (
                request.system.to_string(),
                request.user.clone(),
                Value::Null,
            ),
        };
        let mut document = json!({
            "model": request.model.to_string(),
            "backend_model": request.backend_model(),
            "session": request.session,
            "profile": profile,
            "request": transport,
        });
        redact_secrets(&mut document);
        Self {
            provider: request.model.provider.as_str(),
            effort: request.model.effort.map(|effort| effort.as_str()),
            profile_hash: rebyte_storage::sha256_hex(profile_text.as_bytes()),
            session_kind: SessionKind::of(request),
            system,
            prompt,
            request: serde_json::to_string_pretty(&document).unwrap_or_default(),
            reply_raw: None,
        }
    }
}

/// Replaces with [`REDACTED`] every value under a header or environment name that names a
/// secret, and every `key=` URL query value.
pub fn redact_secrets(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (name, entry) in map.iter_mut() {
                if matches!(name.as_str(), "headers" | "env")
                    && let Value::Object(pairs) = entry
                {
                    for (pair_name, pair_value) in pairs.iter_mut() {
                        if is_secret_name(pair_name) && pair_value.is_string() {
                            *pair_value = Value::String(REDACTED.to_string());
                        }
                    }
                } else if name == "url"
                    && let Value::String(url) = entry
                {
                    *url = redact_url_key(url);
                } else {
                    redact_secrets(entry);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(redact_secrets),
        _ => {}
    }
}

fn is_secret_name(name: &str) -> bool {
    name.to_ascii_lowercase()
        .split(['-', '_', '.'])
        .any(|segment| SECRET_SEGMENTS.contains(&segment))
}

fn redact_url_key(url: &str) -> String {
    let Some((base, query)) = url.split_once('?') else {
        return url.to_string();
    };
    let params: Vec<String> = query
        .split('&')
        .map(|param| match param.split_once('=') {
            Some((name, _)) if is_secret_name(name) => format!("{name}={REDACTED}"),
            _ => param.to_string(),
        })
        .collect();
    format!("{base}?{}", params.join("&"))
}
