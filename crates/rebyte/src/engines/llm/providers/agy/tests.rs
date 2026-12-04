//! Unit tests for the `agy` provider: strict argv, first-turn text, session strings and reply
//! parsing.

use serde_json::{Value, json};

use super::reply::{decorate_agy_error, parse_agy_reply, parse_agy_stream_output};
use super::{command, session_parts};
use crate::engines::llm::catalog::ModelRef;
use crate::engines::llm::prompts::{AGY_AGENT_GUARD, AGY_CODE_BLOCKS_GUARD, SYSTEM};
use crate::engines::llm::providers::{
    CallErrorKind, CallRequest, ModelReply, PromptMode, Usage, prepare,
};

#[test]
fn agy_reply_subtracts_previous_usage() {
    let dir = tempfile::tempdir().unwrap();
    let reply = json!({
        "response": "```cpp\nint f() { return 1; }\n```",
        "conversation_id": "c9",
        "usage": {
            "input_tokens": 300,
            "output_tokens": 60,
            "cache_read_tokens": 50,
            "thinking_tokens": 2550
        },
    });
    let mapped = parse_agy_reply(&reply, "c8", dir.path(), (100, 10, 5, 2150));
    assert!(!mapped.is_error);
    let sess = mapped.session.expect("session");
    assert!(sess.starts_with("c9|"));
    assert_eq!(session_parts(Some(&sess)), ("c9", (300, 60, 50, 2550)));
    assert_eq!(mapped.thinking_tokens, 400);
    assert_eq!(
        mapped.usage,
        Usage {
            input: 200,
            output: 50,
            cache_read: 45,
            cache_write: 0
        }
    );
}

#[test]
fn agy_command_enforces_strict_settings_and_stream_json_without_skip_permissions() {
    let argv = command("claude-sonnet-5-5-low", "conv-123");
    assert!(
        !argv.iter().any(|a| a == "--dangerously-skip-permissions"),
        "agy must never pass --dangerously-skip-permissions: {argv:?}"
    );
    assert!(
        argv.windows(2)
            .any(|w| w == ["--input-format", "stream-json"])
    );
    assert!(
        argv.windows(2)
            .any(|w| w == ["--output-format", "stream-json"])
    );
    assert!(argv.iter().any(|a| a == "--disable-slash-commands"));
    assert!(argv.windows(2).any(|w| w == ["--conversation", "conv-123"]));
    let settings_idx = argv.iter().position(|a| a == "--settings").unwrap();
    let settings: Value = serde_json::from_str(&argv[settings_idx + 1]).unwrap();
    assert_eq!(settings["toolPermission"], "strict");
    assert_eq!(settings["allowNonWorkspaceAccess"], false);
    assert_eq!(settings["disableSlashCommands"], true);
    let deny = settings["permissions"]["deny"].as_array().unwrap();
    for rule in [
        "read_file(*)",
        "write_file(*)",
        "command(*)",
        "read_url(*)",
        "execute_url(*)",
        "download_url(*)",
        "mcp(*)",
    ] {
        assert!(
            deny.iter().any(|v| v.as_str() == Some(rule)),
            "missing deny rule {rule} in {deny:?}"
        );
    }
}

#[test]
fn agy_stream_and_reply_parse_quota_truncation_and_thinking_tokens() {
    let dir = tempfile::tempdir().unwrap();
    // Quota error where `response` is empty and actual message is in `error`.
    let ndjson_quota = format!(
        "{}\n{}\n",
        json!({"event": "started", "conversation_id": "c1"}),
        json!({
            "event": "result",
            "result": {
                "status": "FAILED",
                "response": "",
                "error": "Individual quota reached for claude-sonnet-5-5-low. Resets in 18m53s.",
                "usage": {"input_tokens": 0, "output_tokens": 0, "cache_read_tokens": 0}
            }
        })
    );
    let envelope = parse_agy_stream_output(&ndjson_quota).expect("result envelope");
    let quota_reply = parse_agy_reply(&envelope, "c1", dir.path(), (100, 50, 10, 200));
    assert!(quota_reply.is_error);
    assert_eq!(quota_reply.error_kind, CallErrorKind::QuotaExceeded);
    assert!(quota_reply.result.contains("Individual quota reached"));
    assert_eq!(quota_reply.usage.input, 0);
    assert_eq!(quota_reply.usage.output, 0);
    assert_eq!(quota_reply.thinking_tokens, 0);

    // Output-token cutoff even when partial ```cpp code is present must NOT be masked!
    let trunc_env = json!({
        "status": "FAILED",
        "response": "```cpp\n// UNIT\nint FUN_140001000() {",
        "error": "Exceeded the output token limit (65532 tokens).",
        "usage": {
            "input_tokens": 2000,
            "output_tokens": 65532,
            "cache_read_tokens": 500,
            "thinking_tokens": 40000
        }
    });
    let trunc_reply = parse_agy_reply(&trunc_env, "c1", dir.path(), (0, 0, 0, 0));
    assert!(trunc_reply.is_error);
    assert_eq!(trunc_reply.error_kind, CallErrorKind::MaxOutputTokens);
    assert_eq!(trunc_reply.session, None);
    assert_eq!(trunc_reply.thinking_tokens, 40000);
}

#[test]
fn agy_turn_text_follows_session_and_mode() {
    assert!(ModelRef::parse("agy/gemini-3.8-flash:low").is_err());
    assert!(ModelRef::parse("agy/gemini-4-argon:low").is_err());
    let model = ModelRef::parse("agy/gemini-4-hydrogen:low").unwrap();
    let code = prepare(&CallRequest::new(
        model,
        PromptMode::CodeBlocksOnly,
        "page",
        None,
    ))
    .unwrap();
    assert_eq!(
        code.prompt,
        format!("{SYSTEM}\n\npage{AGY_CODE_BLOCKS_GUARD}")
    );
    assert!(code.system.is_empty());
    let later = prepare(&CallRequest::new(
        model,
        PromptMode::CodeBlocksOnly,
        "feedback",
        Some("conv-9|/cwd|1,2,3"),
    ))
    .unwrap();
    assert_eq!(later.prompt, format!("feedback{AGY_CODE_BLOCKS_GUARD}"));
    let agent = prepare(&CallRequest::new(
        model,
        PromptMode::AgentToolLoop,
        "page",
        None,
    ))
    .unwrap();
    assert_eq!(agent.prompt, format!("page{AGY_AGENT_GUARD}"));
    assert_eq!(model.backend_model(), "gemini-4-hydrogen-low");
}

#[test]
fn agy_session_string_carries_conversation_and_usage() {
    assert_eq!(
        session_parts(Some("c1|/x|10,20,30")),
        ("c1", (10, 20, 30, 0))
    );
    assert_eq!(
        session_parts(Some("c1|/x|10,20,30,40")),
        ("c1", (10, 20, 30, 40))
    );
    assert_eq!(session_parts(Some("c1")), ("c1", (0, 0, 0, 0)));
    assert_eq!(session_parts(None), ("", (0, 0, 0, 0)));
}

#[test]
fn agy_defaults_cap_concurrency_and_expose_all_hydrogen_efforts() {
    use crate::engines::llm::catalog::{ChildPool, Concurrency, WarmSession, resolve};
    for (effort, expected_timeout) in [("low", 180), ("medium", 240), ("high", 300), ("xhigh", 360)]
    {
        let model = ModelRef::parse(&format!("agy/gemini-4-hydrogen:{effort}"))
            .expect("hydrogen effort supported");
        assert_eq!(model.backend_model(), format!("gemini-4-hydrogen-{effort}"));
        let profile = resolve(&model);
        assert_eq!(profile.max_concurrent, Concurrency::At(12));
        assert_eq!(profile.timeout_secs, expected_timeout);
        assert_eq!(
            profile.warm_session,
            WarmSession::Reuse {
                max_functions: 12,
                idle_ttl_secs: 240,
                cross_unit: true,
                max_context_tokens: 115_000,
            }
        );
        assert_eq!(
            profile.child_pool,
            ChildPool::Keep {
                max_live: 12,
                idle_ttl_secs: 120,
            }
        );
    }
    assert_eq!(super::prune_expired_idle(), 0);
    assert_eq!(super::drain_pool(), 0);
}

#[test]
fn agy_catalog_error_hint_triggers_only_for_known_catalog_models() {
    let known = ModelReply::failure(
        CallErrorKind::Transient,
        "invalid model selection (--model \"gemini-4-hydrogen-low\" --effort \"\"): \
         model gemini-4-hydrogen-low is not recognized as a known model or custom model in settings",
    );
    let decorated = decorate_agy_error(known);
    assert!(decorated.result.contains("live model catalog"));
    assert!(decorated.result.contains("persistent daemon task"));
    // Calling twice must not duplicate the hint.
    let twice = decorate_agy_error(decorated.clone());
    assert_eq!(twice.result, decorated.result);

    let unknown = ModelReply::failure(
        CallErrorKind::Transient,
        "invalid model selection (--model \"totally-bogus-model\" --effort \"\"): \
         model totally-bogus-model is not recognized as a known model or custom model in settings",
    );
    let undecorated = decorate_agy_error(unknown);
    assert!(!undecorated.result.contains("live model catalog"));
}
