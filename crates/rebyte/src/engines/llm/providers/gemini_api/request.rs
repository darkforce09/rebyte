//! Builds Google Gemini `generateContent` JSON request bodies for Gemini and Gemma models.

use serde_json::{Value, json};

use super::super::shared::{ApiMessage, PromptMode};
use super::models::split_gemini_model;

/// Builds a Gemini `generateContent` JSON request body with `system` and earlier `history`
/// turns (kept for implicit prompt caching across retries and sibling functions). `gemma-*`
/// models take no system field, so `system` and a brevity guard go in front of the first user
/// turn instead.
pub(super) fn request_body(
    model: &str,
    system: &str,
    history: &[ApiMessage],
    prompt: &str,
    mode: PromptMode,
) -> Value {
    let (base, effort) = split_gemini_model(model);
    let is_gemma = base.starts_with("gemma-");
    let mut contents: Vec<Value> = Vec::with_capacity(history.len() + 1);
    for (idx, turn) in history.iter().enumerate() {
        let role = if turn.role == "assistant" || turn.role == "model" {
            "model"
        } else {
            "user"
        };
        let text = if is_gemma && idx == 0 && role == "user" {
            format!("{system} {}\n\n{}", gemma_brief_guard(mode), turn.content)
        } else {
            turn.content.clone()
        };
        contents.push(json!({
            "role": role,
            "parts": [{"text": text}]
        }));
    }
    let last_user_text = if is_gemma && history.is_empty() {
        format!("{system} {}\n\n{prompt}", gemma_brief_guard(mode))
    } else {
        prompt.to_string()
    };
    contents.push(json!({
        "role": "user",
        "parts": [{"text": last_user_text}]
    }));
    if is_gemma {
        return json!({ "contents": contents });
    }
    let mut body = json!({
        "systemInstruction": {
            "parts": [{"text": system}]
        },
        "contents": contents
    });
    if let Some(level) = effort {
        if let Ok(budget) = level.parse::<u64>() {
            body["generationConfig"] = json!({
                "thinkingConfig": {
                    "thinkingBudget": budget
                }
            });
        } else {
            body["generationConfig"] = json!({
                "thinkingConfig": {
                    "thinkingLevel": level.to_ascii_uppercase()
                }
            });
        }
    }
    body
}

fn gemma_brief_guard(mode: PromptMode) -> &'static str {
    match mode {
        PromptMode::CodeBlocksOnly => {
            "Keep internal reasoning brief (< 200 words) and output the fenced C++ blocks directly."
        }
        PromptMode::AgentToolLoop => {
            "Keep internal reasoning brief (< 200 words) and output ONLY the fenced ```tool JSON and/or ```cpp blocks directly."
        }
    }
}
