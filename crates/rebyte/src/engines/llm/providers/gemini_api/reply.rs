//! Parses Gemini REST JSON replies and classifies quota, rate-limit, model-unavailable, and truncation errors.

use std::time::Duration;

use serde_json::Value;

use super::super::Usage;

/// Error classification for a Gemini REST response used by [`super::GeminiQuota`] to pace or rotate models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GeminiApiError {
    MaxOutputTokens {
        detail: String,
        usage: Usage,
    },
    DailyQuotaExhausted(String),
    RateLimited {
        retry_after: Duration,
        detail: String,
    },
    ModelUnavailable(String),
    Fatal(String),
}

impl GeminiApiError {
    /// Returns the human-readable error message carried by this variant.
    pub(crate) fn message(&self) -> &str {
        match self {
            Self::MaxOutputTokens { detail: msg, .. }
            | Self::DailyQuotaExhausted(msg)
            | Self::RateLimited { detail: msg, .. }
            | Self::ModelUnavailable(msg)
            | Self::Fatal(msg) => msg,
        }
    }
}

/// Parses a `retryDelay` string like `"42s"` or `"18.5s"` from Google RPC `RetryInfo`.
pub(crate) fn parse_retry_delay(text: &str) -> Option<Duration> {
    let trimmed = text.trim().strip_suffix('s')?.trim();
    let secs: f64 = trimmed.parse().ok()?;
    if secs.is_finite() && secs >= 0.0 {
        Some(Duration::from_secs_f64(secs.clamp(1.0, 300.0)))
    } else {
        None
    }
}

/// Parses a Gemini `:generateContent` or `/v1beta/interactions` JSON response into `(text, Usage)`.
pub(crate) fn parse_gemini_response(raw: &str) -> Result<(String, Usage), GeminiApiError> {
    let reply: Value = serde_json::from_str(raw).map_err(|_| GeminiApiError::RateLimited {
        retry_after: Duration::from_secs(10),
        detail: format!(
            "not a Gemini JSON response: {}",
            raw.chars().take(400).collect::<String>()
        ),
    })?;
    if let Some(error) = reply.get("error") {
        let code = error.get("code").and_then(Value::as_u64).unwrap_or(500);
        let status = error
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("UNKNOWN");
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("the Gemini API returned an error");
        let raw_error = error.to_string();
        let lower = raw_error.to_ascii_lowercase();
        let mut retry_delay = Duration::from_secs(20);
        if let Some(details) = error.get("details").and_then(Value::as_array) {
            for item in details {
                if let Some(delay_str) = item.get("retryDelay").and_then(Value::as_str)
                    && let Some(parsed_delay) = parse_retry_delay(delay_str)
                {
                    retry_delay = parsed_delay;
                }
            }
        }
        let detail: String = message.chars().take(600).collect();
        if code == 404
            || status == "NOT_FOUND"
            || lower.contains("not found")
            || lower.contains("is not supported for generatecontent")
        {
            return Err(GeminiApiError::ModelUnavailable(detail));
        }
        if code == 429 || status == "RESOURCE_EXHAUSTED" {
            let is_daily = lower.contains("perday")
                || lower.contains("per_day")
                || lower.contains("requestsperday")
                || lower.contains("rpd")
                || lower.contains("daily");
            if is_daily {
                return Err(GeminiApiError::DailyQuotaExhausted(detail));
            }
            return Err(GeminiApiError::RateLimited {
                retry_after: retry_delay,
                detail,
            });
        }
        if matches!(code, 500 | 502 | 503 | 504)
            || matches!(status, "UNAVAILABLE" | "INTERNAL" | "DEADLINE_EXCEEDED")
            || lower.contains("not supported for this model")
        {
            return Err(GeminiApiError::RateLimited {
                retry_after: Duration::from_secs(15),
                detail,
            });
        }
        return Err(GeminiApiError::Fatal(detail));
    }

    let mut text = String::new();
    let mut hit_max_tokens = false;
    // Standard `:generateContent` shape: `candidates[].content.parts[]`
    if let Some(candidates) = reply.get("candidates").and_then(Value::as_array) {
        for candidate in candidates {
            if candidate
                .get("finishReason")
                .and_then(Value::as_str)
                .is_some_and(|r| r.eq_ignore_ascii_case("MAX_TOKENS"))
            {
                hit_max_tokens = true;
            }
            if let Some(parts) = candidate
                .get("content")
                .and_then(|c| c.get("parts"))
                .and_then(Value::as_array)
            {
                for part in parts {
                    // Skip internal thought summaries when `thought: true`.
                    if part
                        .get("thought")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    if let Some(piece) = part.get("text").and_then(Value::as_str) {
                        text.push_str(piece);
                    }
                }
            }
        }
    }
    // Fallback `/v1beta/interactions` shape: `steps[].content[].text` or `outputs[].text`
    if text.is_empty()
        && let Some(steps) = reply.get("steps").and_then(Value::as_array)
    {
        for step in steps {
            if step.get("type").and_then(Value::as_str) == Some("model_output")
                && let Some(contents) = step.get("content").and_then(Value::as_array)
            {
                for item in contents {
                    if let Some(piece) = item.get("text").and_then(Value::as_str) {
                        text.push_str(piece);
                    }
                }
            }
        }
    }
    if text.is_empty()
        && let Some(outputs) = reply.get("outputs").and_then(Value::as_array)
    {
        for item in outputs {
            if let Some(piece) = item.get("text").and_then(Value::as_str) {
                text.push_str(piece);
            }
        }
    }

    let mut usage = Usage::default();
    if let Some(meta) = reply.get("usageMetadata") {
        let num = |k: &str| meta.get(k).and_then(Value::as_u64).unwrap_or(0);
        usage.input = num("promptTokenCount");
        usage.output = num("candidatesTokenCount") + num("thoughtsTokenCount");
        usage.cache_read = num("cachedContentTokenCount");
    } else if let Some(meta) = reply.get("usage") {
        let num = |k: &str| meta.get(k).and_then(Value::as_u64).unwrap_or(0);
        usage.input = num("total_input_tokens");
        usage.output = num("total_output_tokens") + num("total_thought_tokens");
        usage.cache_read = num("total_cached_tokens");
    }
    if hit_max_tokens {
        return Err(GeminiApiError::MaxOutputTokens {
            detail: "Gemini response truncated at MAX_TOKENS".to_string(),
            usage,
        });
    }
    if text.trim().is_empty() {
        return Err(GeminiApiError::RateLimited {
            retry_after: Duration::from_secs(10),
            detail:
                "model returned an empty response (or promptFeedback block); rotating to next model"
                    .to_string(),
        });
    }
    Ok((text, usage))
}
