//! Claude Code CLI (`claude -p`): provider defaults and model table. Everything not set here
//! comes from `catalog::GLOBAL`.

use crate::engines::llm::catalog::{
    Effort, Model, Price, PromptCache, RetryStyle, SessionMode, Tuning,
};

/// Where `claude` differs from the global defaults.
pub(crate) const DEFAULTS: Tuning = Tuning {
    cache_split: Some(true),
    prompt_cache: Some(PromptCache::FiveMinutes),
    session: Some(SessionMode::Resume),
    retry: Some(RetryStyle::SessionFeedback),
    price: Some(Price::Reported),
    ..Tuning::INHERIT
};

/// Haiku and Sonnet answer a function page in well under two minutes, so a call still open
/// after five is hung; the short limit frees its worker slot.
const FAST_MODEL: Tuning = Tuning {
    timeout_secs: Some(300),
    ..Tuning::INHERIT
};

/// Models `claude` serves, with the efforts each accepts.
pub(crate) const MODELS: &[Model] = &[
    Model {
        name: "haiku",
        backend_id: "haiku",
        tuning: FAST_MODEL,
        efforts: &[
            (Effort::Low, Tuning::INHERIT),
            (Effort::Medium, Tuning::INHERIT),
            (Effort::High, Tuning::INHERIT),
        ],
    },
    Model {
        name: "sonnet",
        backend_id: "sonnet",
        tuning: FAST_MODEL,
        efforts: &[
            (Effort::Low, Tuning::INHERIT),
            (Effort::Medium, Tuning::INHERIT),
            (Effort::High, Tuning::INHERIT),
        ],
    },
    Model {
        name: "opus",
        backend_id: "opus",
        tuning: Tuning::INHERIT,
        efforts: &[
            (Effort::Low, Tuning::INHERIT),
            (Effort::Medium, Tuning::INHERIT),
            (Effort::High, Tuning::INHERIT),
            (Effort::XHigh, Tuning::INHERIT),
        ],
    },
    Model {
        name: "fable",
        backend_id: "fable",
        tuning: Tuning::INHERIT,
        efforts: &[
            (Effort::Low, Tuning::INHERIT),
            (Effort::Medium, Tuning::INHERIT),
            (Effort::High, Tuning::INHERIT),
            (Effort::XHigh, Tuning::INHERIT),
        ],
    },
];
