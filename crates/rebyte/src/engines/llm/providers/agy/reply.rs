//! Parses `agy` stream-json output and maps its result envelope onto [`ModelReply`], with
//! per-conversation usage turned into per-turn usage.

use std::path::Path;

use serde_json::Value;

use super::super::shared::{CallErrorKind, ModelReply, Usage};

/// Extracts the terminal `result` JSON object from either `stream-json` NDJSON
/// output (`{"event":"result","result":{...}}`) or a single `--output-format json`
/// envelope.
pub(super) fn parse_agy_stream_output(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Single JSON envelope (e.g. legacy `--output-format json` or unit tests).
    if let Ok(val) = serde_json::from_str::<Value>(trimmed)
        && val.is_object()
    {
        if val.get("event").and_then(Value::as_str) == Some("result")
            && let Some(inner) = val.get("result")
            && inner.is_object()
        {
            return Some(inner.clone());
        }
        return Some(val);
    }
    // NDJSON stream: scan for the last `{"event":"result","result":{...}}` line.
    let mut result_obj: Option<Value> = None;
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(val) = serde_json::from_str::<Value>(line)
            && val.get("event").and_then(Value::as_str) == Some("result")
            && let Some(inner) = val.get("result")
            && inner.is_object()
        {
            result_obj = Some(inner.clone());
        }
    }
    result_obj
}

fn is_truncation_error(error_msg: &str, finished_reason: &str) -> bool {
    let err_lower = error_msg.to_ascii_lowercase();
    let fin_lower = finished_reason.to_ascii_lowercase();
    err_lower.contains("output token limit")
        || err_lower.contains("exceeded the output token")
        || err_lower.contains("response was cut off")
        || err_lower.contains("max_tokens")
        || err_lower.contains("max output tokens")
        || matches!(fin_lower.as_str(), "max_tokens" | "length")
}

const CATALOG_HINT: &str = " (hint: agy could not load the live model catalog; \
if running under an auto-started rebyte daemon, restart `rebyte daemon` as a persistent daemon task)";

fn mentions_known_backend_model(error_msg: &str) -> bool {
    super::MODELS.iter().any(|model| {
        error_msg.contains(model.backend_id)
            || model
                .efforts
                .iter()
                .any(|(effort, _)| error_msg.contains(&format!("{}-{effort}", model.backend_id)))
    })
}

/// Appends an actionable daemon-lifecycle hint when `agy` rejects a valid catalog model
/// because it could not fetch the live model catalog (e.g., stale auto-started daemon env).
pub(super) fn decorate_agy_error(mut reply: ModelReply) -> ModelReply {
    if reply.is_error
        && !reply.result.contains("live model catalog")
        && reply
            .result
            .to_ascii_lowercase()
            .contains("is not recognized as a known model")
        && mentions_known_backend_model(&reply.result)
    {
        reply.result.push_str(CATALOG_HINT);
    }
    reply
}

fn is_quota_error(error_msg: &str) -> bool {
    let lower = error_msg.to_ascii_lowercase();
    lower.contains("quota reached")
        || lower.contains("individual quota")
        || lower.contains("rate limit")
        || lower.contains("resource_exhausted")
        || lower.contains("resets in ")
}

/// Maps Antigravity's JSON result envelope onto [`ModelReply`].
/// Usage is cumulative per conversation, so the previous totals are subtracted.
/// Explicitly surfaces `"error"` when `"response"` is empty or `status != "SUCCESS"`,
/// and classifies max-output-token cutoffs without masking them via `&& !has_code`.
pub(super) fn parse_agy_reply(
    reply: &Value,
    conversation: &str,
    cwd: &Path,
    prev: (u64, u64, u64, u64),
) -> ModelReply {
    let usage = reply.get("usage").cloned().unwrap_or(Value::Null);
    let number = |key: &str| usage.get(key).and_then(Value::as_u64).unwrap_or(0);
    let (cur_in, cur_out, cur_cache, cur_thinking) = (
        number("input_tokens"),
        number("output_tokens"),
        number("cache_read_tokens"),
        number("thinking_tokens"),
    );
    let response_text = reply
        .get("response")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            reply
                .get("result")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("")
        .to_string();
    let error_msg = reply
        .get("error")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let finished_reason = reply
        .get("finished_reason")
        .and_then(Value::as_str)
        .unwrap_or("");
    let status_ok = match reply.get("status") {
        None => true,
        Some(Value::String(status)) => status == "SUCCESS",
        Some(_) => false,
    };
    let explicit_error = reply
        .get("is_error")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || !status_ok;
    let truncated = is_truncation_error(&error_msg, finished_reason);
    let quota = is_quota_error(&error_msg);

    let new_conv = reply
        .get("conversation_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(conversation)
        .to_string();

    // Never clobber cumulative counters with 0 on a failed turn.
    let (next_in, next_out, next_cache, next_thinking) =
        if cur_in == 0 && cur_out == 0 && cur_cache == 0 && cur_thinking == 0 {
            prev
        } else {
            (
                cur_in.max(prev.0),
                cur_out.max(prev.1),
                cur_cache.max(prev.2),
                cur_thinking.max(prev.3),
            )
        };
    let delta_usage = Usage {
        input: cur_in.saturating_sub(prev.0),
        output: cur_out.saturating_sub(prev.1),
        cache_read: cur_cache.saturating_sub(prev.2),
        cache_write: 0,
    };
    let delta_thinking = cur_thinking.saturating_sub(prev.3);

    if truncated {
        let detail = if !error_msg.is_empty() {
            error_msg
        } else {
            "response truncated at max output tokens".to_string()
        };
        return ModelReply {
            result: detail,
            is_error: true,
            error_kind: CallErrorKind::MaxOutputTokens,
            // Never resume a truncated conversation; start fresh on retry/escalation.
            session: None,
            usage: delta_usage,
            thinking_tokens: delta_thinking,
            ..ModelReply::default()
        };
    }

    let has_code = crate::engines::llm::model_reply::blocks_of(&response_text)
        .1
        .is_some();
    let failed = explicit_error && (!has_code || !error_msg.is_empty());
    let (result_text, error_kind) = if failed {
        let detail = if !error_msg.is_empty() {
            error_msg
        } else if !response_text.trim().is_empty() {
            response_text
        } else {
            format!(
                "agy returned status={}",
                reply
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("ERROR")
            )
        };
        let kind = if quota {
            CallErrorKind::QuotaExceeded
        } else {
            CallErrorKind::Transient
        };
        (detail, kind)
    } else {
        (response_text, CallErrorKind::None)
    };

    let session_str = if new_conv.is_empty() {
        None
    } else {
        Some(format!(
            "{new_conv}|{}|{next_in},{next_out},{next_cache},{next_thinking}",
            cwd.display()
        ))
    };

    decorate_agy_error(ModelReply {
        result: result_text,
        is_error: failed,
        error_kind,
        session: session_str,
        usage: delta_usage,
        thinking_tokens: delta_thinking,
        ..ModelReply::default()
    })
}
