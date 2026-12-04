//! Gemini `:batchEmbedContents` HTTP client (parameterized by output dimension)
//! with automatic model fallback (`gemini-embedding-2` -> `gemini-embedding-001`)
//! and API key rotation.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use super::structural_features::{EMBEDDING_MODELS, normalize_vector};
use crate::engines::llm::providers as callers;

/// Maximum texts sent in a single Gemini `:batchEmbedContents` request.
pub const EMBED_BATCH_SIZE: usize = 100;

static NEXT_KEY_INDEX: AtomicUsize = AtomicUsize::new(0);

/// Builds a Gemini `:batchEmbedContents` JSON request body for `dim`-dimensional vectors.
pub fn build_batch_embed_request(model: &str, dim: usize, texts: &[String]) -> Value {
    let model_path = if model.starts_with("models/") {
        model.to_string()
    } else {
        format!("models/{model}")
    };
    let requests: Vec<Value> = texts
        .iter()
        .map(|text| {
            json!({
                "model": model_path,
                "content": {
                    "parts": [{"text": text}]
                },
                "outputDimensionality": dim
            })
        })
        .collect();
    json!({ "requests": requests })
}

/// Parses a `:batchEmbedContents` response into a list of L2-normalized vectors.
pub fn parse_batch_embed_response(raw: &str) -> Result<Vec<Vec<f32>>, String> {
    let value: Value = serde_json::from_str(raw).map_err(|_| {
        format!(
            "not a batchEmbedContents JSON response: {}",
            raw.chars().take(300).collect::<String>()
        )
    })?;
    if let Some(error) = value.get("error") {
        let msg = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("embedding API error");
        return Err(msg.chars().take(400).collect());
    }
    let Some(items) = value.get("embeddings").and_then(Value::as_array) else {
        return Err("missing `embeddings` array in response".to_string());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(vals) = item.get("values").and_then(Value::as_array) else {
            return Err("missing `values` in embedding entry".to_string());
        };
        let vec: Vec<f32> = vals
            .iter()
            .map(|v| v.as_f64().unwrap_or(0.0) as f32)
            .collect();
        out.push(normalize_vector(vec));
    }
    Ok(out)
}

/// Calls `:batchEmbedContents` synchronously via `curl -K` (0600 ephemeral header config,
/// process-group isolation, and stop/deadline guards) for `dim`-dimensional output vectors.
pub fn call_batch_embed(
    model: &str,
    dim: usize,
    api_key: &str,
    texts: &[String],
) -> Result<Vec<Vec<f32>>, String> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let url = format!("{}/{model}:batchEmbedContents", callers::GEMINI_API_BASE);
    let body = build_batch_embed_request(model, dim, texts);
    let payload = serde_json::to_vec(&body)
        .map_err(|error| format!("serializing batchEmbedContents payload: {error}"))?;
    let raw = callers::https_post_json_blocking(
        &url,
        &[
            ("content-type", "application/json"),
            ("x-goog-api-key", api_key),
        ],
        &payload,
        60,
        10,
    )?;
    parse_batch_embed_response(&raw)
}

/// Embeds one batch (`<= EMBED_BATCH_SIZE`) trying `preferred_model` (if any) then
/// `EMBEDDING_MODELS`, rotating API keys and retrying briefly on transient rate limits.
pub fn embed_batch_with_fallback(
    preferred_model: Option<&str>,
    dim: usize,
    keys: &[String],
    disabled_models: &mut BTreeSet<String>,
    texts: &[String],
) -> Result<(String, Vec<Vec<f32>>), String> {
    if texts.is_empty() {
        let model = preferred_model.unwrap_or(EMBEDDING_MODELS[0]).to_string();
        return Ok((model, Vec::new()));
    }
    if keys.is_empty() {
        return Err(
            "no Gemini API key configured (GEMINI_API_KEY or .rebyte/config/config.json)"
                .to_string(),
        );
    }
    let mut models: Vec<&str> = Vec::new();
    if let Some(pref) = preferred_model
        && !pref.is_empty()
    {
        models.push(pref);
    }
    for m in EMBEDDING_MODELS {
        if !models.contains(&m) {
            models.push(m);
        }
    }
    let mut model_errors: Vec<String> = Vec::new();
    for model in models {
        if disabled_models.contains(model) {
            continue;
        }
        let start_key = NEXT_KEY_INDEX.fetch_add(1, Ordering::Relaxed) % keys.len();
        let mut model_last_err = String::new();
        for attempt in 0..3usize {
            let mut model_unsupported = false;
            let mut all_quota_exhausted = true;
            for key_offset in 0..keys.len() {
                let api_key = &keys[(start_key + key_offset) % keys.len()];
                match call_batch_embed(model, dim, api_key, texts) {
                    Ok(vecs) if vecs.len() == texts.len() => {
                        return Ok((model.to_string(), vecs));
                    }
                    Ok(vecs) => {
                        all_quota_exhausted = false;
                        model_last_err = format!(
                            "batchEmbedContents returned {} vectors for {} inputs",
                            vecs.len(),
                            texts.len()
                        );
                    }
                    Err(err) => {
                        let lower = err.to_ascii_lowercase();
                        model_last_err = err;
                        if lower.contains("not found") || lower.contains("not supported") {
                            disabled_models.insert(model.to_string());
                            model_unsupported = true;
                            all_quota_exhausted = false;
                            break;
                        }
                        if !(lower.contains("requests per day")
                            || lower.contains("free_tier_requests")
                            || lower.contains("exceeded your current quota"))
                        {
                            all_quota_exhausted = false;
                        }
                    }
                }
            }
            if model_unsupported || all_quota_exhausted {
                break;
            }
            if attempt + 1 < 3 {
                std::thread::sleep(Duration::from_millis(500 * (attempt as u64 + 1)));
            }
        }
        if !model_last_err.is_empty() {
            model_errors.push(format!("{model}: {model_last_err}"));
        }
    }
    if model_errors.is_empty() {
        Err("all embedding models failed".to_string())
    } else {
        Err(model_errors.join(" | "))
    }
}
