//! Typed model-call records converted from `rebyte.db` (`rebyte_storage::CallRecord`).

use serde::Serialize;

use crate::number_text::parse_hex;

/// Parsed model-call history row from `calls`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallRow {
    pub id: i64,
    pub logged_at: i64,
    pub class: String,
    pub address: String,
    pub addr: Option<u64>,
    pub bytes: Option<i64>,
    pub level: String,
    pub try_no: Option<i64>,
    pub model: String,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub cache_read: Option<i64>,
    pub cache_write: Option<i64>,
    pub cost_usd: Option<f64>,
    pub model_seconds: Option<f64>,
    pub check_seconds: Option<f64>,
    pub outcome: String,
    pub identical_bytes: Option<i64>,
    pub unit_bytes: Option<i64>,
    pub runs: Option<i64>,
    pub coverage: Option<f64>,
    pub provider: Option<String>,
    pub effort: Option<String>,
    pub ladder: Option<String>,
    pub step_index: Option<i64>,
    pub run_seq: Option<i64>,
    pub session_kind: Option<String>,
    pub error_kind: Option<String>,
    pub thinking_tokens: Option<i64>,
    pub sample_index: Option<i64>,
    pub accepted: Option<bool>,
}

/// Typed recent model-call entry exposed in snapshots and dashboard feeds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RecentCall {
    pub class: String,
    pub address: String,
    pub addr: Option<u64>,
    pub area: Option<String>,
    pub stem: Option<String>,
    pub bytes: Option<i64>,
    pub level: String,
    #[serde(rename = "try")]
    pub try_no: Option<i64>,
    pub model: String,
    pub outcome: String,
    pub logged_at: i64,
}

impl From<rebyte_storage::CallRecord> for CallRow {
    fn from(rec: rebyte_storage::CallRecord) -> Self {
        let address_text = if !rec.address_text.is_empty() {
            rec.address_text
        } else {
            rec.address
                .map(rebyte_storage::format_hex_addr)
                .unwrap_or_default()
        };
        let addr = rec.address.or_else(|| parse_hex(&address_text));
        Self {
            id: rec.id.unwrap_or(0),
            logged_at: rec.logged_at,
            class: rec.class,
            address: address_text,
            addr,
            bytes: rec.bytes.and_then(|b| i64::try_from(b).ok()),
            level: rec.level,
            try_no: rec.try_no,
            model: rec.model,
            input_tokens: rec.input_tokens,
            output_tokens: rec.output_tokens,
            cache_read: rec.cache_read_tokens,
            cache_write: rec.cache_write_tokens,
            cost_usd: rec.cost_usd,
            model_seconds: rec.model_seconds,
            check_seconds: rec.check_seconds,
            outcome: rec.outcome,
            identical_bytes: rec.identical_bytes,
            unit_bytes: rec.unit_bytes,
            runs: rec.runs,
            coverage: rec.coverage,
            provider: rec.provider,
            effort: rec.effort,
            ladder: rec.ladder,
            step_index: rec.step_index,
            run_seq: rec.run_seq,
            session_kind: rec.session_kind,
            error_kind: rec.error_kind,
            thinking_tokens: rec.thinking_tokens,
            sample_index: rec.sample_index,
            accepted: rec.accepted,
        }
    }
}
