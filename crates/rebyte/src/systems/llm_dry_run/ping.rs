//! `llm ping`: one tiny real call through a provider's `prepare` and `execute`, touching no
//! database row and no function state.

use crate::engines::llm::catalog::ModelRef;
use crate::engines::llm::providers::{self as callers, CallRequest, CallSink, PromptMode};

/// User text of a ping call.
const PING_TEXT: &str = "Reply with the single word pong and nothing else.";

/// Result of one ping call.
#[derive(Debug, Clone)]
pub struct PingReport {
    pub text: String,
    pub succeeded: bool,
}

/// Sends one tiny call to `model` (`provider/model[:effort]`) and renders the reply, token
/// counts, latency and cost. The raw reply goes to a temporary file that is removed afterwards.
pub fn ping(model: &str) -> Result<PingReport, crate::Error> {
    let model = ModelRef::parse(model).map_err(|error| crate::Error::Service(error.to_string()))?;
    let tmp = rebyte_core::workspace::http_tmp_dir()?;
    let folder = tmp.join(format!("llm-ping-{}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|source| crate::Error::Io {
        op: "creating",
        path: folder.clone(),
        source,
    })?;
    let out = folder.join("reply-01.json");
    let reply = callers::call(
        &CallRequest::new(model, PromptMode::CodeBlocksOnly, PING_TEXT, None),
        &CallSink { out: &out },
    );
    let _ = std::fs::remove_dir_all(&folder);
    let usage = &reply.usage;
    let mut lines = vec![
        format!("model    {model} (backend `{}`)", model.backend_model()),
        format!("latency  {:.1} s", reply.seconds),
        format!(
            "tokens   input {}, output {}, cache read {}, cache write {}, thinking {}",
            usage.input, usage.output, usage.cache_read, usage.cache_write, reply.thinking_tokens
        ),
    ];
    if !reply.cost.is_empty() {
        lines.push(format!("cost     {} USD", reply.cost));
    }
    if let Some(served) = &reply.model {
        lines.push(format!("served   {served}"));
    }
    if reply.is_error {
        lines.push(format!(
            "error    {:?}: {}",
            reply.error_kind,
            reply.result.trim()
        ));
    } else {
        lines.push(format!("reply    {}", reply.result.trim()));
    }
    Ok(PingReport {
        text: lines.join("\n"),
        succeeded: !reply.is_error,
    })
}
