//! Deterministic file-backed test double for offline harness runs (`REBYTE_FAKE_CALLS`).

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use super::reply::{CallErrorKind, ModelReply};

/// Converts one canned reply line into a [`ModelReply`] (`TRUNCATED:`, `ERROR:`, or plain text).
pub(in crate::engines::llm::providers) fn fake_reply(
    line: &str,
    session: Option<&str>,
) -> ModelReply {
    if let Some(detail) = line.strip_prefix("TRUNCATED:") {
        return ModelReply {
            result: detail.trim().to_string(),
            is_error: true,
            error_kind: CallErrorKind::MaxOutputTokens,
            session: None,
            ..ModelReply::default()
        };
    }
    if let Some(detail) = line.strip_prefix("ERROR:") {
        return ModelReply {
            result: detail.trim().to_string(),
            is_error: true,
            error_kind: CallErrorKind::Transient,
            session: session.map(str::to_string),
            ..ModelReply::default()
        };
    }
    ModelReply {
        result: line.to_string(),
        session: Some(session.unwrap_or("fake-session").to_string()),
        ..ModelReply::default()
    }
}

type FakeCallsCache = Option<(String, VecDeque<String>)>;

static FAKE_CALLS: OnceLock<Mutex<FakeCallsCache>> = OnceLock::new();

/// Decodes one canned reply line: JSON-encoded string, or bare text when not valid JSON.
pub(in crate::engines::llm::providers) fn decode_fake_line(line: &str) -> String {
    serde_json::from_str::<String>(line.trim()).unwrap_or_else(|_| line.to_string())
}

/// Pops one canned reply when `REBYTE_FAKE_CALLS` names a reply file; fails fatally once exhausted.
pub(in crate::engines::llm::providers) fn pop_fake_call(
    out: &Path,
    session: Option<&str>,
) -> Option<ModelReply> {
    let path = rebyte_core::config::env().fake_calls?;
    let cache = FAKE_CALLS.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().unwrap_or_else(|error| error.into_inner());
    let needs_reload = guard
        .as_ref()
        .is_none_or(|(cached_path, _)| cached_path != &path);
    if needs_reload {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let queue: VecDeque<String> = text.lines().map(decode_fake_line).collect();
        *guard = Some((path, queue));
    }
    let queue = &mut guard.as_mut().expect("fake calls initialized").1;
    match queue.pop_front() {
        Some(line) => {
            let _ = std::fs::write(out, &line);
            Some(fake_reply(&line, session))
        }
        None => Some(ModelReply {
            result: "fake caller exhausted: no canned replies left".to_string(),
            is_error: true,
            error_kind: CallErrorKind::Fatal,
            session: session.map(str::to_string),
            ..ModelReply::default()
        }),
    }
}
