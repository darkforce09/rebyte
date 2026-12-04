//! Antigravity CLI (`agy`): provider defaults and model table. The effort is part of the model
//! id `agy` is sent (`gemini-4-hydrogen-low`). Everything not set here comes from
//! `catalog::GLOBAL`.

use crate::engines::llm::catalog::{
    AGY_AGENT_GUARD, AGY_CODE_BLOCKS_GUARD, ChildPool, Concurrency, Effort, Model, QuotaGroup,
    RetryStyle, SessionMode, SystemPlacement, ToolGuard, Tuning, WarmSession,
};

/// Effort-specific call timeouts preventing runaway thinking stragglers from pinning worker slots.
const LOW_TIMEOUT: Tuning = Tuning {
    timeout_secs: Some(180),
    ..Tuning::INHERIT
};
const MEDIUM_TIMEOUT: Tuning = Tuning {
    timeout_secs: Some(240),
    ..Tuning::INHERIT
};
const HIGH_TIMEOUT: Tuning = Tuning {
    timeout_secs: Some(300),
    ..Tuning::INHERIT
};
const XHIGH_TIMEOUT: Tuning = Tuning {
    timeout_secs: Some(360),
    ..Tuning::INHERIT
};

/// Where `agy` differs from the global defaults.
pub(crate) const DEFAULTS: Tuning = Tuning {
    system_placement: Some(SystemPlacement::FirstTurnText),
    system_in_agent_mode: Some(false),
    tool_guard: Some(ToolGuard::Appended {
        code_blocks: AGY_CODE_BLOCKS_GUARD,
        agent: AGY_AGENT_GUARD,
    }),
    session: Some(SessionMode::Resume),
    warm_session: Some(WarmSession::Reuse {
        max_functions: 12,
        idle_ttl_secs: 240,
        cross_unit: true,
        max_context_tokens: 115_000,
    }),
    child_pool: Some(ChildPool::Keep {
        max_live: 12,
        idle_ttl_secs: 120,
    }),
    retry: Some(RetryStyle::SessionFeedback),
    quota_group: Some(QuotaGroup::Named("agy-gemini")),
    max_concurrent: Some(Concurrency::At(12)),
    ..Tuning::INHERIT
};

/// Claude models served through `agy` draw on a quota of their own.
const CLAUDE_QUOTA: Tuning = Tuning {
    quota_group: Some(QuotaGroup::Named("agy-claude")),
    ..Tuning::INHERIT
};

/// Models `agy` serves, with the efforts each accepts.
pub(crate) const MODELS: &[Model] = &[
    Model {
        name: "gemini-4-hydrogen",
        backend_id: "gemini-4-hydrogen",
        tuning: Tuning::INHERIT,
        efforts: &[
            (Effort::Low, LOW_TIMEOUT),
            (Effort::Medium, MEDIUM_TIMEOUT),
            (Effort::High, HIGH_TIMEOUT),
            (Effort::XHigh, XHIGH_TIMEOUT),
        ],
    },
    Model {
        name: "gemini-4-neon",
        backend_id: "gemini-4-neon",
        tuning: Tuning::INHERIT,
        efforts: &[
            (Effort::Low, LOW_TIMEOUT),
            (Effort::Medium, MEDIUM_TIMEOUT),
            (Effort::High, HIGH_TIMEOUT),
            (Effort::XHigh, XHIGH_TIMEOUT),
        ],
    },
    Model {
        name: "gemini-4-carbon",
        backend_id: "gemini-4-carbon",
        tuning: Tuning::INHERIT,
        efforts: &[
            (Effort::Low, LOW_TIMEOUT),
            (Effort::Medium, MEDIUM_TIMEOUT),
            (Effort::High, HIGH_TIMEOUT),
        ],
    },
    Model {
        name: "claude-sonnet-5-5",
        backend_id: "claude-sonnet-5-5",
        tuning: CLAUDE_QUOTA,
        efforts: &[
            (Effort::Low, Tuning::INHERIT),
            (Effort::Medium, Tuning::INHERIT),
            (Effort::High, Tuning::INHERIT),
        ],
    },
    Model {
        name: "claude-opus-5-5",
        backend_id: "claude-opus-5-5",
        tuning: CLAUDE_QUOTA,
        efforts: &[
            (Effort::Low, Tuning::INHERIT),
            (Effort::Medium, Tuning::INHERIT),
            (Effort::High, Tuning::INHERIT),
        ],
    },
];
