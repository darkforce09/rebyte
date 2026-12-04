//! Maps the `claude -p --output-format json` reply onto [`ModelReply`], classifying output
//! truncation and quota errors.

use serde_json::Value;

use super::super::shared::{CallErrorKind, ModelReply, Usage};

fn usage_of(value: &Value) -> Usage {
    let number = |key: &str| value.get(key).and_then(Value::as_u64).unwrap_or(0);
    Usage {
        input: number("input_tokens"),
        output: number("output_tokens"),
        cache_read: number("cache_read_input_tokens"),
        cache_write: number("cache_creation_input_tokens"),
    }
}

/// Billing weight of a token count relative to one uncached input token: a 5-minute cache write
/// costs 1.25x, a 1-hour write 2x, a cache read 0.1x and an output token 5x on every Claude model.
fn billed_weight(input: f64, write_5m: f64, write_1h: f64, cache_read: f64, output: f64) -> f64 {
    input + 1.25 * write_5m + 2.0 * write_1h + 0.1 * cache_read + 5.0 * output
}

/// Cost of this turn alone. `total_cost_usd` and `modelUsage` cover the whole session, so on a
/// resumed session they include every earlier turn; only `usage` is per turn. The session total
/// is therefore scaled by this turn's share of the session's billed token weight.
fn turn_cost_usd(reply: &Value) -> Option<f64> {
    let total = reply.get("total_cost_usd").and_then(Value::as_f64)?;
    let float = |value: &Value, key: &str| value.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    let session_weight: f64 = reply
        .get("modelUsage")
        .and_then(Value::as_object)?
        .values()
        .map(|model| {
            let write_1h = float(model, "cacheCreationEphemeral1hInputTokens");
            billed_weight(
                float(model, "inputTokens"),
                float(model, "cacheCreationInputTokens") - write_1h,
                write_1h,
                float(model, "cacheReadInputTokens"),
                float(model, "outputTokens"),
            )
        })
        .sum();
    let usage = reply.get("usage")?;
    let write_1h = usage
        .get("cache_creation")
        .map_or(0.0, |split| float(split, "ephemeral_1h_input_tokens"));
    let turn_weight = billed_weight(
        float(usage, "input_tokens"),
        float(usage, "cache_creation_input_tokens") - write_1h,
        write_1h,
        float(usage, "cache_read_input_tokens"),
        float(usage, "output_tokens"),
    );
    (session_weight > 0.0 && turn_weight <= session_weight)
        .then(|| total * turn_weight / session_weight)
}

fn claude_error_text(reply: &Value) -> String {
    if let Some(text) = reply
        .get("result")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return text.to_string();
    }
    if let Some(text) = reply
        .get("error")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return text.to_string();
    }
    if let Some(errors) = reply.get("errors").and_then(Value::as_array) {
        let joined: Vec<&str> = errors.iter().filter_map(Value::as_str).collect();
        if !joined.is_empty() {
            return joined.join("; ");
        }
    }
    reply
        .get("api_error")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// Maps Claude's JSON reply onto the common shape, classifying max-output-token
/// truncation and quota/rate-limit errors explicitly.
pub(super) fn parse_claude_reply(reply: &Value) -> ModelReply {
    let usage = reply.get("usage").map(usage_of).unwrap_or_default();
    let raw_result = reply.get("result").and_then(Value::as_str).unwrap_or("");
    let is_error_flag = reply
        .get("is_error")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let stop_reason = reply
        .get("stop_reason")
        .and_then(Value::as_str)
        .unwrap_or("");
    let subtype = reply.get("subtype").and_then(Value::as_str).unwrap_or("");
    let structured_truncated = stop_reason == "max_tokens" || subtype == "error_max_tokens";

    let (is_error, error_kind, result, session) = if structured_truncated {
        let detail = if raw_result.trim().is_empty() {
            "response truncated at max output tokens".to_string()
        } else {
            raw_result.to_string()
        };
        (true, CallErrorKind::MaxOutputTokens, detail, None)
    } else if is_error_flag {
        let api_status = reply.get("api_error_status").and_then(Value::as_u64);
        let api_type = reply
            .get("api_error_type")
            .and_then(Value::as_str)
            .unwrap_or("");
        let api_err = reply.get("api_error").and_then(Value::as_str).unwrap_or("");
        let detail = claude_error_text(reply);
        let err_lower = format!("{detail} {api_type} {api_err}").to_ascii_lowercase();
        let is_truncated =
            err_lower.contains("max output tokens") || err_lower.contains("output token limit");
        if is_truncated {
            let msg = if detail.trim().is_empty() {
                "response truncated at max output tokens".to_string()
            } else {
                detail
            };
            (true, CallErrorKind::MaxOutputTokens, msg, None)
        } else {
            let is_quota = api_status == Some(429)
                || api_type == "rate_limit_error"
                || api_err == "usage_limit_reached"
                || err_lower.contains("5-hour limit")
                || err_lower.contains("rate limit")
                || err_lower.contains("quota reached");
            let kind = if is_quota {
                CallErrorKind::QuotaExceeded
            } else {
                CallErrorKind::Transient
            };
            (
                true,
                kind,
                detail,
                reply
                    .get("session_id")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            )
        }
    } else {
        (
            false,
            CallErrorKind::None,
            raw_result.to_string(),
            reply
                .get("session_id")
                .and_then(Value::as_str)
                .map(str::to_string),
        )
    };

    ModelReply {
        result,
        is_error,
        error_kind,
        session,
        cost: match turn_cost_usd(reply) {
            Some(cost) => format!("{cost:.6}"),
            None => reply
                .get("total_cost_usd")
                .map(|value| match value {
                    Value::String(text) => text.clone(),
                    Value::Number(number) => number.to_string(),
                    _ => String::new(),
                })
                .unwrap_or_default(),
        },
        usage,
        ..ModelReply::default()
    }
}
