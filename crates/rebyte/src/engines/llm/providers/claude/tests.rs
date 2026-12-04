//! Unit tests for the `claude` provider: argv, cache split, cache environment and reply parsing.

use serde_json::json;

use super::reply::parse_claude_reply;
use super::{command, split_model};
use crate::engines::llm::catalog::ModelRef;
use crate::engines::llm::prompts::SYSTEM;
use crate::engines::llm::providers::{
    CallErrorKind, CallRequest, PromptMode, Transport, Usage, prepare,
};

fn argv_of(request: &CallRequest) -> Vec<String> {
    match prepare(request).unwrap().transport {
        Transport::Subprocess { argv, .. } => argv,
        Transport::Https { .. } => panic!("claude runs a subprocess"),
    }
}

#[test]
fn claude_command_carries_system_prompt_or_resume() {
    let sonnet = ModelRef::parse("claude/sonnet").unwrap();
    let fresh = argv_of(&CallRequest::new(
        sonnet,
        PromptMode::CodeBlocksOnly,
        "no split markers",
        None,
    ));
    assert_eq!(fresh[..2], ["claude", "-p"]);
    for flag in [
        "--output-format",
        "json",
        "--tools",
        "--safe-mode",
        "--setting-sources",
        "--strict-mcp-config",
        "--disable-slash-commands",
        "--system-prompt",
    ] {
        assert!(fresh.contains(&flag.to_string()), "{flag}");
    }
    let ss_idx = fresh.iter().position(|f| f == "--setting-sources").unwrap();
    assert_eq!(fresh[ss_idx + 1], "");
    assert!(fresh.contains(&SYSTEM.to_string()));

    let custom_sys = command("sonnet:low", None, "STATIC SYSTEM PREFIX");
    assert!(custom_sys.contains(&"--effort".to_string()));
    assert!(custom_sys.contains(&"low".to_string()));
    assert!(custom_sys.contains(&"STATIC SYSTEM PREFIX".to_string()));

    let resumed = argv_of(&CallRequest::new(
        sonnet,
        PromptMode::CodeBlocksOnly,
        "feedback",
        Some("sess-1"),
    ));
    assert!(resumed.contains(&"--resume".to_string()));
    assert!(resumed.contains(&"sess-1".to_string()));
    assert!(!resumed.contains(&SYSTEM.to_string()));
    assert!(!resumed.contains(&"--system-prompt".to_string()));
}

#[test]
fn claude_requests_five_minute_cache_from_the_profile() {
    let request = CallRequest::new(
        ModelRef::parse("claude/opus:high").unwrap(),
        PromptMode::CodeBlocksOnly,
        "page",
        None,
    );
    let Transport::Subprocess { env, .. } = prepare(&request).unwrap().transport else {
        panic!("claude runs a subprocess");
    };
    assert_eq!(
        env,
        [("FORCE_PROMPT_CACHING_5M".to_string(), "1".to_string())]
    );
}

#[test]
fn claude_reply_maps_usage_and_cost() {
    let reply = json!({
        "result": "code",
        "is_error": false,
        "session_id": "s1",
        "total_cost_usd": 0.012,
        "usage": {"input_tokens": 10, "output_tokens": 20, "cache_read_input_tokens": 4, "cache_creation_input_tokens": 2},
    });
    let mapped = parse_claude_reply(&reply);
    assert_eq!(mapped.result, "code");
    assert!(!mapped.is_error);
    assert_eq!(mapped.session.as_deref(), Some("s1"));
    assert_eq!(mapped.cost, "0.012");
    assert_eq!(
        mapped.usage,
        Usage {
            input: 10,
            output: 20,
            cache_read: 4,
            cache_write: 2
        }
    );
}

#[test]
fn claude_resumed_reply_costs_only_its_own_turn() {
    // Second turn of a session: the totals cover both turns, `usage` only this one.
    let reply = json!({
        "result": "code",
        "is_error": false,
        "session_id": "s1",
        "total_cost_usd": 0.06,
        "usage": {"input_tokens": 0, "output_tokens": 1000, "cache_read_input_tokens": 10000, "cache_creation_input_tokens": 4000},
        "modelUsage": {"claude-sonnet-5-5": {
            "inputTokens": 0, "outputTokens": 2000, "cacheReadInputTokens": 10000,
            "cacheCreationInputTokens": 12000, "cacheCreationEphemeral1hInputTokens": 0,
        }},
    });
    // Turn weight 5000 + 1000 + 5000 = 11000 of the session's 10000 + 1000 + 15000 = 26000.
    let cost: f64 = parse_claude_reply(&reply)
        .cost
        .parse()
        .expect("numeric cost");
    assert!(
        (cost - 0.06 * 11000.0 / 26000.0).abs() < 1e-6,
        "cost {cost}"
    );
}

#[test]
fn claude_reply_classifies_max_tokens_and_quota_and_splits_effort() {
    assert_eq!(split_model("sonnet:low"), ("sonnet", Some("low")));
    assert_eq!(split_model("opus"), ("opus", None));

    let trunc = parse_claude_reply(&json!({
        "is_error": false,
        "stop_reason": "max_tokens",
        "result": "partial...",
        "session_id": "s1",
        "usage": {"input_tokens": 100, "output_tokens": 65532}
    }));
    assert!(trunc.is_error);
    assert_eq!(trunc.error_kind, CallErrorKind::MaxOutputTokens);
    assert_eq!(trunc.session, None);

    let quota = parse_claude_reply(&json!({
        "is_error": true,
        "api_error_status": 429,
        "api_error": "usage_limit_reached",
        "result": "You have hit your 5-hour limit",
        "usage": {"input_tokens": 0, "output_tokens": 0}
    }));
    assert!(quota.is_error);
    assert_eq!(quota.error_kind, CallErrorKind::QuotaExceeded);
}

#[test]
fn claude_non_error_reply_discussing_limits_is_not_misclassified() {
    let reply = parse_claude_reply(&json!({
        "is_error": false,
        "stop_reason": "end_turn",
        "result": "// Note: avoid hitting max output tokens or output token limit or 5-hour limit / rate limit\nint FUN_140001000() { return 1; }",
        "session_id": "s-ok",
        "usage": {"input_tokens": 50, "output_tokens": 25}
    }));
    assert!(!reply.is_error);
    assert_eq!(reply.error_kind, CallErrorKind::None);
    assert_eq!(reply.session.as_deref(), Some("s-ok"));

    let err_trunc = parse_claude_reply(&json!({
        "is_error": true,
        "result": "API failed: exceeded output token limit",
        "session_id": "s-err",
        "usage": {"input_tokens": 50, "output_tokens": 16384}
    }));
    assert!(err_trunc.is_error);
    assert_eq!(err_trunc.error_kind, CallErrorKind::MaxOutputTokens);
    assert_eq!(err_trunc.session, None);
}
