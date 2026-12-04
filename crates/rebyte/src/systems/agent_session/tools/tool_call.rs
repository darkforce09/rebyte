//! Parses fenced JSON tool-call blocks and attached C++ blocks from agent model replies.

use serde_json::Value;

use crate::engines::llm::model_reply;
use crate::systems::verify::unit_check as judge;

/// Maximum bytes one `disasm` call may inspect.
pub(super) const MAX_DISASM_BYTES: usize = 4096;

/// Maximum bytes one `data` call may inspect.
pub(super) const MAX_DATA_BYTES: usize = 512;

/// Maximum lines one `read_file` call may return.
pub(super) const MAX_READ_LINES: usize = 250;

/// Maximum characters returned by one `pseudo` call.
pub(in crate::systems::agent_session) const MAX_PSEUDO_CHARS: usize = 12_000;

/// One parsed tool invocation from an agent model reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolCall {
    Check {
        runs: u64,
        header: Option<model_reply::HeaderEdit>,
        code: Option<String>,
    },
    Disasm {
        address: Option<u64>,
        offset: Option<i64>,
        bytes: usize,
    },
    Pseudo {
        address: u64,
    },
    Data {
        address: u64,
        bytes: usize,
    },
    ReadFile {
        path: String,
        start_line: usize,
        end_line: usize,
    },
    DiagnoseSeed {
        seed: u64,
    },
    DataflowSlice {
        seed: u64,
    },
    C2Why,
    Audit {
        part: String,
        region: Option<usize>,
    },
    FinishReview,
    GiveUp {
        reason: String,
    },
    Invalid(String),
}

/// Parses a hex or decimal address from a JSON value (`"0x14..."`, `"14..."`, or integer).
fn parse_json_address(value: &Value) -> Option<u64> {
    match value {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return None;
            }
            let hex = trimmed
                .strip_prefix("0x")
                .or_else(|| trimmed.strip_prefix("0X"))
                .unwrap_or(trimmed);
            u64::from_str_radix(hex, 16).ok()
        }
        _ => None,
    }
}

/// Extracts all fenced ```` ```tool ```` blocks from `reply`.
fn extract_tool_blocks(reply: &str) -> Vec<String> {
    let normalized;
    let text = if reply.contains('\r') {
        normalized = reply.replace("\r\n", "\n").replace('\r', "\n");
        normalized.as_str()
    } else {
        reply
    };
    let bytes = text.as_bytes();
    let mut blocks = Vec::new();
    let mut at = 0usize;
    while at + 3 <= bytes.len() {
        let Some(rel) = bytes[at..].windows(3).position(|w| w == b"```") else {
            break;
        };
        let open = at + rel;
        let after = open + 3;
        let Some(line_end) = text[after..].find('\n').map(|idx| after + idx) else {
            break;
        };
        let tag = text[after..line_end].trim().to_ascii_lowercase();
        let content = line_end + 1;
        let (close, next_at) = if text[content..].starts_with("```") {
            (content, content + 3)
        } else {
            let Some(close) = text[content..].find("\n```").map(|idx| content + idx) else {
                break;
            };
            (close, close + 4)
        };
        if tag == "tool" {
            blocks.push(text[content..close].trim().to_string());
        }
        at = next_at;
    }
    blocks
}

/// Parses every tool call in `reply`.
///
/// Supports explicit ```` ```tool ```` JSON blocks (attaching any `// HEADER` and
/// `// UNIT` C++ blocks from `reply` to `check` calls that omit inline `"code"`).
/// When no ```` ```tool ```` block is present but `reply` contains a `// UNIT`
/// C++ block, synthesizes a full `ToolCall::Check` automatically.
pub fn parse_tool_calls(reply: &str) -> Vec<ToolCall> {
    let (reply_header, reply_code) = model_reply::blocks_of_with_patch(reply);
    let raw_blocks = extract_tool_blocks(reply);
    if raw_blocks.is_empty() {
        if reply_code.is_some() {
            return vec![ToolCall::Check {
                runs: judge::RUNS,
                header: reply_header,
                code: reply_code,
            }];
        }
        return Vec::new();
    }

    let mut calls = Vec::with_capacity(raw_blocks.len());
    for raw in raw_blocks {
        let parsed: Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(err) => {
                calls.push(ToolCall::Invalid(format!(
                    "invalid JSON in tool block: {err}"
                )));
                continue;
            }
        };
        let Some(name) = parsed.get("tool").and_then(Value::as_str) else {
            calls.push(ToolCall::Invalid(
                "tool JSON is missing required string field `\"tool\"`".to_string(),
            ));
            continue;
        };
        match name {
            "check" => {
                let runs = parsed
                    .get("runs")
                    .and_then(Value::as_u64)
                    .unwrap_or(judge::RUNS)
                    .clamp(1, judge::RUNS);
                let inline_code = parsed
                    .get("code")
                    .and_then(Value::as_str)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                let inline_header = parsed
                    .get("header_patch")
                    .and_then(Value::as_str)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .map(model_reply::HeaderEdit::Patch)
                    .or_else(|| {
                        parsed
                            .get("header")
                            .and_then(Value::as_str)
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .map(model_reply::HeaderEdit::Full)
                    });
                calls.push(ToolCall::Check {
                    runs,
                    header: inline_header.or_else(|| reply_header.clone()),
                    code: inline_code.or_else(|| reply_code.clone()),
                });
            }
            "disasm" => {
                let address = parsed.get("address").and_then(parse_json_address);
                let offset = parsed.get("offset").and_then(Value::as_i64);
                let bytes = parsed
                    .get("bytes")
                    .and_then(Value::as_u64)
                    .unwrap_or(256)
                    .clamp(1, MAX_DISASM_BYTES as u64) as usize;
                calls.push(ToolCall::Disasm {
                    address,
                    offset,
                    bytes,
                });
            }
            "pseudo" => match parsed.get("address").and_then(parse_json_address) {
                Some(address) => calls.push(ToolCall::Pseudo { address }),
                None => calls.push(ToolCall::Invalid(
                    "`pseudo` requires a hexadecimal `\"address\"` (e.g. \"0x14...\")".to_string(),
                )),
            },
            "data" => match parsed.get("address").and_then(parse_json_address) {
                Some(address) => {
                    let bytes = parsed
                        .get("bytes")
                        .and_then(Value::as_u64)
                        .unwrap_or(64)
                        .clamp(1, MAX_DATA_BYTES as u64) as usize;
                    calls.push(ToolCall::Data { address, bytes });
                }
                None => calls.push(ToolCall::Invalid(
                    "`data` requires a hexadecimal `\"address\"` (e.g. \"0x14...\")".to_string(),
                )),
            },
            "read_file" => match parsed.get("path").and_then(Value::as_str) {
                Some(path) => {
                    let start_line = parsed
                        .get("start_line")
                        .and_then(Value::as_u64)
                        .unwrap_or(1)
                        .max(1) as usize;
                    let default_end = start_line.saturating_add(159);
                    let end_line = parsed
                        .get("end_line")
                        .and_then(Value::as_u64)
                        .map(|n| n as usize)
                        .unwrap_or(default_end)
                        .max(start_line);
                    calls.push(ToolCall::ReadFile {
                        path: path.to_string(),
                        start_line,
                        end_line,
                    });
                }
                None => calls.push(ToolCall::Invalid(
                    "`read_file` requires a relative `\"path\"` under `include/` or `src/`"
                        .to_string(),
                )),
            },
            "diagnose_seed" => match parsed.get("seed").and_then(Value::as_u64) {
                Some(seed) if seed >= 1 => calls.push(ToolCall::DiagnoseSeed { seed }),
                _ => calls.push(ToolCall::Invalid(
                    "`diagnose_seed` requires a positive integer `\"seed\"` (>= 1)".to_string(),
                )),
            },
            "dataflow_slice" => match parsed.get("seed").and_then(Value::as_u64) {
                Some(seed) if seed >= 1 => calls.push(ToolCall::DataflowSlice { seed }),
                _ => calls.push(ToolCall::Invalid(
                    "`dataflow_slice` requires a positive integer `\"seed\"` (>= 1)".to_string(),
                )),
            },
            "c2_why" => calls.push(ToolCall::C2Why),
            "audit" => {
                let part = parsed
                    .get("part")
                    .and_then(Value::as_str)
                    .map_or("regions", str::trim)
                    .to_ascii_lowercase();
                if super::audit_tool::audit_parts().contains(&part.as_str()) {
                    let region = parsed
                        .get("region")
                        .and_then(Value::as_u64)
                        .map(|r| r as usize);
                    calls.push(ToolCall::Audit { part, region });
                } else {
                    calls.push(ToolCall::Invalid(format!(
                        "`audit` part `{part}` is unknown (valid: {})",
                        super::audit_tool::audit_parts().join(", ")
                    )));
                }
            }
            "finish_review" => calls.push(ToolCall::FinishReview),
            "give_up" => {
                let reason = parsed
                    .get("reason")
                    .and_then(Value::as_str)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "no reason provided".to_string());
                calls.push(ToolCall::GiveUp { reason });
            }
            other => calls.push(ToolCall::Invalid(format!(
                "unknown tool `{other}` (valid: check, disasm, pseudo, data, read_file, audit, diagnose_seed, dataflow_slice, c2_why, finish_review, give_up)"
            ))),
        }
    }
    calls
}
