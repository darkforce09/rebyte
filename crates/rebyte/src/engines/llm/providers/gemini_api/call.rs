//! Async Gemini REST request loop with quota pacing, key rotation, and thinking-config fallback.

use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use rebyte_core::config::gemini_api_keys;

use super::super::shared::{
    CallErrorKind, CallRequest, History, ModelReply, cost_text, fresh_session_id,
    https_post_json_with_timeout, lock, stop_requested_for,
};
use super::models::{GEMINI_API_BASE, expand_gemini_models, split_gemini_model};
use super::quota_pool::{
    GeminiAcquire, current_epoch_secs, gemini_quota, gemini_quota_notify, persist_quota_entries,
};
use super::reply::{GeminiApiError, parse_gemini_response};
use super::request::request_body;
use crate::engines::llm::catalog::SessionMode;

/// Turns of recent `gemini-api` conversations.
pub(super) static HISTORY: LazyLock<Mutex<History>> = LazyLock::new(Mutex::default);

fn record_quota_error_and_persist(lease: &super::quota_pool::GeminiLease, error: &GeminiApiError) {
    let now_epoch = current_epoch_secs();
    let active = {
        let mut quota = gemini_quota().lock().unwrap_or_else(|err| err.into_inner());
        let changed = quota.record_error(lease, error, Instant::now(), now_epoch);
        changed.then(|| quota.active_entries(now_epoch))
    };
    if let Some(entries) = active {
        persist_quota_entries(entries, now_epoch);
    }
}

/// `generateContent` endpoint of `model` (its `:effort` suffix is dropped).
pub(super) fn gemini_url(model: &str) -> String {
    let (base_model, _) = split_gemini_model(model);
    format!("{GEMINI_API_BASE}/{base_model}:generateContent")
}

/// HTTPS headers of a Gemini call authenticated with `key`.
pub(super) fn gemini_headers(key: &str) -> [(&'static str, &str); 2] {
    [
        ("content-type", "application/json"),
        ("x-goog-api-key", key),
    ]
}

/// Sends `input` to the first model of its chain with quota left, rotating keys and models and
/// pacing against free-tier limits.
pub(super) async fn call_gemini_api(input: &CallRequest, out: &Path) -> ModelReply {
    let prompt = input.user.as_str();
    let session = input.session.as_deref();
    let mode = input.mode;
    let system = input.system;
    let profile = &input.profile;
    let max_messages = match profile.session {
        SessionMode::History { turns } => turns,
        SessionMode::None | SessionMode::Resume => None,
    };
    let group = input.model.quota_group();
    let keys = gemini_api_keys();
    if keys.is_empty() {
        return ModelReply {
            result: "gemini-api needs GEMINI_API_KEY, GOOGLE_API_KEY, or secrets.gemini_api_keys in .rebyte/config/config.json"
                .to_string(),
            is_error: true,
            error_kind: CallErrorKind::Fatal,
            session: session.map(str::to_string),
            ..ModelReply::default()
        };
    }
    let candidates = expand_gemini_models(&input.backend_model());
    let system_len = system.len();
    let sid = session.map(str::to_string).unwrap_or_else(fresh_session_id);
    let history = if session.is_some() {
        lock(&HISTORY).get(&sid)
    } else {
        Vec::new()
    };
    let hist_len: usize = history.iter().map(|m| m.content.len()).sum();
    let est_tokens = ((prompt.len() + hist_len + system_len) as u64 / 4).max(200) + 450;
    let is_stopped = || stop_requested_for(Some(&group));
    let mut last_error = String::new();
    let max_http_attempts = (candidates.len() * keys.len() * 2).max(6);
    let mut http_attempts = 0usize;
    let mut total_paced = Duration::ZERO;
    let max_pacing_wait = Duration::from_secs(profile.max_pacing_wait_secs);

    while http_attempts < max_http_attempts {
        if is_stopped() {
            return ModelReply {
                result: "stopped before model call".to_string(),
                is_error: true,
                error_kind: CallErrorKind::TimedOut,
                session: Some(sid),
                ..ModelReply::default()
            };
        }
        let now = Instant::now();
        let now_epoch = current_epoch_secs();
        // Register Notify waiter BEFORE acquiring the quota lock so no wakeups can be missed.
        let mut notified = Box::pin(gemini_quota_notify().notified());
        notified.as_mut().enable();
        let acquired = {
            let mut quota = gemini_quota()
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            quota.acquire(&candidates, keys.len(), est_tokens, now, now_epoch)
        };
        let lease = match acquired {
            GeminiAcquire::Ready(lease) => {
                drop(notified);
                lease
            }
            GeminiAcquire::Wait(wait) => {
                if total_paced >= max_pacing_wait {
                    last_error = format!(
                        "Gemini pacing wait exceeded {}s (last error: {})",
                        max_pacing_wait.as_secs(),
                        last_error
                    );
                    break;
                }
                let remaining_pace = max_pacing_wait.saturating_sub(total_paced);
                let wait = wait.min(Duration::from_secs(65)).min(remaining_pace);
                rebyte_core::job_context::emit_debug(format!(
                    "gemini-api: pacing {:.1}s for the rate limit ({group})",
                    wait.as_secs_f64()
                ));
                let wait_started = Instant::now();
                let until = wait_started + wait;
                while Instant::now() < until {
                    if is_stopped() {
                        return ModelReply {
                            result: "stopped while pacing for Gemini rate limit".to_string(),
                            is_error: true,
                            error_kind: CallErrorKind::TimedOut,
                            session: Some(sid),
                            ..ModelReply::default()
                        };
                    }
                    let slice = until
                        .saturating_duration_since(Instant::now())
                        .min(Duration::from_millis(500));
                    let woke = tokio::select! {
                        biased;
                        () = &mut notified => true,
                        () = tokio::time::sleep(slice) => false,
                    };
                    if woke {
                        break;
                    }
                }
                total_paced += wait_started.elapsed();
                continue;
            }
            GeminiAcquire::AllExhausted => {
                let detail = if last_error.is_empty() {
                    "all Gemini API models in the pool have exhausted their daily quota".to_string()
                } else {
                    format!(
                        "all Gemini API models in the pool are exhausted (last error: {last_error})"
                    )
                };
                return ModelReply {
                    result: detail,
                    is_error: true,
                    error_kind: CallErrorKind::QuotaExceeded,
                    session: Some(sid),
                    ..ModelReply::default()
                };
            }
        };
        http_attempts += 1;

        let (base_model, _) = split_gemini_model(&lease.model);
        let url = gemini_url(&lease.model);
        let body = request_body(&lease.model, system, &history, prompt, mode);
        let api_key = &keys[lease.key_index];
        let mut raw = match https_post_json_with_timeout(
            &url,
            &gemini_headers(api_key),
            &body,
            profile.timeout_secs,
        )
        .await
        {
            Ok(raw) => raw,
            Err(transport_err) => {
                last_error = transport_err.clone();
                record_quota_error_and_persist(
                    &lease,
                    &GeminiApiError::RateLimited {
                        retry_after: Duration::from_secs(10),
                        detail: transport_err,
                    },
                );
                continue;
            }
        };
        let mut parsed = parse_gemini_response(&raw);
        // If a model rejects `thinkingConfig` with HTTP 400 mentioning `thinking`, retry once without it.
        if body.get("generationConfig").is_some()
            && matches!(
                &parsed,
                Err(GeminiApiError::Fatal(detail)) if detail.to_ascii_lowercase().contains("thinking")
            )
        {
            let plain_body = request_body(base_model, system, &history, prompt, mode);
            match https_post_json_with_timeout(
                &url,
                &gemini_headers(api_key),
                &plain_body,
                profile.timeout_secs,
            )
            .await
            {
                Ok(retried) => {
                    raw = retried;
                    parsed = parse_gemini_response(&raw);
                }
                Err(transport_err) => {
                    last_error = transport_err.clone();
                    record_quota_error_and_persist(
                        &lease,
                        &GeminiApiError::RateLimited {
                            retry_after: Duration::from_secs(10),
                            detail: transport_err,
                        },
                    );
                    continue;
                }
            }
        }
        let _ = std::fs::write(out, &raw);
        match parsed {
            Ok((text, usage)) => {
                {
                    let mut quota = gemini_quota()
                        .lock()
                        .unwrap_or_else(|error| error.into_inner());
                    quota.record_success(&lease, &usage);
                }
                lock(&HISTORY).push(
                    &sid,
                    prompt.to_string(),
                    "model",
                    text.clone(),
                    max_messages,
                );
                return ModelReply {
                    result: text,
                    session: Some(sid),
                    cost: cost_text(profile.price, &usage, None),
                    usage,
                    model: Some(lease.model),
                    ..ModelReply::default()
                };
            }
            Err(GeminiApiError::MaxOutputTokens { detail, usage }) => {
                {
                    let mut quota = gemini_quota()
                        .lock()
                        .unwrap_or_else(|error| error.into_inner());
                    quota.record_success(&lease, &usage);
                }
                lock(&HISTORY).drop_session(&sid);
                return ModelReply {
                    result: detail,
                    is_error: true,
                    error_kind: CallErrorKind::MaxOutputTokens,
                    session: None,
                    usage,
                    model: Some(lease.model),
                    ..ModelReply::default()
                };
            }
            Err(GeminiApiError::Fatal(detail)) => {
                let err = GeminiApiError::Fatal(detail.clone());
                record_quota_error_and_persist(&lease, &err);
                return ModelReply {
                    result: detail,
                    is_error: true,
                    error_kind: CallErrorKind::Fatal,
                    session: Some(sid),
                    model: Some(lease.model),
                    ..ModelReply::default()
                };
            }
            Err(api_err) => {
                last_error = format!("{}: {}", lease.model, api_err.message());
                record_quota_error_and_persist(&lease, &api_err);
            }
        }
    }

    ModelReply {
        result: if last_error.is_empty() {
            "gemini-api rotation exhausted without a valid reply".to_string()
        } else {
            last_error
        },
        is_error: true,
        error_kind: CallErrorKind::Transient,
        session: Some(sid),
        ..ModelReply::default()
    }
}
