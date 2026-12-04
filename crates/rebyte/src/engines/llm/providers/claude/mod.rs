//! `claude` provider: Claude Code in print mode (`claude -p`) with no tools, from an empty
//! folder. A fresh session moves the page's static prefix into the system prompt so the backend
//! caches it; a resumed session sends the turn as is.

mod models;
mod reply;

use super::Provider;
use super::shared::{
    CallError, CallRequest, CallSink, ModelReply, PreparedCall, PromptMode, Transport, call_cwd,
    cost_text, owned_pairs, parsed_with_stderr, run_with_timeout_env, with_stderr_detail,
};
use crate::engines::llm::catalog::{Model, Profile, PromptCache, ProviderId, Tuning};
use crate::engines::llm::prompts;

pub(in crate::engines::llm) use models::{DEFAULTS, MODELS};

/// The `claude` provider.
pub(super) struct Claude;

/// Splits an optional `:effort` suffix (`sonnet:low`) off a backend model string.
fn split_model(model: &str) -> (&str, Option<&str>) {
    match model.split_once(':') {
        Some((base, effort)) if !base.is_empty() && !effort.is_empty() => (base, Some(effort)),
        _ => (model, None),
    }
}

/// The `claude -p` argv: `--resume` for a continued session, else `--system-prompt system`.
fn command(model: &str, session: Option<&str>, system: &str) -> Vec<String> {
    let (base_model, effort) = split_model(model);
    let mut argv: Vec<String> = [
        "claude",
        "-p",
        "--model",
        base_model,
        "--output-format",
        "json",
        "--tools",
        "",
        "--safe-mode",
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--disable-slash-commands",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    if let Some(effort) = effort {
        argv.extend(["--effort".to_string(), effort.to_string()]);
    }
    match session {
        Some(session) => argv.extend(["--resume".to_string(), session.to_string()]),
        None => argv.extend(["--system-prompt".to_string(), system.to_string()]),
    }
    argv
}

/// Child environment for the profile's prompt-cache lifetime.
fn cache_env(profile: &Profile) -> Vec<(&'static str, &'static str)> {
    match profile.prompt_cache {
        PromptCache::FiveMinutes => vec![("FORCE_PROMPT_CACHING_5M", "1")],
        PromptCache::OneHour | PromptCache::BackendDefault => Vec::new(),
    }
}

impl Provider for Claude {
    fn id(&self) -> ProviderId {
        ProviderId::Claude
    }

    fn defaults(&self) -> Tuning {
        DEFAULTS
    }

    fn models(&self) -> &'static [Model] {
        MODELS
    }

    fn prepare(&self, request: &CallRequest) -> Result<PreparedCall, CallError> {
        let model = request.backend_model();
        let session = request.session.as_deref();
        let is_agent = request.mode == PromptMode::AgentToolLoop;
        let split = (session.is_none() && request.profile.cache_split)
            .then(|| prompts::split_for_system_cache(&request.user, is_agent, request.system))
            .flatten();
        let (system, stdin) = match split {
            Some((system, body)) => (system, body),
            None if session.is_some() => (String::new(), request.user.clone()),
            None => (request.system.to_string(), request.user.clone()),
        };
        Ok(PreparedCall {
            transport: Transport::Subprocess {
                argv: command(&model, session, &system),
                env: owned_pairs(&cache_env(&request.profile)),
                stdin: Some(stdin.clone()),
            },
            system,
            prompt: stdin,
            notes: Vec::new(),
            input: request.clone(),
        })
    }

    fn execute(&self, prepared: PreparedCall, sink: &CallSink<'_>) -> ModelReply {
        let cwd = match call_cwd() {
            Ok(cwd) => cwd,
            Err(reply) => return reply,
        };
        if let Err(error) = std::fs::create_dir_all(&cwd) {
            return ModelReply::failure(
                super::CallErrorKind::Fatal,
                format!("cannot prepare call-cwd: {error}"),
            );
        }
        let Transport::Subprocess { argv, env, stdin } = &prepared.transport else {
            return ModelReply::failure(
                super::CallErrorKind::Fatal,
                "claude calls run as a subprocess",
            );
        };
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let group = prepared.input.model.quota_group();
        let output = match run_with_timeout_env(
            &argv[0],
            &argv[1..],
            stdin.as_deref(),
            &cwd,
            prepared.input.timeout(),
            Some(&group),
            &env,
        ) {
            Ok(output) => output,
            Err(detail) => return ModelReply::transport_failure(detail),
        };
        match parsed_with_stderr(&output.stdout, &output.stderr, sink.out) {
            Ok(value) => {
                let mut reply =
                    with_stderr_detail(reply::parse_claude_reply(&value), &output.stderr);
                let reported = std::mem::take(&mut reply.cost);
                reply.cost = cost_text(prepared.input.profile.price, &reply.usage, Some(reported));
                reply
            }
            Err(reply) => reply,
        }
    }
}

#[cfg(test)]
mod tests;
