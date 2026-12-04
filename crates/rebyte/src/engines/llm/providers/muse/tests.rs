//! Unit tests for the `muse` provider: contributor argv, prompt-file text, events and cost.

use serde_json::{Value, json};

use super::reply::parse_muse_events;
use super::{CONTRIBUTOR_PRICE, command};
use crate::engines::llm::catalog::ModelRef;
use crate::engines::llm::prompts::{MUSE_CODE_BLOCKS_GUARD, SYSTEM};
use crate::engines::llm::providers::shared::cost_text;
use crate::engines::llm::providers::{
    CallRequest, PromptMode, SESSION_PLACEHOLDER, Transport, Usage, prepare,
};

fn muse_events(text: &str, terminal: &str, failed: u64, models: &Value) -> String {
    [
        json!({"payload_type": "session.run.linked", "stream": {"kind": "session", "id": "d3b3bea7-9fc9-4283-b64d-8df15375f706"}, "payload": {}}),
        json!({"payload_type": "run.usage", "stream": {"kind": "run", "id": "r"}, "payload": {"failed_calls": failed, "models": models}}),
        json!({"payload_type": format!("run.terminal.{terminal}"), "stream": {"kind": "run", "id": "r"}, "payload": {"terminal": terminal, "text": text}}),
    ]
    .iter()
    .map(Value::to_string)
    .collect::<Vec<_>>()
    .join("\n")
        + "\n"
}

#[test]
fn muse_command_pins_contributor_and_effort() {
    let dir = tempfile::tempdir().unwrap();
    let prompt_file = dir.path().join("reply-01.prompt.md");
    let command = command("muse-spark-1.3:low", "sid-1", &prompt_file);
    assert_eq!(command[..2], ["muse", "exec"]);
    for flag in [
        "--json",
        "--contributor-mode",
        "on",
        "--preset",
        "empty",
        "--max-model-steps",
        "3",
        "--no-foreign-personal-context",
        "--approval-mode",
        "never",
        "--disable-write",
        "--disable-shell",
        "--disable-web-tools",
        "--disable-request-user-input",
        "--disable-reminders",
    ] {
        assert!(command.contains(&flag.to_string()), "{flag}");
    }
    let at = |flag: &str| command[command.iter().position(|f| f == flag).unwrap() + 1].clone();
    assert_eq!(at("--model"), "muse-spark-1.3-contributor");
    assert_eq!(at("--reasoning-effort"), "low");
    assert_eq!(at("--session-id"), "sid-1");
    let plain = super::command("muse-spark-1.3", "sid-1", &prompt_file);
    assert!(!plain.contains(&"--reasoning-effort".to_string()));
    assert_eq!(
        plain[plain.iter().position(|f| f == "--model").unwrap() + 1],
        "muse-spark-1.3-contributor"
    );
}

#[test]
fn muse_events_sum_models_without_double_counting_reasoning() {
    let models = json!([
        {"input_tokens": 100, "output_tokens": 50, "cached_tokens": 10, "reasoning_tokens": 20},
        {"input_tokens": 200, "output_tokens": 60, "cached_tokens": 30, "reasoning_tokens": 25},
    ]);
    let events = parse_muse_events(&muse_events("apple", "completed", 0, &models), "sid");
    assert_eq!(events.text, "apple");
    assert_eq!(events.terminal, "completed");
    assert_eq!(events.failed, 0);
    assert_eq!(
        events.usage,
        Usage {
            input: 300,
            output: 110,
            cache_read: 40,
            cache_write: 0
        }
    );
    assert_eq!(events.session, "d3b3bea7-9fc9-4283-b64d-8df15375f706");
}

#[test]
fn muse_cost_estimate_matches_python_rates() {
    let usage = Usage {
        input: 22500,
        output: 120,
        cache_read: 0,
        cache_write: 0,
    };
    assert_eq!(cost_text(CONTRIBUTOR_PRICE, &usage, None), "0.002274");
    assert_eq!(cost_text(CONTRIBUTOR_PRICE, &Usage::default(), None), "");
}

#[test]
fn muse_events_track_seen_events() {
    let empty = parse_muse_events("not json\n   \n", "sid");
    assert!(!empty.seen_events);
    let valid = parse_muse_events(
        &json!({
            "payload_type": "run.terminal.completed",
            "stream": {"kind": "session", "id": "s2"},
            "payload": {"terminal": "completed", "text": "ok"}
        })
        .to_string(),
        "sid",
    );
    assert!(valid.seen_events);
    assert_eq!(valid.terminal, "completed");
    assert_eq!(valid.text, "ok");
}

#[test]
fn muse_fresh_turn_puts_system_in_the_prompt_file_and_a_placeholder_session_in_argv() {
    let model = ModelRef::parse("muse/spark-1.3:low").unwrap();
    let prepared = prepare(&CallRequest::new(
        model,
        PromptMode::CodeBlocksOnly,
        "page",
        None,
    ))
    .unwrap();
    assert_eq!(
        prepared.prompt,
        format!("{SYSTEM}\n\npage{MUSE_CODE_BLOCKS_GUARD}")
    );
    let Transport::Subprocess { argv, stdin, .. } = &prepared.transport else {
        panic!("muse runs a subprocess");
    };
    assert!(stdin.is_none());
    let after = |flag: &str| argv[argv.iter().position(|a| a == flag).unwrap() + 1].as_str();
    assert_eq!(after("--session-id"), SESSION_PLACEHOLDER);
    assert_eq!(after("--prompt-file"), "<out>/reply-01.prompt.md");
    assert_eq!(after("--model"), "muse-spark-1.3-contributor");
}
