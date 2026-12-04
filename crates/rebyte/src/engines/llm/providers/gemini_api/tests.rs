//! Unit tests for the `gemini-api` provider: key discovery, request bodies, response parsing,
//! and quota rotation, pacing and persistence.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::models::{expand_gemini_models, split_gemini_model};
use super::quota_pool::{
    GeminiAcquire, GeminiQuota, parse_legacy_quota_json, persist_quota_entries_in,
};
use super::reply::{GeminiApiError, parse_gemini_response};
use super::request::request_body;
use crate::engines::llm::prompts::{AGENT_SYSTEM, SYSTEM};
use crate::engines::llm::providers::{ApiMessage, PromptMode, Usage};
use rebyte_core::config::gemini_api_keys_from;

#[test]
fn gemini_api_keys_load_from_env_and_file_skipping_comments() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("keys.txt");
    std::fs::write(
        &file,
        "# primary keys\nkey-file-1\n\nkey-env-1\nkey-file-2\n",
    )
    .unwrap();
    let keys = gemini_api_keys_from(Some("key-env-1, key-env-2"), Some("ignored"), Some(&file));
    assert_eq!(
        keys,
        vec![
            "key-env-1".to_string(),
            "key-env-2".to_string(),
            "key-file-1".to_string(),
            "key-file-2".to_string()
        ]
    );
    let fallback = gemini_api_keys_from(None, Some("google-key"), None);
    assert_eq!(fallback, vec!["google-key".to_string()]);
}

#[test]
fn gemini_request_adapts_for_gemma_vs_gemini_models() {
    let gemma = request_body(
        "gemma-4-31b-it",
        SYSTEM,
        &[],
        "write FUN_140001000",
        PromptMode::CodeBlocksOnly,
    );
    assert!(gemma.get("systemInstruction").is_none());
    assert!(gemma.get("generationConfig").is_none());
    let user_text = gemma["contents"][0]["parts"][0]["text"].as_str().unwrap();
    assert!(user_text.starts_with(SYSTEM));
    assert!(user_text.ends_with("write FUN_140001000"));

    let gemini = request_body(
        "gemini-3.8-flash:low",
        SYSTEM,
        &[],
        "write header",
        PromptMode::CodeBlocksOnly,
    );
    assert_eq!(
        gemini["systemInstruction"]["parts"][0]["text"],
        Value::String(SYSTEM.to_string())
    );
    assert_eq!(
        gemini["contents"][0]["parts"][0]["text"],
        Value::String("write header".to_string())
    );
    assert_eq!(
        gemini["generationConfig"]["thinkingConfig"]["thinkingLevel"],
        Value::String("LOW".to_string())
    );
}

#[test]
fn gemini_response_parses_generate_content_and_classifies_quota_errors() {
    let ok_raw = json!({
        "candidates": [{
            "content": {
                "role": "model",
                "parts": [
                    {"text": "thinking...", "thought": true},
                    {"text": "```cpp\n// UNIT\nint f() { return 1; }\n```"}
                ]
            }
        }],
        "usageMetadata": {
            "promptTokenCount": 1800,
            "candidatesTokenCount": 120,
            "thoughtsTokenCount": 80,
            "cachedContentTokenCount": 400
        }
    })
    .to_string();
    let (text, usage) = parse_gemini_response(&ok_raw).unwrap();
    assert_eq!(text, "```cpp\n// UNIT\nint f() { return 1; }\n```");
    assert_eq!(
        usage,
        Usage {
            input: 1800,
            output: 200,
            cache_read: 400,
            cache_write: 0
        }
    );

    let rpd_err = json!({
        "error": {
            "code": 429,
            "status": "RESOURCE_EXHAUSTED",
            "message": "Quota exceeded",
            "details": [{
                "@type": "type.googleapis.com/google.rpc.QuotaFailure",
                "violations": [{
                    "quotaId": "GenerateRequestsPerDayPerProjectPerModel-FreeTier"
                }]
            }]
        }
    })
    .to_string();
    assert!(matches!(
        parse_gemini_response(&rpd_err),
        Err(GeminiApiError::DailyQuotaExhausted(_))
    ));

    let rpm_err = json!({
        "error": {
            "code": 429,
            "status": "RESOURCE_EXHAUSTED",
            "message": "Rate limit reached",
            "details": [{
                "@type": "type.googleapis.com/google.rpc.RetryInfo",
                "retryDelay": "18s"
            }]
        }
    })
    .to_string();
    assert_eq!(
        parse_gemini_response(&rpm_err),
        Err(GeminiApiError::RateLimited {
            retry_after: Duration::from_secs(18),
            detail: "Rate limit reached".to_string()
        })
    );

    let not_found = json!({
        "error": {
            "code": 404,
            "status": "NOT_FOUND",
            "message": "models/gemini-4-hydrogen is not found"
        }
    })
    .to_string();
    assert!(matches!(
        parse_gemini_response(&not_found),
        Err(GeminiApiError::ModelUnavailable(_))
    ));
}

#[test]
fn gemini_quota_load_balances_gemma_pair_and_spills_over_on_tpm_and_rpd() {
    let mut quota = GeminiQuota::new();
    let now = Instant::now();
    let epoch = 1_700_000_000;
    let step1 = expand_gemini_models("tier-l1");
    assert_eq!(
        step1,
        vec![
            "gemini-3.5-flash-lite:low",
            "gemini-3.1-flash-lite",
            "gemma-4-31b-it",
            "gemma-4-26b-a4b-it",
        ]
    );

    // Call 1 takes gemini-3.5-flash-lite:low (3,000 est tokens).
    let GeminiAcquire::Ready(lease1) = quota.acquire(&step1, 1, 3_000, now, epoch) else {
        panic!("expected ready lease1");
    };
    assert_eq!(lease1.model, "gemini-3.5-flash-lite:low");

    // Call 2 concurrently takes gemini-3.1-flash-lite because 3.5-flash-lite now has higher 60s TPM utilization.
    let GeminiAcquire::Ready(lease2) = quota.acquire(&step1, 1, 3_000, now, epoch) else {
        panic!("expected ready lease2");
    };
    assert_eq!(lease2.model, "gemini-3.1-flash-lite");

    // Exhaust both Flash-Lite models and verify spillover to gemma-4-31b-it.
    quota.record_error(
        &lease1,
        &GeminiApiError::DailyQuotaExhausted("500 RPD".to_string()),
        now,
        epoch,
    );
    quota.record_error(
        &lease2,
        &GeminiApiError::DailyQuotaExhausted("500 RPD".to_string()),
        now,
        epoch,
    );
    let GeminiAcquire::Ready(lease3) = quota.acquire(&step1, 1, 3_000, now, epoch) else {
        panic!("expected spillover to gemma-4-31b-it");
    };
    assert_eq!(lease3.model, "gemma-4-31b-it");

    // In peer group 1 (step-2 chain), models are tried in strict order and rotate down on RPD exhaustion.
    let step2 = expand_gemini_models("gemini-4-hydrogen,gemini-3.8-flash,gemma-4-31b-it");
    let GeminiAcquire::Ready(top1) = quota.acquire(&step2, 1, 3_000, now, epoch) else {
        panic!("expected gemini-4-hydrogen");
    };
    assert_eq!(top1.model, "gemini-4-hydrogen");
    assert!(quota.record_error(
        &top1,
        &GeminiApiError::DailyQuotaExhausted("20 RPD limit".to_string()),
        now,
        epoch
    ));
    let GeminiAcquire::Ready(top2) = quota.acquire(&step2, 1, 3_000, now, epoch) else {
        panic!("expected rotation to gemini-3.8-flash");
    };
    assert_eq!(top2.model, "gemini-3.8-flash");
}

#[test]
fn gemini_response_classifies_finish_reason_max_tokens() {
    let raw = json!({
        "candidates": [{
            "finishReason": "MAX_TOKENS",
            "content": {"role": "model", "parts": [{"text": "partial"}]}
        }],
        "usageMetadata": {"promptTokenCount": 500, "candidatesTokenCount": 65532}
    })
    .to_string();
    match parse_gemini_response(&raw) {
        Err(GeminiApiError::MaxOutputTokens { detail, usage }) => {
            assert!(detail.contains("MAX_TOKENS"));
            assert_eq!(usage.input, 500);
            assert_eq!(usage.output, 65532);
        }
        other => panic!("expected MaxOutputTokens with usage, got {other:?}"),
    }
}

#[test]
fn gemini_multi_turn_request_replays_history() {
    let history = vec![
        ApiMessage {
            role: "user".to_string(),
            content: "Write FUN_140001000".to_string(),
        },
        ApiMessage {
            role: "assistant".to_string(),
            content: "```cpp\n// UNIT\nint FUN_140001000() { return 0; }\n```".to_string(),
        },
    ];
    let body = request_body(
        "gemini-3.8-flash:low",
        SYSTEM,
        &history,
        "Try 2: return 1 instead",
        PromptMode::CodeBlocksOnly,
    );
    let contents = body["contents"].as_array().expect("contents array");
    assert_eq!(contents.len(), 3);
    assert_eq!(contents[0]["role"], "user");
    assert_eq!(contents[1]["role"], "model");
    assert_eq!(contents[2]["role"], "user");
    assert_eq!(contents[2]["parts"][0]["text"], "Try 2: return 1 instead");
}

#[test]
fn gemini_requests_honor_agent_tool_loop_mode() {
    let gemini_body = request_body(
        "gemini-3.8-flash:medium",
        AGENT_SYSTEM,
        &[],
        "inspect callee",
        PromptMode::AgentToolLoop,
    );
    assert_eq!(
        gemini_body["systemInstruction"]["parts"][0]["text"],
        Value::String(AGENT_SYSTEM.to_string())
    );
    assert_eq!(
        gemini_body["generationConfig"]["thinkingConfig"]["thinkingLevel"],
        Value::String("MEDIUM".to_string())
    );

    let gemma_body = request_body(
        "gemma-4-31b-it",
        AGENT_SYSTEM,
        &[],
        "inspect callee",
        PromptMode::AgentToolLoop,
    );
    let user_text = gemma_body["contents"][0]["parts"][0]["text"]
        .as_str()
        .unwrap();
    assert!(user_text.starts_with(AGENT_SYSTEM));
    assert!(user_text.contains("```tool"));
    assert!(user_text.contains("```cpp"));
    assert!(user_text.ends_with("inspect callee"));
}

#[test]
fn split_gemini_model_is_zero_alloc_and_preserves_effort_slice() {
    assert_eq!(
        split_gemini_model("gemini-3.8-flash:low"),
        ("gemini-3.8-flash", Some("low"))
    );
    assert_eq!(
        split_gemini_model("gemma-4-31b-it"),
        ("gemma-4-31b-it", None)
    );
    assert_eq!(
        split_gemini_model("gemini-3.8-flash:"),
        ("gemini-3.8-flash", None)
    );
}

#[test]
fn gemini_quota_resets_daily_calls_at_utc_midnight_and_clears_expired_exhaustion() {
    let mut quota = GeminiQuota::new();
    let models = vec!["gemini-3.8-flash".to_string()]; // 20 RPD, 5 RPM
    let base_now = Instant::now();
    let day1_epoch = 1_700_000_000u64; // UTC day 19675

    // Issue 20 successful calls spaced 65s apart so RPM never blocks, exhausting 20 RPD.
    for i in 0..20u64 {
        let now = base_now + Duration::from_secs(i * 65);
        let GeminiAcquire::Ready(lease) = quota.acquire(&models, 1, 500, now, day1_epoch) else {
            panic!("expected ready lease on call {i}");
        };
        quota.record_success(
            &lease,
            &Usage {
                input: 400,
                output: 100,
                ..Usage::default()
            },
        );
    }

    // Still same UTC day -> daily quota exhausted.
    let later_same_day = base_now + Duration::from_secs(25 * 65);
    assert_eq!(
        quota.acquire(&models, 1, 500, later_same_day, day1_epoch + 60),
        GeminiAcquire::AllExhausted
    );

    // Cross UTC midnight -> daily_calls resets to 0 and slot becomes ready again.
    let next_day_epoch = ((day1_epoch / 86_400) + 1) * 86_400;
    let GeminiAcquire::Ready(fresh_lease) =
        quota.acquire(&models, 1, 500, later_same_day, next_day_epoch)
    else {
        panic!("expected daily_calls reset after UTC midnight");
    };

    // Exhaust via 429 daily error (6h lockout) and verify expiry clears exhaustion.
    assert!(quota.record_error(
        &fresh_lease,
        &GeminiApiError::DailyQuotaExhausted("daily cap".to_string()),
        later_same_day,
        next_day_epoch,
    ));
    assert_eq!(
        quota.acquire(&models, 1, 500, later_same_day, next_day_epoch + 3600),
        GeminiAcquire::AllExhausted
    );
    assert!(matches!(
        quota.acquire(&models, 1, 500, later_same_day, next_day_epoch + 6 * 3600),
        GeminiAcquire::Ready(_)
    ));
}

#[test]
fn gemini_quota_persists_active_entries_in_sqlite_and_parses_legacy_json() {
    let parsed = parse_legacy_quota_json(
        r#"{"0:gemini-3.8-flash": 1700010000, "1:gemma-4-31b-it": 1700000100, "bad": 99}"#,
    );
    assert_eq!(
        parsed,
        vec![
            (0, "gemini-3.8-flash".to_string(), 1_700_010_000),
            (1, "gemma-4-31b-it".to_string(), 1_700_000_100),
        ]
    );

    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("rebyte.db");
    let stored = persist_quota_entries_in(&db_path, &parsed, 1_700_005_000).unwrap();
    assert_eq!(stored, 1);

    let db = rebyte_storage::Database::open_ro(&db_path).unwrap();
    let active = db.gemini_quota().load_active(1_700_005_000).unwrap();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].key_index, 0);
    assert_eq!(active[0].model, "gemini-3.8-flash");
    assert_eq!(active[0].exhausted_until_epoch, 1_700_010_000);
}
