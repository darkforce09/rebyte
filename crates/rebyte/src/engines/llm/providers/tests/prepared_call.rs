//! Unit tests for calls prepared without sending: every catalog model prepares, placeholders
//! and redaction, the system/user split each provider applies, and pool specs.

use super::super::*;
use crate::engines::llm::catalog::{ModelRef, ProviderId};

const PAGE: &str = "# Rules\n\nstatic rules\n\n# Task\n\nwrite the function";

fn prepared(model: &str, mode: PromptMode) -> PreparedCall {
    let model = ModelRef::parse(model).unwrap();
    prepare(&CallRequest::new(model, mode, PAGE, None)).unwrap()
}

#[test]
fn every_catalog_model_prepares_a_call_through_its_provider() {
    for id in ProviderId::ALL {
        assert_eq!(provider(id).id(), id);
        for model in provider(id).models() {
            let model_ref = ModelRef {
                provider: id,
                model,
                effort: model.efforts.first().map(|(effort, _)| *effort),
            };
            for mode in [PromptMode::CodeBlocksOnly, PromptMode::AgentToolLoop] {
                let call = prepare(&CallRequest::new(model_ref, mode, PAGE, None)).unwrap();
                assert!(call.prompt.contains("write the function"), "{model_ref}");
                assert!(call.request().is_object(), "{model_ref}");
            }
        }
    }
}

#[test]
fn subprocess_requests_use_placeholders_instead_of_machine_paths() {
    let claude = prepared("claude/sonnet:low", PromptMode::CodeBlocksOnly);
    let request = claude.request();
    assert_eq!(request["cwd"], CALL_CWD_PLACEHOLDER);
    assert_eq!(request["program"], "claude");
    assert_eq!(request["stdin"], claude.prompt.as_str());

    let muse = prepared("muse/spark-1.3:low", PromptMode::CodeBlocksOnly).request();
    let argv: Vec<&str> = muse["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let after = |flag: &str| argv[argv.iter().position(|a| *a == flag).unwrap() + 1];
    assert_eq!(after("--session-id"), SESSION_PLACEHOLDER);
    assert!(after("--prompt-file").starts_with("<out>/"));
}

#[test]
fn https_requests_redact_api_keys() {
    let muse = prepared("muse-api/spark-1.3:low", PromptMode::CodeBlocksOnly).request();
    assert_eq!(muse["headers"]["x-api-key"], REDACTED);
    let gemini = prepared("gemini-api/tier-l1", PromptMode::CodeBlocksOnly).request();
    assert_eq!(gemini["headers"]["x-goog-api-key"], REDACTED);
}

#[test]
fn claude_splits_the_static_prefix_into_the_system_prompt_on_a_fresh_session() {
    let call = prepared("claude/sonnet", PromptMode::CodeBlocksOnly);
    assert!(call.system.contains("static rules"));
    assert!(!call.prompt.contains("static rules"));
    assert!(call.prompt.starts_with("# Task"));
}

#[test]
fn gemma_folds_the_system_prompt_into_the_user_text() {
    let model = ModelRef::from_backend(ProviderId::GeminiApi, "gemma-4-31b-it");
    let call = prepare(&CallRequest::new(
        model,
        PromptMode::CodeBlocksOnly,
        PAGE,
        None,
    ))
    .unwrap();
    assert!(call.system.is_empty());
    assert!(call.request()["body"].get("systemInstruction").is_none());
    assert!(call.prompt.ends_with("write the function"));
    assert!(call.prompt.len() > PAGE.len());
}
