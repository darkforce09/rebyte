//! Muse Messages API over HTTPS: provider defaults and model table. Everything not set here
//! comes from `catalog::GLOBAL`.

use super::super::muse::CONTRIBUTOR_PRICE;
use crate::engines::llm::catalog::{Effort, Model, OutputCap, RetryStyle, SessionMode, Tuning};

/// Where `muse-api` differs from the global defaults.
pub(crate) const DEFAULTS: Tuning = Tuning {
    max_output_tokens: Some(OutputCap::Tokens(16384)),
    session: Some(SessionMode::History { turns: None }),
    retry: Some(RetryStyle::SessionFeedback),
    price: Some(CONTRIBUTOR_PRICE),
    ..Tuning::INHERIT
};

/// Models `muse-api` serves, with the efforts each accepts.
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
