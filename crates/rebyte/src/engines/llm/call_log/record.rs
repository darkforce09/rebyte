//! The typed call record a model call produces and its conversion to the stored `calls` row
//! and `trace.db` texts.

use rebyte_core::{db_access as store, job_context as runtime};
use rebyte_storage::{TraceKind, TraceText};

/// Characters of an error reply kept in `calls.error_text` (the full text is in the trace).
const ERROR_TEXT_CHARS: usize = 2000;

/// Texts of one call, stored in `trace.db`; `None` (or empty) texts are not stored.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CallTexts {
    pub request: Option<String>,
    pub system: Option<String>,
    pub prompt: Option<String>,
    pub reply_raw: Option<String>,
    pub reply_text: Option<String>,
    pub feedback: Option<String>,
    pub candidate_source: Option<String>,
    pub candidate_header: Option<String>,
}

impl CallTexts {
    /// The non-empty texts as trace rows, in kind order.
    pub fn to_traces(&self) -> Vec<TraceText> {
        [
            (TraceKind::Request, &self.request),
            (TraceKind::System, &self.system),
            (TraceKind::Prompt, &self.prompt),
            (TraceKind::ReplyRaw, &self.reply_raw),
            (TraceKind::ReplyText, &self.reply_text),
            (TraceKind::Feedback, &self.feedback),
            (TraceKind::CandidateSource, &self.candidate_source),
            (TraceKind::CandidateHeader, &self.candidate_header),
        ]
        .into_iter()
        .filter_map(|(kind, text)| {
            text.as_deref()
                .filter(|text| !text.is_empty())
                .map(|text| TraceText::new(kind, text))
        })
        .collect()
    }
}

/// Typed model-call log row inserted into the SQLite `calls` table with its texts.
#[derive(Debug, Clone, Default)]
pub struct CallRecord {
    pub class: String,
    pub address: Option<u64>,
    pub bytes: Option<u64>,
    pub level: String,
    pub attempt: Option<i64>,
    pub model: String,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub cache_read_tokens: Option<u64>,
    pub cache_write_tokens: Option<u64>,
    pub session_cost_usd: Option<f64>,
    pub model_seconds: Option<f64>,
    pub check_seconds: Option<f64>,
    pub outcome: String,
    pub identical_bytes: Option<u64>,
    pub unit_bytes: Option<u64>,
    pub runs: Option<u64>,
    pub coverage: Option<f64>,
    pub provider: Option<String>,
    pub effort: Option<String>,
    pub ladder: Option<String>,
    /// 1-based ladder step.
    pub step_index: Option<u64>,
    /// Running attempt number of the function within its run.
    pub run_seq: Option<u64>,
    pub session_kind: Option<String>,
    pub error_kind: Option<String>,
    pub error_text: Option<String>,
    pub thinking_tokens: Option<u64>,
    pub prompt_chars: Option<u64>,
    pub profile_hash: Option<String>,
    pub prompt_hash: Option<String>,
    pub checker_digest: Option<String>,
    pub divergence_kind: Option<String>,
    pub sample_index: Option<u64>,
    pub accepted: Option<bool>,
    pub context_providers_json: Option<String>,
    pub match_pct: Option<f64>,
    pub difficulty: Option<f64>,
    pub diff_summary_json: Option<String>,
    pub texts: CallTexts,
}

fn to_i64(value: Option<u64>) -> Option<i64> {
    value.and_then(|v| i64::try_from(v).ok())
}

fn finite(value: Option<f64>) -> Option<f64> {
    value.filter(|v| v.is_finite())
}

/// The first `ERROR_TEXT_CHARS` characters of an error reply.
pub(super) fn clipped_error(text: &str) -> String {
    text.chars().take(ERROR_TEXT_CHARS).collect()
}

impl CallRecord {
    pub(super) fn to_storage(&self, worktree: &str) -> rebyte_storage::CallRecord {
        rebyte_storage::CallRecord {
            id: None,
            logged_at: store::unix_now(),
            worktree: worktree.to_string(),
            job_id: runtime::current_job_id(),
            class: self.class.clone(),
            address: self.address,
            address_text: self
                .address
                .map(|addr| format!("{addr:#x}"))
                .unwrap_or_default(),
            bytes: self.bytes,
            level: self.level.clone(),
            try_no: self.attempt,
            model: self.model.clone(),
            input_tokens: to_i64(self.input_tokens),
            output_tokens: to_i64(self.output_tokens),
            cache_read_tokens: to_i64(self.cache_read_tokens),
            cache_write_tokens: to_i64(self.cache_write_tokens),
            cost_usd: finite(self.session_cost_usd),
            model_seconds: finite(self.model_seconds),
            check_seconds: finite(self.check_seconds),
            outcome: self.outcome.clone(),
            identical_bytes: to_i64(self.identical_bytes),
            unit_bytes: to_i64(self.unit_bytes),
            runs: to_i64(self.runs),
            coverage: finite(self.coverage),
            provider: self.provider.clone(),
            effort: self.effort.clone(),
            ladder: self.ladder.clone(),
            step_index: to_i64(self.step_index),
            run_seq: to_i64(self.run_seq),
            session_kind: self.session_kind.clone(),
            error_kind: self.error_kind.clone(),
            error_text: self.error_text.clone(),
            thinking_tokens: to_i64(self.thinking_tokens),
            prompt_chars: to_i64(self.prompt_chars),
            profile_hash: self.profile_hash.clone(),
            prompt_hash: self.prompt_hash.clone(),
            checker_digest: self.checker_digest.clone(),
            divergence_kind: self.divergence_kind.clone(),
            sample_index: to_i64(self.sample_index),
            accepted: self.accepted,
            context_providers_json: self.context_providers_json.clone(),
            match_pct: finite(self.match_pct),
            difficulty: finite(self.difficulty),
            diff_summary_json: self.diff_summary_json.clone(),
        }
    }
}
