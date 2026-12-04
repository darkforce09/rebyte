//! `agy` provider: the Antigravity CLI in strict stream-json mode. The turn is streamed on
//! stdin; a session string carries the conversation id, the call folder and the conversation's
//! cumulative usage. Persistent `agy` processes are reused across turns when enabled.

mod models;
mod pool;
mod reply;

use serde_json::json;

use super::Provider;
use super::shared::run_child::run_with_timeout_for;
use super::shared::{
    CallError, CallErrorKind, CallRequest, CallSink, ModelReply, PreparedCall, PromptMode,
    Transport, call_cwd, parsed_with_stderr, with_stderr_detail,
};
use crate::engines::llm::catalog::{Effort, Model, ProviderId, SystemPlacement, ToolGuard, Tuning};

pub(in crate::engines::llm) use models::{DEFAULTS, MODELS};
pub(super) use pool::{drain_pool, prune_expired_idle};

/// Strict session-only `--settings` policy for `agy`: blocks every file read/write,
/// shell command, URL fetch, and MCP tool so `agy` can NEVER touch the workspace or
/// write stray files into `main`. Never written to `~/.gemini/antigravity-cli/settings.json`.
const STRICT_SETTINGS: &str = r#"{"agentMode":"","toolPermission":"strict","allowNonWorkspaceAccess":false,"disableSlashCommands":true,"permissions":{"allow":[],"ask":[],"deny":["read_file(*)","write_file(*)","command(*)","read_url(*)","execute_url(*)","download_url(*)","mcp(*)"]}}"#;

/// The `agy` provider.
pub(super) struct Agy;

/// The strict text-only `agy` argv (no `--dangerously-skip-permissions`, turns streamed on
/// stdin), continuing `conversation` when it is not empty.
fn command(model: &str, conversation: &str) -> Vec<String> {
    let mut argv: Vec<String> = [
        "agy",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--disable-slash-commands",
        "--model",
        model,
        "--settings",
        STRICT_SETTINGS,
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    if !conversation.is_empty() {
        argv.extend(["--conversation".to_string(), conversation.to_string()]);
    }
    argv
}

/// One user turn as NDJSON for `agy --input-format stream-json`.
fn stream_input(ask: &str) -> String {
    let payload = json!({
        "event": "user",
        "message": { "content": ask }
    });
    format!("{payload}\n")
}

/// The text of one turn: the system prompt in front of a conversation's first turn (when the
/// profile places it there), the prompt, and the profile's reply-format guard.
fn ask(request: &CallRequest, has_conversation: bool) -> String {
    let profile = &request.profile;
    let guard = match (profile.tool_guard, request.mode) {
        (ToolGuard::Off, _) => "",
        (ToolGuard::Appended { code_blocks, .. }, PromptMode::CodeBlocksOnly) => code_blocks.text,
        (ToolGuard::Appended { agent, .. }, PromptMode::AgentToolLoop) => agent.text,
    };
    let head = if !has_conversation
        && profile.system_placement == SystemPlacement::FirstTurnText
        && !request.system.is_empty()
    {
        format!("{}\n\n", request.system)
    } else {
        String::new()
    };
    format!("{head}{}{guard}", request.user)
}

/// Conversation id and cumulative `(input, output, cache_read, thinking)` usage of a session
/// string (`conversation|cwd|in,out,cache[,thinking]`).
fn session_parts(session: Option<&str>) -> (&str, (u64, u64, u64, u64)) {
    let parts: Vec<&str> = session.unwrap_or("").split('|').collect();
    let conversation = parts.first().copied().unwrap_or("");
    let prev = parts
        .get(2)
        .filter(|part| !part.is_empty())
        .and_then(|part| {
            let numbers: Vec<u64> = part.split(',').filter_map(|n| n.parse().ok()).collect();
            match numbers.as_slice() {
                [i, o, c] => Some((*i, *o, *c, 0)),
                [i, o, c, t] => Some((*i, *o, *c, *t)),
                _ => None,
            }
        })
        .unwrap_or((0, 0, 0, 0));
    (conversation, prev)
}

impl Provider for Agy {
    fn id(&self) -> ProviderId {
        ProviderId::Agy
    }

    fn defaults(&self) -> Tuning {
        DEFAULTS
    }

    fn models(&self) -> &'static [Model] {
        MODELS
    }

    /// `agy` takes the effort as a model-id suffix (`gemini-4-hydrogen-low`).
    fn backend_model(&self, model: &Model, effort: Option<Effort>) -> String {
        match effort {
            None => model.backend_id.to_string(),
            Some(effort) => format!("{}-{effort}", model.backend_id),
        }
    }

    fn prepare(&self, request: &CallRequest) -> Result<PreparedCall, CallError> {
        let (conversation, _) = session_parts(request.session.as_deref());
        let ask = ask(request, !conversation.is_empty());
        let mut notes = Vec::new();
        if pool::pool_limits(&request.profile).is_some() {
            notes.push(
                "persistent agy sessions are on: a real call may write this stdin turn to an already running `agy` process started with the same argv"
                    .to_string(),
            );
        }
        Ok(PreparedCall {
            system: String::new(),
            transport: Transport::Subprocess {
                argv: command(&request.backend_model(), conversation),
                env: Vec::new(),
                stdin: Some(stream_input(&ask)),
            },
            prompt: ask,
            notes,
            input: request.clone(),
        })
    }

    fn execute(&self, prepared: PreparedCall, sink: &CallSink<'_>) -> ModelReply {
        let work_cwd = match call_cwd() {
            Ok(cwd) => cwd,
            Err(reply) => return reply,
        };
        let input = &prepared.input;
        let (conversation, prev) = session_parts(input.session.as_deref());
        if let Err(error) = std::fs::create_dir_all(&work_cwd) {
            return ModelReply::failure(
                CallErrorKind::Fatal,
                format!("the model command did not start: {error}"),
            );
        }
        let cwd = work_cwd.as_path();
        let Transport::Subprocess { argv, stdin, .. } = &prepared.transport else {
            return ModelReply::failure(CallErrorKind::Fatal, "agy calls run as a subprocess");
        };
        let group = input.model.quota_group();
        let model = input.backend_model();
        if let Some(limits) = pool::pool_limits(&input.profile) {
            let session = pool::PooledSession {
                model: &model,
                conversation,
                quota_group: &group,
            };
            match pool::try_persistent_agy_turn(
                argv,
                session,
                &prepared.prompt,
                cwd,
                input.timeout(),
                limits,
            ) {
                Ok((raw_ndjson, value, stderr)) => {
                    let _ = std::fs::write(sink.out, &raw_ndjson);
                    let parsed = reply::parse_agy_reply(&value, conversation, cwd, prev);
                    return reply::decorate_agy_error(with_stderr_detail(parsed, &stderr));
                }
                Err(detail)
                    if detail.contains("timed out")
                        || detail.contains("stopped")
                        || rebyte_core::job_context::is_immediate_stop()
                        || super::shared::stop_requested_for(Some(&group)) =>
                {
                    let reason = if detail.contains("stopped") || detail.contains("timed out") {
                        detail
                    } else if rebyte_core::job_context::is_immediate_stop() {
                        "stopped while waiting on persistent agy".to_string()
                    } else {
                        format!("stopped due to pool outage ({group})")
                    };
                    return ModelReply::failure(CallErrorKind::TimedOut, reason);
                }
                // Any other pool failure falls back to a one-shot `agy` process.
                Err(_) => {}
            }
        }
        let output = match run_with_timeout_for(
            &argv[0],
            &argv[1..],
            stdin.as_deref(),
            cwd,
            input.timeout(),
            Some(&group),
        ) {
            Ok(output) => output,
            Err(detail) => return ModelReply::transport_failure(detail),
        };
        let _ = std::fs::write(sink.out, &output.stdout);
        if let Some(value) = reply::parse_agy_stream_output(&output.stdout) {
            let parsed = reply::parse_agy_reply(&value, conversation, cwd, prev);
            reply::decorate_agy_error(with_stderr_detail(parsed, &output.stderr))
        } else {
            match parsed_with_stderr(&output.stdout, &output.stderr, sink.out) {
                Ok(value) => reply::parse_agy_reply(&value, conversation, cwd, prev),
                Err(reply) => reply::decorate_agy_error(reply),
            }
        }
    }
}

#[cfg(test)]
mod tests;
