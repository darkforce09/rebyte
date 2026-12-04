//! Muse CLI (`muse exec`): provider defaults and model table. Everything not set here comes
//! from `catalog::GLOBAL`.

use crate::engines::llm::catalog::{
    Effort, MUSE_AGENT_GUARD, MUSE_CODE_BLOCKS_GUARD, Model, Price, RetryStyle, SessionMode,
    SystemPlacement, ToolGuard, Tuning, WarmSession,
};

/// Contributor-tier USD prices per million tokens, used to estimate the cost of a call.
pub(in crate::engines::llm::providers) const CONTRIBUTOR_PRICE: Price = Price::PerMillionTokens {
    input: 0.10,
    cached_input: 0.01,
    output: 0.20,
};

/// Where `muse` differs from the global defaults.
pub(crate) const DEFAULTS: Tuning = Tuning {
    transport_backoff_secs: Some(&[5, 15, 45]),
    system_placement: Some(SystemPlacement::FirstTurnText),
    system_in_agent_mode: Some(false),
    tool_guard: Some(ToolGuard::Appended {
        code_blocks: MUSE_CODE_BLOCKS_GUARD,
        agent: MUSE_AGENT_GUARD,
    }),
    session: Some(SessionMode::Resume),
    warm_session: Some(WarmSession::Off),
    retry: Some(RetryStyle::SessionFeedback),
    price: Some(CONTRIBUTOR_PRICE),
    ..Tuning::INHERIT
};

/// Models `muse` serves, with the efforts each accepts.
pub(crate) const MODELS: &[Model] = &[Model {
    name: "spark-1.3",
    backend_id: "muse-spark-1.3-contributor",
    tuning: Tuning::INHERIT,
    efforts: &[
        (Effort::Low, Tuning::INHERIT),
        (Effort::Medium, Tuning::INHERIT),
        (Effort::High, Tuning::INHERIT),
    ],
}];
