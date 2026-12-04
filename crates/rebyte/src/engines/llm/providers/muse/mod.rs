//! `muse` provider: the Muse CLI (`muse exec --json`) on the contributor tier with every tool
//! off. The turn is written to a prompt file next to the reply; transient failures are retried
//! after the profile's backoff waits.

mod models;
mod reply;

use std::path::Path;
use std::time::{Duration, Instant};

use super::Provider;
use super::shared::run_child::run_with_timeout_for;
use super::shared::{
    CallError, CallErrorKind, CallRequest, CallSink, ModelReply, OUT_PLACEHOLDER, PreparedCall,
    PromptMode, SESSION_PLACEHOLDER, Transport, Usage, call_cwd, cost_text, fresh_session_id,
    stop_requested_for,
};
use crate::engines::llm::catalog::{Model, ProviderId, SystemPlacement, ToolGuard, Tuning};
use rebyte_core::workspace as paths;

pub(in crate::engines::llm::providers) use models::CONTRIBUTOR_PRICE;
pub(in crate::engines::llm) use models::{DEFAULTS, MODELS};

/// The `muse` provider.
pub(super) struct Muse;

/// Contributor-tier model name and optional effort of a backend model string.
pub(in crate::engines::llm::providers) fn contributor_model(
    model: &str,
) -> (String, Option<String>) {
    let (name, effort) = match model.split_once(':') {
        Some((name, effort)) => (name.to_string(), Some(effort.to_string())),
        None => (model.to_string(), None),
    };
    let name = if name.ends_with("-contributor") {
        name
    } else {
        format!("{name}-contributor")
    };
    (name, effort.filter(|effort| !effort.is_empty()))
}

/// The `muse exec --json` argv (contributor tier, no tools).
fn command(model: &str, session_id: &str, prompt_file: &Path) -> Vec<String> {
    let (name, effort) = contributor_model(model);
    let prompt_file = prompt_file.to_string_lossy();
    let mut argv: Vec<String> = [
        "muse",
        "exec",
        "--json",
        "--model",
        &name,
        "--contributor-mode",
        "on",
        "--prompt-file",
        &prompt_file,
        "--session-id",
        session_id,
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
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    if let Some(effort) = effort {
        argv.extend(["--reasoning-effort".to_string(), effort]);
    }
    argv
}

/// The text `muse exec` reads from its prompt file: the system prompt in front of a fresh
/// session's turn (when the profile places it there), the prompt, and the reply-format guard.
fn ask(request: &CallRequest) -> String {
    let profile = &request.profile;
    let guard = match (profile.tool_guard, request.mode) {
        (ToolGuard::Off, _) => "",
        (ToolGuard::Appended { code_blocks, .. }, PromptMode::CodeBlocksOnly) => code_blocks.text,
        (ToolGuard::Appended { agent, .. }, PromptMode::AgentToolLoop) => agent.text,
    };
    let head = if request.session.is_none()
        && profile.system_placement == SystemPlacement::FirstTurnText
        && !request.system.is_empty()
    {
        format!("{}\n\n", request.system)
    } else {
        String::new()
    };
    format!("{head}{}{guard}", request.user)
}

/// The prompt-file path a prepared call shows in place of the one next to the reply file.
fn prompt_file_placeholder() -> String {
    Path::new(OUT_PLACEHOLDER)
        .with_extension("prompt.md")
        .to_string_lossy()
        .into_owned()
}

/// The last 800 characters of `text`.
fn tail_chars(text: &str) -> String {
    let mut tail: Vec<char> = text.chars().rev().take(800).collect();
    tail.reverse();
    tail.into_iter().collect()
}

/// Sleeps `secs`, returning `true` early when a stop is requested for `group`.
fn wait_or_stop(secs: u64, group: &str) -> bool {
    rebyte_core::job_context::emit_debug(format!("muse: transport retry in {secs}s ({group})"));
    let until = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < until {
        if stop_requested_for(Some(group)) {
            return true;
        }
        let slice = until
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(250));
        std::thread::sleep(slice);
    }
    false
}

impl Provider for Muse {
    fn id(&self) -> ProviderId {
        ProviderId::Muse
    }

    fn defaults(&self) -> Tuning {
        DEFAULTS
    }

    fn models(&self) -> &'static [Model] {
        MODELS
    }

    fn prepare(&self, request: &CallRequest) -> Result<PreparedCall, CallError> {
        let session = request
            .session
            .as_deref()
            .filter(|session| !session.is_empty())
            .unwrap_or(SESSION_PLACEHOLDER);
        let argv = command(
            &request.backend_model(),
            session,
            Path::new(&prompt_file_placeholder()),
        );
        Ok(PreparedCall {
            system: String::new(),
            prompt: ask(request),
            transport: Transport::Subprocess {
                argv,
                env: Vec::new(),
                stdin: None,
            },
            notes: vec![
                "the prompt text is written to the `--prompt-file` path before the call; a real call retries the same command after transient failures".to_string(),
            ],
            input: request.clone(),
        })
    }

    fn execute(&self, prepared: PreparedCall, sink: &CallSink<'_>) -> ModelReply {
        let cwd = match call_cwd() {
            Ok(cwd) => cwd,
            Err(reply) => return reply,
        };
        let input = &prepared.input;
        let sid = input
            .session
            .clone()
            .filter(|session| !session.is_empty())
            .unwrap_or_else(fresh_session_id);
        let _ = std::fs::create_dir_all(&cwd);
        let asked_path = paths::resolve_path(&sink.out.with_extension("prompt.md"));
        if let Err(error) = std::fs::write(&asked_path, &prepared.prompt) {
            return ModelReply::failure(
                CallErrorKind::Fatal,
                format!("the model command did not start: {error}"),
            );
        }
        let Transport::Subprocess { argv, .. } = &prepared.transport else {
            return ModelReply::failure(CallErrorKind::Fatal, "muse calls run as a subprocess");
        };
        let file_placeholder = prompt_file_placeholder();
        let argv: Vec<String> = argv
            .iter()
            .map(|arg| match arg.as_str() {
                SESSION_PLACEHOLDER => sid.clone(),
                other if other == file_placeholder => asked_path.to_string_lossy().into_owned(),
                other => other.to_string(),
            })
            .collect();
        let group = input.model.quota_group();
        let price = input.profile.price;
        let mut found = sid.clone();
        let mut usage = Usage::default();
        let mut detail = String::new();
        let mut stopped = false;
        let waits = input
            .profile
            .transport_backoff_secs
            .iter()
            .map(Some)
            .chain(std::iter::once(None));
        for wait in waits {
            if stop_requested_for(Some(&group)) {
                stopped = true;
                detail = "stopped before model call".to_string();
                break;
            }
            let output = match run_with_timeout_for(
                &argv[0],
                &argv[1..],
                None,
                &cwd,
                input.timeout(),
                Some(&group),
            ) {
                Ok(output) => output,
                Err(failure) => return ModelReply::transport_failure(failure),
            };
            let _ = std::fs::write(sink.out, &output.stdout);
            let events = reply::parse_muse_events(&output.stdout, &sid);
            found = events.session.clone();
            usage.input += events.usage.input;
            usage.output += events.usage.output;
            usage.cache_read += events.usage.cache_read;
            usage.cache_write += events.usage.cache_write;
            if events.seen_events && events.terminal == "completed" && events.failed == 0 {
                return ModelReply {
                    result: events.text,
                    session: Some(found),
                    cost: cost_text(price, &usage, None),
                    usage,
                    ..ModelReply::default()
                };
            }
            let stderr = output.stderr.trim();
            let tail = tail_chars(if stderr.is_empty() {
                output.stdout.trim()
            } else {
                stderr
            });
            detail = if tail.is_empty() {
                "the model command gave no JSONL events".to_string()
            } else {
                tail
            };
            if stop_requested_for(Some(&group))
                || wait.is_some_and(|secs| wait_or_stop(*secs, &group))
            {
                stopped = true;
                detail = "stopped during muse retry".to_string();
                break;
            }
        }
        ModelReply {
            result: detail,
            is_error: true,
            error_kind: if stopped {
                CallErrorKind::TimedOut
            } else {
                CallErrorKind::Transient
            },
            session: Some(found),
            usage,
            ..ModelReply::default()
        }
    }
}

#[cfg(test)]
mod tests;
