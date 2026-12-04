//! Compiled model catalog: providers, models and efforts, four-layer tuning resolution
//! (global, provider, model, effort) into a `Profile`, and ladders checked against it.

mod default_ladders;
mod error;
mod global;
mod ids;
mod ladder;
mod model;
mod resolve;
mod tuning;
mod values;

pub use default_ladders::default_pipeline;
pub use error::CatalogError;
pub use global::GLOBAL;
pub use ids::{Effort, ProviderId};
pub use ladder::{
    AgentStage, HeaderStage, Ladder, LadderSelection, LadderStep, MAX_SAMPLES, SINGLE_MODEL_TRIES,
    active_pipeline, ladder, ladders,
};
pub use model::{Model, ModelRef};
pub use resolve::{backend_quota_group, resolve, resolve_with_sources};
pub use tuning::{FieldSource, Layer, Profile, Sources, Tuning};
pub use values::{
    AGENT_PAGE, AGENT_SYSTEM, AGY_AGENT_GUARD, AGY_CODE_BLOCKS_GUARD, ChildPool, Clips,
    Concurrency, Examples, GEMMA_GUIDE, HEADER_PAGE, HeaderCompaction, MUSE_AGENT_GUARD,
    MUSE_CODE_BLOCKS_GUARD, OutputCap, PAGE, Price, PromptCache, PromptRef, QuotaGroup, RateLimits,
    RetryStyle, SYSTEM, SessionMode, SystemPlacement, ToolGuard, WarmSession, prepended,
};

#[cfg(test)]
mod tests;
