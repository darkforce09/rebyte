//! Uniform reply types, token usage, error classification, prompt modes, and the reply
//! helpers every provider shares.

/// Structured classification of model-call errors so the harness can distinguish
/// single-function output truncation from provider outages and quota exhaustion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CallErrorKind {
    #[default]
    None,
    /// Single-function output hit max_tokens / output token limit (NOT a provider outage).
    MaxOutputTokens,
    /// Quota, 5-hour cap, or rate limit exhausted.
    QuotaExceeded,
    /// Subprocess timed out or was aborted by an active stop signal.
    TimedOut,
    /// Transport / transient backend error / unparseable output.
    Transient,
    /// Fatal configuration / auth / unknown-model error.
    Fatal,
}

impl CallErrorKind {
    /// Stored `calls.error_kind` string; `None` for a call without error.
    pub fn stored(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::MaxOutputTokens => Some("max-output-tokens"),
            Self::QuotaExceeded => Some("quota-exceeded"),
            Self::TimedOut => Some("timed-out"),
            Self::Transient => Some("transient"),
            Self::Fatal => Some("fatal"),
        }
    }
}

/// Selects the system/turn framing guard for a model call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PromptMode {
    /// Standard code-generation call: emit only fenced `// UNIT` / `// HEADER` cpp blocks.
    #[default]
    CodeBlocksOnly,
    /// Interactive agent session: allow fenced ```tool JSON blocks plus ```cpp blocks.
    AgentToolLoop,
}

/// Token usage of one model call, in a uniform shape across every backend.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

/// Uniform result of one model call across every caller backend.
#[derive(Debug, Clone, Default)]
pub struct ModelReply {
    pub result: String,
    pub is_error: bool,
    pub error_kind: CallErrorKind,
    pub session: Option<String>,
    pub seconds: f64,
    pub usage: Usage,
    pub thinking_tokens: u64,
    pub cost: String,
    pub model: Option<String>,
    /// What the call sent, set by `providers::call`.
    pub sent: Option<Box<super::SentCall>>,
}

impl ModelReply {
    /// An error reply of `kind` carrying `detail`.
    pub fn failure(kind: CallErrorKind, detail: impl Into<String>) -> Self {
        Self {
            result: detail.into(),
            is_error: true,
            error_kind: kind,
            ..Self::default()
        }
    }

    /// The reply of a transport that failed with `detail`: timed out when it timed out or was
    /// stopped, transient otherwise.
    pub fn transport_failure(detail: String) -> Self {
        let kind = if detail.contains("timed out") || detail.contains("stopped") {
            CallErrorKind::TimedOut
        } else {
            CallErrorKind::Transient
        };
        Self::failure(kind, detail)
    }
}

/// Writes raw stdout to `out` and parses it as a JSON object; otherwise a transient error reply
/// with the output, stderr, or a note that both were empty.
#[allow(clippy::result_large_err)]
pub(in crate::engines::llm::providers) fn parsed_with_stderr(
    raw: &str,
    stderr: &str,
    out: &std::path::Path,
) -> Result<serde_json::Value, ModelReply> {
    let _ = std::fs::write(out, raw);
    match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(value @ serde_json::Value::Object(_)) => Ok(value),
        _ => {
            let trimmed = raw.trim();
            let detail = if !trimmed.is_empty() {
                trimmed.chars().take(2000).collect()
            } else if !stderr.trim().is_empty() {
                stderr.trim().chars().take(2000).collect()
            } else {
                "empty output from model command".to_string()
            };
            Err(ModelReply::failure(CallErrorKind::Transient, detail))
        }
    }
}

/// Fills an empty error text from the child's stderr (first 2,000 characters).
pub(in crate::engines::llm::providers) fn with_stderr_detail(
    mut reply: ModelReply,
    stderr: &str,
) -> ModelReply {
    if reply.is_error && reply.result.trim().is_empty() && !stderr.trim().is_empty() {
        reply.result = stderr.trim().chars().take(2000).collect();
    }
    reply
}

/// Cost text of a call under `price`: the backend's `reported` figure, an estimate from token
/// counts (empty when no tokens were used), `0.000000` when free, or empty.
pub(in crate::engines::llm::providers) fn cost_text(
    price: crate::engines::llm::catalog::Price,
    usage: &Usage,
    reported: Option<String>,
) -> String {
    use crate::engines::llm::catalog::Price;
    match price {
        Price::Reported => reported.unwrap_or_default(),
        Price::PerMillionTokens {
            input,
            cached_input,
            output,
        } => {
            if usage.input == 0 && usage.output == 0 {
                return String::new();
            }
            let uncached = usage.input.saturating_sub(usage.cache_read) as f64;
            let est = uncached * input * 1e-6
                + usage.cache_read as f64 * cached_input * 1e-6
                + usage.output as f64 * output * 1e-6;
            format!("{:.6}", (est * 1e6).round() / 1e6)
        }
        Price::Free => "0.000000".to_string(),
        Price::NotRecorded => String::new(),
    }
}
