//! Sums the newline-delimited JSON events of one `muse exec --json` run into its reply text,
//! terminal state, failed-call count, usage and session id.

use serde_json::Value;

use super::super::shared::Usage;

/// Aggregated JSONL events from one `muse exec --json` invocation.
#[derive(Debug, Default)]
pub(super) struct MuseEvents {
    pub text: String,
    pub terminal: String,
    pub failed: u64,
    pub usage: Usage,
    pub session: String,
    pub seen_events: bool,
}

/// Parses newline-delimited JSON events emitted by `muse exec --json` into [`MuseEvents`].
pub(super) fn parse_muse_events(raw: &str, fallback_session: &str) -> MuseEvents {
    let mut events = MuseEvents {
        session: fallback_session.to_string(),
        ..MuseEvents::default()
    };
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if !event.is_object() {
            continue;
        }
        events.seen_events = true;
        if let Some(stream) = event.get("stream")
            && stream.get("kind").and_then(Value::as_str) == Some("session")
            && let Some(id) = stream.get("id").and_then(Value::as_str)
        {
            events.session = id.to_string();
        }
        let payload = event.get("payload");
        match event.get("payload_type").and_then(Value::as_str) {
            Some("run.usage") => {
                if let Some(payload) = payload {
                    events.failed += payload
                        .get("failed_calls")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    if let Some(models) = payload.get("models").and_then(Value::as_array) {
                        for entry in models {
                            events.usage.input += entry
                                .get("input_tokens")
                                .and_then(Value::as_u64)
                                .unwrap_or(0);
                            events.usage.output += entry
                                .get("output_tokens")
                                .and_then(Value::as_u64)
                                .unwrap_or(0);
                            events.usage.cache_read += entry
                                .get("cached_tokens")
                                .and_then(Value::as_u64)
                                .unwrap_or(0);
                        }
                    }
                }
            }
            Some(kind) if kind.starts_with("run.terminal.") => {
                events.terminal = payload
                    .and_then(|p| p.get("terminal"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                events.text = payload
                    .and_then(|p| p.get("text"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
            }
            _ => {}
        }
    }
    if !events.seen_events {
        events.terminal.clear();
    }
    events
}
