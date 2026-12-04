//! `muse-api` provider: the Muse contributor Messages API over HTTPS. The client keeps each
//! conversation's turns in memory and replays them with every request.

mod models;
mod reply;

use std::sync::{LazyLock, Mutex};

use serde_json::{Value, json};

use super::Provider;
use super::shared::{
    ApiMessage, CallError, CallErrorKind, CallRequest, CallSink, History, ModelReply, PreparedCall,
    REDACTED, Transport, block_on_api, cost_text, fresh_session_id, https_post_json_with_timeout,
    lock,
};
use crate::engines::llm::catalog::{Model, OutputCap, ProviderId, SessionMode, Tuning};

pub(in crate::engines::llm) use models::{DEFAULTS, MODELS};

/// Muse contributor Messages API endpoint.
const URL: &str = "https://api.meta.ai/v1/messages";

/// Turns of recent `muse-api` conversations.
static HISTORY: LazyLock<Mutex<History>> = LazyLock::new(Mutex::default);

/// The `muse-api` provider.
pub(super) struct MuseApi;

/// Messages API body: model, the profile's output cap, the system prompt, earlier turns and
/// this turn, and the effort when one is given.
fn request_body(
    model: &str,
    effort: Option<&str>,
    max_output_tokens: OutputCap,
    system: &str,
    history: &[ApiMessage],
    prompt: &str,
) -> Value {
    let mut messages: Vec<Value> = history
        .iter()
        .map(|turn| json!({"role": turn.role, "content": turn.content}))
        .collect();
    messages.push(json!({"role": "user", "content": prompt}));
    let mut body = json!({
        "model": model,
        "system": system,
        "messages": messages,
    });
    if let OutputCap::Tokens(tokens) = max_output_tokens {
        body["max_tokens"] = json!(tokens);
    }
    if let Some(effort) = effort {
        body["reasoning_effort"] = Value::String(effort.to_string());
    }
    body
}

/// HTTPS headers of a call authenticated with `key`.
fn headers(key: &str) -> Vec<(String, String)> {
    [
        ("content-type", "application/json"),
        ("x-api-key", key),
        ("anthropic-version", "2023-06-01"),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value.to_string()))
    .collect()
}

impl Provider for MuseApi {
    fn id(&self) -> ProviderId {
        ProviderId::MuseApi
    }

    fn defaults(&self) -> Tuning {
        DEFAULTS
    }

    fn models(&self) -> &'static [Model] {
        MODELS
    }

    fn prepare(&self, request: &CallRequest) -> Result<PreparedCall, CallError> {
        let (name, effort) = super::muse::contributor_model(&request.backend_model());
        let history = request
            .session
            .as_deref()
            .map(|sid| lock(&HISTORY).get(sid))
            .unwrap_or_default();
        let body = request_body(
            &name,
            effort.as_deref(),
            request.profile.max_output_tokens,
            request.system,
            &history,
            &request.user,
        );
        Ok(PreparedCall {
            system: request.system.to_string(),
            prompt: request.user.clone(),
            transport: Transport::Https {
                url: URL.to_string(),
                headers: headers(REDACTED),
                body,
            },
            notes: Vec::new(),
            input: request.clone(),
        })
    }

    fn execute(&self, prepared: PreparedCall, sink: &CallSink<'_>) -> ModelReply {
        let input = &prepared.input;
        let Some(key) = rebyte_core::config::muse_api_key() else {
            return ModelReply {
                session: input.session.clone(),
                ..ModelReply::failure(
                    CallErrorKind::Fatal,
                    "muse-api needs META_API_KEY, ANTHROPIC_AUTH_TOKEN, or secrets.muse_api_key in .rebyte/config/config.json",
                )
            };
        };
        let Transport::Https { url, body, .. } = &prepared.transport else {
            return ModelReply::failure(CallErrorKind::Fatal, "muse-api calls are HTTPS posts");
        };
        let sid = input.session.clone().unwrap_or_else(fresh_session_id);
        let headers = headers(&key);
        let header_refs: Vec<(&str, &str)> = headers
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let posted = block_on_api(https_post_json_with_timeout(
            url,
            &header_refs,
            body,
            input.profile.timeout_secs,
        ));
        let raw = match posted {
            Ok(raw) => raw,
            Err(detail) => {
                return ModelReply {
                    session: Some(sid),
                    ..ModelReply::transport_failure(detail)
                };
            }
        };
        let _ = std::fs::write(sink.out, &raw);
        let price = input.profile.price;
        match reply::parse_response(&raw) {
            Ok((text, usage, stop_reason)) if stop_reason == "max_tokens" => ModelReply {
                result: if text.trim().is_empty() {
                    "response truncated at max_tokens".to_string()
                } else {
                    text
                },
                is_error: true,
                error_kind: CallErrorKind::MaxOutputTokens,
                session: None,
                cost: cost_text(price, &usage, None),
                usage,
                ..ModelReply::default()
            },
            Ok((text, usage, _)) => {
                let max_messages = match input.profile.session {
                    SessionMode::History { turns } => turns,
                    SessionMode::None | SessionMode::Resume => None,
                };
                lock(&HISTORY).push(
                    &sid,
                    input.user.clone(),
                    "assistant",
                    text.clone(),
                    max_messages,
                );
                ModelReply {
                    result: text,
                    session: Some(sid),
                    cost: cost_text(price, &usage, None),
                    usage,
                    ..ModelReply::default()
                }
            }
            Err(detail) => ModelReply {
                session: Some(sid),
                ..ModelReply::failure(CallErrorKind::Transient, detail)
            },
        }
    }
}

#[cfg(test)]
mod tests;
