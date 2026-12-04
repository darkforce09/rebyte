//! Gemini model chains, free-tier rate limits, effort-suffix parsing, alias expansion, and the
//! `gemini-api` catalog entry (defaults and model table).

use crate::engines::llm::catalog::{
    GEMMA_GUIDE, HeaderCompaction, Model, Price, RateLimits, RetryStyle, SessionMode, Tuning,
};

/// Default step-1 workhorse model chain for `gemini-api`: load-balances across Flash-Lite models
/// before falling back to Gemma 4 workhorses once Flash-Lite quotas saturate.
pub(crate) const GEMINI_STEP1_CHAIN: &str =
    "gemini-3.5-flash-lite:low,gemini-3.1-flash-lite,gemma-4-31b-it,gemma-4-26b-a4b-it";

/// Default step-2 and header-writing escalation chain for `gemini-api`: rotates from the strongest
/// Gemini Flash models down through Flash-Lite and Gemma 4 workhorses.
pub(crate) const GEMINI_STEP2_CHAIN: &str = "gemini-4-hydrogen,gemini-3.8-flash,gemini-3.6-flash,\
gemini-3-flash-preview,gemini-2.5-flash,gemini-robotics-er-2-preview,\
gemini-3.5-flash-lite,gemini-3.1-flash-lite,gemini-2.5-flash-lite,\
gemma-4-31b-it,gemma-4-26b-a4b-it";

/// Base URL for Google Gemini `generateContent` REST endpoints.
pub(crate) const GEMINI_API_BASE: &str = "https://generativelanguage.googleapis.com/v1beta/models";

/// Free-tier rate limits for one Gemini or Gemma model in Google AI Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GeminiModelLimits {
    pub rpm: u64,
    pub tpm: u64,
    pub rpd: u64,
    /// Adjacent models in the same peer group are load-balanced by lowest 60-second TPM utilization.
    pub peer_group: u8,
}

/// Returns known Google AI Studio free-tier rate limits for `model`.
pub(crate) fn gemini_model_limits(model: &str) -> GeminiModelLimits {
    let (base, _) = split_gemini_model(model);
    match base {
        "gemma-4-31b-it" | "gemma-4-26b-a4b-it" => GeminiModelLimits {
            rpm: 30,
            tpm: 15_000,
            rpd: 14_400,
            peer_group: 3,
        },
        name if name.starts_with("gemma-") => GeminiModelLimits {
            rpm: 30,
            tpm: 15_000,
            rpd: 14_400,
            peer_group: 3,
        },
        "gemini-3.5-flash-lite" | "gemini-3.1-flash-lite" => GeminiModelLimits {
            rpm: 15,
            tpm: 250_000,
            rpd: 500,
            peer_group: 2,
        },
        "gemini-2.5-flash-lite" => GeminiModelLimits {
            rpm: 10,
            tpm: 250_000,
            rpd: 20,
            peer_group: 2,
        },
        _ => GeminiModelLimits {
            rpm: 5,
            tpm: 250_000,
            rpd: 20,
            peer_group: 1,
        },
    }
}

/// Splits an optional `:thinking_level` suffix (`:minimal`, `:low`, `:medium`, `:high`) from a model name.
pub(crate) fn split_gemini_model(model: &str) -> (&str, Option<&str>) {
    match model.split_once(':') {
        Some((name, effort)) => {
            let trimmed = effort.trim();
            (name.trim(), (!trimmed.is_empty()).then_some(trimmed))
        }
        None => (model.trim(), None),
    }
}

/// Expands a comma-separated model chain or shorthand alias into an ordered list of unique model names.
pub(crate) fn expand_gemini_models(spec: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in spec.split(',') {
        let item = raw.trim();
        if item.is_empty() {
            continue;
        }
        let expanded: Vec<&str> = match item {
            "gemma" | "gemma-4" => vec!["gemma-4-31b-it", "gemma-4-26b-a4b-it"],
            "flash-lite" => vec![
                "gemini-3.5-flash-lite",
                "gemini-3.1-flash-lite",
                "gemini-2.5-flash-lite",
            ],
            "flash" => vec![
                "gemini-4-hydrogen",
                "gemini-3.8-flash",
                "gemini-3.6-flash",
                "gemini-3-flash-preview",
                "gemini-2.5-flash",
                "gemini-robotics-er-2-preview",
            ],
            "tier-l1" | "auto-l1" => GEMINI_STEP1_CHAIN.split(',').collect(),
            "tier-l2" | "auto-l2" | "auto" => GEMINI_STEP2_CHAIN.split(',').collect(),
            other => vec![other],
        };
        for model in expanded {
            let model = model.trim().to_string();
            if !model.is_empty() && !out.contains(&model) {
                out.push(model);
            }
        }
    }
    if out.is_empty() {
        GEMINI_STEP1_CHAIN
            .split(',')
            .map(|m| m.trim().to_string())
            .collect()
    } else {
        out
    }
}

/// Where `gemini-api` differs from the global defaults.
pub(in crate::engines::llm) const DEFAULTS: Tuning = Tuning {
    timeout_secs: Some(180),
    prepend: Some(&[GEMMA_GUIDE]),
    header_compaction: Some(HeaderCompaction::Always),
    session: Some(SessionMode::History { turns: Some(12) }),
    retry: Some(RetryStyle::SessionFeedback),
    header_retry: Some(RetryStyle::StatelessFull),
    rate_limits: Some(RateLimits::PacedPerChainModel),
    price: Some(Price::Free),
    ..Tuning::INHERIT
};

/// Models `gemini-api` serves: fallback chains, each sent as its comma-separated chain and
/// tried in order until one model has quota left.
pub(in crate::engines::llm) const MODELS: &[Model] = &[
    Model {
        name: "tier-l1",
        backend_id: GEMINI_STEP1_CHAIN,
        tuning: Tuning::INHERIT,
        efforts: &[],
    },
    Model {
        name: "tier-l2",
        backend_id: GEMINI_STEP2_CHAIN,
        tuning: Tuning::INHERIT,
        efforts: &[],
    },
];
