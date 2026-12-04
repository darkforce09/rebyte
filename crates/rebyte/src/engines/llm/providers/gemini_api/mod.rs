//! `gemini-api` provider: the Google Gemini REST API with free-tier rate pacing, key rotation,
//! and fallback along a chain of models. The client keeps each conversation's recent turns in
//! memory and replays them with every request.

mod call;
mod models;
mod quota_pool;
mod quota_slots;
mod reply;
mod request;

use super::Provider;
use super::shared::{
    CallError, CallRequest, CallSink, ModelReply, PreparedCall, REDACTED, Transport, block_on_api,
    lock, owned_pairs,
};
use crate::engines::llm::catalog::{Model, ProviderId, Tuning};

pub(in crate::engines::llm) use models::{DEFAULTS, GEMINI_API_BASE, MODELS};
pub use rebyte_core::config::gemini_api_keys;

/// The `gemini-api` provider.
pub(super) struct GeminiApi;

impl Provider for GeminiApi {
    fn id(&self) -> ProviderId {
        ProviderId::GeminiApi
    }

    fn defaults(&self) -> Tuning {
        DEFAULTS
    }

    fn models(&self) -> &'static [Model] {
        MODELS
    }

    /// The request to the first model of the chain; a real call may move along the chain.
    fn prepare(&self, request: &CallRequest) -> Result<PreparedCall, CallError> {
        let spec = request.backend_model();
        let candidates = models::expand_gemini_models(&spec);
        let model = candidates.first().cloned().unwrap_or(spec);
        let history = request
            .session
            .as_deref()
            .map(|sid| lock(&call::HISTORY).get(sid))
            .unwrap_or_default();
        let body = request::request_body(
            &model,
            request.system,
            &history,
            &request.user,
            request.mode,
        );
        let system = body
            .pointer("/systemInstruction/parts/0/text")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string();
        let sent_prompt = body
            .pointer(&format!("/contents/{}/parts/0/text", history.len()))
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string();
        let mut notes = Vec::new();
        if candidates.len() > 1 {
            notes.push(format!(
                "a real call sends to the first of {} candidate models ({}) that has quota left; this request uses the first",
                candidates.len(),
                candidates.join(", ")
            ));
        }
        if body.get("generationConfig").is_some() {
            notes.push(
                "a real call resends once without `generationConfig` when the model rejects the thinking setting".to_string(),
            );
        }
        Ok(PreparedCall {
            system,
            prompt: sent_prompt,
            transport: Transport::Https {
                url: call::gemini_url(&model),
                headers: owned_pairs(&call::gemini_headers(REDACTED)),
                body,
            },
            notes,
            input: request.clone(),
        })
    }

    /// Rebuilds the body for whichever chain model gets the quota slot.
    fn execute(&self, prepared: PreparedCall, sink: &CallSink<'_>) -> ModelReply {
        block_on_api(call::call_gemini_api(&prepared.input, sink.out))
    }
}

#[cfg(test)]
mod tests;
