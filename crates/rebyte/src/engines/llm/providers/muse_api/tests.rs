//! Unit tests for the `muse-api` provider: request body, redaction and response parsing.

use serde_json::json;

use super::reply::parse_response;
use super::request_body;
use crate::engines::llm::catalog::{ModelRef, OutputCap};
use crate::engines::llm::prompts::{AGENT_SYSTEM, SYSTEM};
use crate::engines::llm::providers::muse::contributor_model;
use crate::engines::llm::providers::{
    ApiMessage, CallRequest, PromptMode, REDACTED, Transport, prepare,
};

#[test]
fn muse_api_request_carries_model_effort_and_history() {
    let history = vec![ApiMessage {
        role: "user".to_string(),
        content: "try one".to_string(),
    }];
    let body = request_body(
        "muse-spark-1.3-contributor",
        Some("high"),
        OutputCap::Tokens(16384),
        SYSTEM,
        &history,
        "try two",
    );
    assert_eq!(body["model"], "muse-spark-1.3-contributor");
    assert_eq!(body["reasoning_effort"], "high");
    assert_eq!(body["max_tokens"], 16384);
    assert_eq!(body["system"], SYSTEM);
    assert_eq!(body["messages"].as_array().unwrap().len(), 2);
    let (name, effort) = contributor_model("muse-spark-1.3-contributor:low");
    assert_eq!(
        (name.as_str(), effort.as_deref()),
        ("muse-spark-1.3-contributor", Some("low"))
    );
    let (bare, effort) = contributor_model("muse-spark-1.3");
    assert_eq!(bare, "muse-spark-1.3-contributor");
    assert_eq!(effort, None);
}

#[test]
fn muse_api_prepared_call_reads_the_profile_and_redacts_the_key() {
    let model = ModelRef::parse("muse-api/spark-1.3:medium").unwrap();
    let prepared = prepare(&CallRequest::new(
        model,
        PromptMode::AgentToolLoop,
        "inspect",
        None,
    ))
    .unwrap();
    let Transport::Https { headers, body, .. } = &prepared.transport else {
        panic!("muse-api posts over HTTPS");
    };
    assert!(headers.contains(&("x-api-key".to_string(), REDACTED.to_string())));
    assert_eq!(body["system"], AGENT_SYSTEM);
    assert_eq!(body["max_tokens"], 16384);
    assert_eq!(body["reasoning_effort"], "medium");
    assert_eq!(prepared.system, AGENT_SYSTEM);
}

#[test]
fn muse_api_response_parses_text_and_usage() {
    let raw = json!({
        "type": "message",
        "content": [{"type": "text", "text": "hello"}, {"type": "text", "text": " world"}],
        "usage": {"input_tokens": 5, "output_tokens": 7},
    })
    .to_string();
    let (text, usage, _) = parse_response(&raw).unwrap();
    assert_eq!(text, "hello world");
    assert_eq!(usage.input, 5);
    assert_eq!(usage.output, 7);
    assert!(parse_response("not json").is_err());
    let error = json!({"type": "error", "error": {"message": "bad key"}}).to_string();
    assert_eq!(parse_response(&error).unwrap_err(), "bad key");
}
