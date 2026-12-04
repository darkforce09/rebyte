//! Tool-wide default of every tuning field: the bottom layer every profile starts from.

use super::tuning::Profile;
use super::values::{
    AGENT_PAGE, AGENT_SYSTEM, ChildPool, Clips, Concurrency, Examples, HEADER_PAGE,
    HeaderCompaction, OutputCap, PAGE, Price, PromptCache, QuotaGroup, RateLimits, RetryStyle,
    SYSTEM, SessionMode, SystemPlacement, ToolGuard, WarmSession,
};

/// Defaults a provider, model or effort overrides only where it differs.
pub const GLOBAL: Profile = Profile {
    timeout_secs: 2400,
    max_output_tokens: OutputCap::BackendDefault,
    transport_backoff_secs: &[],

    system: SYSTEM,
    system_placement: SystemPlacement::SystemField,
    agent_system: AGENT_SYSTEM,
    page: PAGE,
    agent_page: AGENT_PAGE,
    header_page: HEADER_PAGE,
    prepend: &[],
    tool_guard: ToolGuard::Off,
    system_in_agent_mode: true,
    cache_split: false,
    prompt_cache: PromptCache::BackendDefault,
    header_compaction: HeaderCompaction::Auto {
        max_lines: 80,
        max_bytes: 2500,
    },
    examples: Examples {
        small: 1,
        large: 2,
        large_from_bytes: 512,
        agent: 3,
        min_similarity: 0.55,
    },
    retry: RetryStyle::StatelessFull,
    header_retry: RetryStyle::SessionFeedback,
    clips: Clips {
        handoff_draft_chars: 1600,
        handoff_feedback_chars: 1800,
        retry_code_chars: 4000,
    },

    session: SessionMode::None,
    warm_session: WarmSession::Reuse {
        max_functions: 6,
        idle_ttl_secs: 240,
        cross_unit: false,
        max_context_tokens: 90_000,
    },
    child_pool: ChildPool::Off,

    quota_group: QuotaGroup::Provider,
    max_concurrent: Concurrency::Unbounded,
    outage_after_failures: 2,
    rate_limits: RateLimits::Unlimited,
    max_pacing_wait_secs: 300,

    price: Price::NotRecorded,
};
