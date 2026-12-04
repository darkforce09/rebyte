//! Parses a Muse Messages API response into its text, token usage and stop reason.

use serde_json::Value;

use super::super::shared::Usage;

/// Text, usage and stop reason of a Messages API response, or the error it carries.
pub(super) fn parse_response(raw: &str) -> Result<(String, Usage, String), String> {
    let reply: Value = serde_json::from_str(raw).map_err(|_| {
        format!(
            "not a Messages response: {}",
            raw.chars().take(800).collect::<String>()
        )
    })?;
    if reply.get("type").and_then(Value::as_str) == Some("error") || reply.get("error").is_some() {
        let detail = reply
            .get("error")
            .and_then(|error| error.get("message").and_then(Value::as_str))
            .unwrap_or("the API returned an error");
        return Err(detail.chars().take(800).collect());
    }
    let mut text = String::new();
    if let Some(blocks) = reply.get("content").and_then(Value::as_array) {
        for block in blocks {
            if block.get("type").and_then(Value::as_str) == Some("text")
                && let Some(part) = block.get("text").and_then(Value::as_str)
            {
                text.push_str(part);
            }
        }
    }
    let usage_val = reply.get("usage");
    let number = |key: &str| {
        usage_val
            .and_then(|u| u.get(key))
            .and_then(Value::as_u64)
            .unwrap_or(0)
    };
    let stop_reason = reply
        .get("stop_reason")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Ok((
        text,
        Usage {
            input: number("input_tokens"),
            output: number("output_tokens"),
            cache_read: number("cache_read_input_tokens"),
            cache_write: number("cache_creation_input_tokens"),
        },
        stop_reason,
    ))
}
