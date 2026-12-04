//! Unit tests for `systems/session/`: `WarmCarry` same-model continuation, model-mismatch and
//! context-cap fallback, warm-to-cold driver fallback, loop guard, and pre-compile candidate guards.

use std::path::Path;

use super::*;
use crate::engines::llm::catalog::ModelRef;
use crate::engines::llm::model_reply::HeaderEdit;
use crate::engines::llm::providers::{CallErrorKind, ModelReply, PromptMode, Usage};
use rebyte_core::units::{FunctionState, UnitFile, UnitFunction};

fn model_high() -> ModelRef {
    ModelRef::parse("claude/sonnet:high").unwrap()
}

fn model_low() -> ModelRef {
    ModelRef::parse("claude/sonnet:low").unwrap()
}

fn sample_warm_carry() -> WarmCarry {
    WarmCarry {
        model: model_high(),
        provider_session_id: "sess-warm-42".to_string(),
        prior_feedback: Some("Seed 7 diverged at rax: expected 1, got 0".to_string()),
        best_code: Some("int Foo::FUN_140001000() { return 0; }".to_string()),
        best_header: Some("#pragma once\nstruct Foo { int x; };\n".to_string()),
        last_turn_context_tokens: 18_000,
        last_outcome: "differs".to_string(),
    }
}

fn sample_unit() -> UnitFile {
    UnitFile {
        area: "shared".to_string(),
        stem: "Foo".to_string(),
        name: "Foo".to_string(),
        rows: vec![UnitFunction {
            address: 0x140001000,
            bytes: 32,
            state: FunctionState::Open,
            source: String::new(),
            symbol: String::new(),
            flags: String::new(),
            waiver: Vec::new(),
        }],
    }
}

#[test]
fn warm_carry_allows_same_model_and_rejects_mismatch_or_cap() {
    let carry = sample_warm_carry();
    assert_eq!(
        SessionMode::OneShot.prompt_mode(),
        PromptMode::CodeBlocksOnly
    );
    assert_eq!(
        SessionMode::ToolAgent {
            max_turns: 20,
            check_budget: 8,
        }
        .prompt_mode(),
        PromptMode::AgentToolLoop
    );

    // Exact model match below context cap succeeds.
    assert!(carry.can_continue(model_high(), 100_000));
    assert!(carry.can_continue(model_high(), 0));

    // Model or effort mismatch falls back to cold session.
    assert!(!carry.can_continue(model_low(), 100_000));

    // Context cap reached or exceeded falls back to cold session.
    assert!(!carry.can_continue(model_high(), 18_000));
    assert!(!carry.can_continue(model_high(), 10_000));

    // Empty/whitespace session ID falls back to cold session.
    let mut blank = carry.clone();
    blank.provider_session_id = "   ".to_string();
    assert!(!blank.can_continue(model_high(), 100_000));

    // Tool-unlock continuation prompt carries feedback + active header note without full cold page.
    let unlock = carry.build_tool_unlock_prompt(0x140001000, 32, 10);
    assert!(unlock.contains("interactive tool mode"), "{unlock}");
    assert!(unlock.contains("budget of `10` checker runs"), "{unlock}");
    assert!(unlock.contains("Seed 7 diverged"), "{unlock}");
    assert!(unlock.contains("trial header edit"), "{unlock}");

    // Cold fallback prior context formats both draft and feedback.
    let cold_prior = carry.format_cold_prior_context();
    assert!(cold_prior.contains("FUN_140001000"), "{cold_prior}");
    assert!(cold_prior.contains("Seed 7 diverged"), "{cold_prior}");
}

#[test]
fn warm_fallback_driver_continues_warm_on_ok_and_falls_back_on_stale_session() {
    let carry = sample_warm_carry();
    let unlock_prompt = carry.build_tool_unlock_prompt(0x140001000, 64, 8);
    let reply_path = Path::new("reply.json");
    let req = TurnRequest {
        mode: SessionMode::ToolAgent {
            max_turns: 20,
            check_budget: 8,
        },
        model: model_high(),
        area: "shared",
        stem: "Foo",
        address: 0x140001000,
        stage_label: "L3",
        turn: 1,
        prompt: &unlock_prompt,
        session_id: Some(&carry.provider_session_id),
        reply_path,
    };

    // Case 1: Warm session succeeds on first try — cold prompt builder is NEVER invoked.
    let mut observed_calls: Vec<(Option<String>, String)> = Vec::new();
    let (reply, fell_back) = invoke_with_warm_fallback_using(
        &req,
        true,
        || panic!("cold prompt must not be built on warm hit"),
        |r| {
            observed_calls.push((r.session_id.map(str::to_string), r.prompt.to_string()));
            ModelReply {
                result: "```tool\n{\"tool\": \"disasm\", \"offset\": 0, \"bytes\": 64}\n```"
                    .to_string(),
                session: Some("sess-warm-42".to_string()),
                usage: Usage {
                    input: 500,
                    cache_read: 18_500,
                    ..Usage::default()
                },
                ..ModelReply::default()
            }
        },
    )
    .unwrap();
    assert!(!fell_back);
    assert_eq!(observed_calls.len(), 1);
    assert_eq!(observed_calls[0].0.as_deref(), Some("sess-warm-42"));
    assert!(observed_calls[0].1.contains("interactive tool mode"));
    assert_eq!(classify_reply(&reply), TurnReplyClass::Ready);
    assert_eq!(context_tokens_of(&reply), 19_000);

    // Case 2: Evicted/stale warm session returns error -> driver transparently retries cold.
    let mut fallback_calls: Vec<(Option<String>, String)> = Vec::new();
    let (reply2, fell_back2) = invoke_with_warm_fallback_using(
        &req,
        true,
        || Ok("# Full Cold AGENT_PAGE".to_string()),
        |r| {
            fallback_calls.push((r.session_id.map(str::to_string), r.prompt.to_string()));
            if r.session_id.is_some() {
                ModelReply::failure(CallErrorKind::Fatal, "session not found".to_string())
            } else {
                ModelReply {
                    result: "```tool\n{\"tool\": \"check\"}\n```".to_string(),
                    session: Some("sess-fresh-99".to_string()),
                    ..ModelReply::default()
                }
            }
        },
    )
    .unwrap();
    assert!(fell_back2);
    assert_eq!(fallback_calls.len(), 2);
    assert_eq!(fallback_calls[0].0.as_deref(), Some("sess-warm-42"));
    assert_eq!(fallback_calls[1].0, None);
    assert_eq!(fallback_calls[1].1, "# Full Cold AGENT_PAGE");
    assert_eq!(reply2.session.as_deref(), Some("sess-fresh-99"));

    // Case 3: QuotaExceeded or TimedOut does NOT trigger a duplicate cold call.
    let mut quota_calls = 0usize;
    let (reply3, fell_back3) = invoke_with_warm_fallback_using(
        &req,
        true,
        || panic!("quota errors must not fall back to a second call"),
        |_| {
            quota_calls += 1;
            ModelReply::failure(CallErrorKind::QuotaExceeded, "429".to_string())
        },
    )
    .unwrap();
    assert!(!fell_back3);
    assert_eq!(quota_calls, 1);
    assert_eq!(classify_reply(&reply3), TurnReplyClass::ErrorOrEmpty);
}

#[test]
fn inspect_loop_guard_enforces_ping_pong_consecutive_and_total_caps() {
    let mut guard = InspectLoopGuard::new();
    let a = ReadOnlyKey::Data {
        address: 0x140001000,
        bytes: 32,
    };
    let b = ReadOnlyKey::Pseudo {
        address: 0x140002000,
    };
    assert_eq!(
        guard.record_readonly_turn(std::slice::from_ref(&a)),
        InspectLoopVerdict::Continue(None)
    );
    assert_eq!(
        guard.record_readonly_turn(std::slice::from_ref(&b)),
        InspectLoopVerdict::Continue(None)
    );
    assert!(matches!(
        guard.record_readonly_turn(std::slice::from_ref(&a)),
        InspectLoopVerdict::Abort(reason) if reason.contains("repeated/ping-ponging")
    ));

    // Productive turn clears seen keys and consecutive count.
    guard.record_productive_turn();
    assert_eq!(
        guard.record_readonly_turn(std::slice::from_ref(&a)),
        InspectLoopVerdict::Continue(None)
    );

    // No-tool turns also count toward consecutive cap.
    let mut no_tool = InspectLoopGuard::new();
    for i in 1..=MAX_CONSECUTIVE_READONLY_TURNS {
        let v = no_tool.record_no_tool_turn();
        if i < MAX_CONSECUTIVE_READONLY_TURNS {
            assert_eq!(v, InspectLoopVerdict::Continue(None));
        } else {
            assert!(matches!(v, InspectLoopVerdict::Continue(Some(_))));
        }
    }
    assert!(matches!(
        no_tool.record_no_tool_turn(),
        InspectLoopVerdict::Abort(reason) if reason.contains("consecutive")
    ));
}

#[test]
fn check_candidate_guards_rejects_missing_block_raw_offsets_and_bad_headers() {
    let unit = sample_unit();
    let raw_hdr = "#pragma once\nstruct Foo {\n    int x;\n};\n";

    // Missing code block.
    assert_eq!(
        check_candidate_guards(&unit, raw_hdr, None, None, None).unwrap_err(),
        PreCompileRejection::NoBlock
    );

    // Raw offset cast refused.
    let raw_cast = "int Foo::FUN_140001000() { return *(int*)((char*)this + 0x10); }";
    assert!(matches!(
        check_candidate_guards(&unit, raw_hdr, None, None, Some(raw_cast)),
        Err(PreCompileRejection::RawOffsets(_))
    ));

    // Forbidden `#define FUN_...` in header refused.
    let bad_hdr = HeaderEdit::Full("#pragma once\n#define FUN_140001000 foo\n".to_string());
    let clean_code = "int Foo::FUN_140001000() { return x; }";
    assert!(matches!(
        check_candidate_guards(&unit, raw_hdr, None, Some(&bad_hdr), Some(clean_code)),
        Err(PreCompileRejection::ForbiddenHeaderMacro(_))
    ));

    // Failed SEARCH/REPLACE header patch refused.
    let bad_patch = HeaderEdit::Patch(
        "<<<<<<< SEARCH\n    float nonexistent;\n=======\n    double y;\n>>>>>>> REPLACE"
            .to_string(),
    );
    assert!(matches!(
        check_candidate_guards(&unit, raw_hdr, None, Some(&bad_patch), Some(clean_code)),
        Err(PreCompileRejection::HeaderPatchFailed(_))
    ));

    // Clean code with active header carried through succeeds.
    let (ok_code, ok_hdr) =
        check_candidate_guards(&unit, raw_hdr, Some(raw_hdr), None, Some(clean_code)).unwrap();
    assert_eq!(ok_code, clean_code);
    assert_eq!(ok_hdr.as_deref(), Some(raw_hdr));
}
