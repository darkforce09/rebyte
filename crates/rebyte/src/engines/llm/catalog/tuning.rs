//! `Tuning` (one layer's overrides) and `Profile` (fully resolved settings), generated from one
//! field list so the two can never disagree.

use serde::Serialize;
use serde_json::Value;

use super::values::{
    ChildPool, Clips, Concurrency, Examples, HeaderCompaction, OutputCap, Price, PromptCache,
    PromptRef, QuotaGroup, RateLimits, RetryStyle, SessionMode, SystemPlacement, ToolGuard,
    WarmSession,
};

/// Catalog layer that supplied a resolved value; later layers win.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    Global,
    Provider,
    Model,
    Effort,
}

impl Layer {
    /// Lowercase name of the layer.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Provider => "provider",
            Self::Model => "model",
            Self::Effort => "effort",
        }
    }
}

/// One resolved field with the layer it came from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FieldSource {
    pub name: &'static str,
    pub layer: Layer,
    pub value: Value,
}

macro_rules! tuning_fields {
    ($( $(#[$doc:meta])* $field:ident : $ty:ty, )*) => {
        /// Overrides of one catalog layer; a `None` field keeps the value of the layer below.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct Tuning {
            $( $(#[$doc])* pub $field: Option<$ty>, )*
        }

        impl Tuning {
            /// Overrides nothing.
            pub const INHERIT: Self = Self { $( $field: None, )* };
        }

        /// Settings of one provider + model + effort with every field resolved.
        #[derive(Debug, Clone, Copy, PartialEq, Serialize)]
        pub struct Profile {
            $( $(#[$doc])* pub $field: $ty, )*
        }

        impl Profile {
            /// This profile with every field `layer` sets replaced.
            pub const fn overlay(mut self, layer: &Tuning) -> Self {
                $( if let Some(value) = layer.$field { self.$field = value; } )*
                self
            }

            /// Every field in declaration order with its value and the layer in `sources`.
            pub fn field_sources(&self, sources: &Sources) -> Vec<FieldSource> {
                vec![ $( FieldSource {
                    name: stringify!($field),
                    layer: sources.$field,
                    value: serde_json::to_value(self.$field).unwrap_or(Value::Null),
                }, )* ]
            }
        }

        /// The layer each resolved field came from.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct Sources {
            $( pub $field: Layer, )*
        }

        impl Sources {
            /// Every field from [`Layer::Global`].
            pub const GLOBAL: Self = Self { $( $field: Layer::Global, )* };

            /// Marks every field `tuning` sets as coming from `layer`.
            pub fn record(&mut self, tuning: &Tuning, layer: Layer) {
                $( if tuning.$field.is_some() { self.$field = layer; } )*
            }
        }
    };
}

tuning_fields! {
    // Request.
    /// Wall-clock limit of one call.
    timeout_secs: u64,
    /// Reply-token cap sent with the request.
    max_output_tokens: OutputCap,
    /// Waits between transport retries inside the provider; empty means no retry.
    transport_backoff_secs: &'static [u64],

    // Prompt.
    /// System prompt of code-block calls.
    system: PromptRef,
    /// Where the system prompt travels.
    system_placement: SystemPlacement,
    /// System prompt of agent calls.
    agent_system: PromptRef,
    /// Function page template.
    page: PromptRef,
    /// Agent session page template.
    agent_page: PromptRef,
    /// Class-header page template.
    header_page: PromptRef,
    /// Fragments put in front of the function page and the class-header page.
    prepend: &'static [PromptRef],
    /// Reply-format guard appended after the prompt.
    tool_guard: ToolGuard,
    /// Whether agent calls carry a system prompt.
    system_in_agent_mode: bool,
    /// Whether the page's static prefix is moved into the system prompt so the backend caches it.
    cache_split: bool,
    /// Lifetime of the backend's prompt cache.
    prompt_cache: PromptCache,
    /// When the class header on the page is compacted.
    header_compaction: HeaderCompaction,
    /// Few-shot examples on the function page.
    examples: Examples,
    /// What a retry inside one step sends.
    retry: RetryStyle,
    /// What a retry of the class-header call sends.
    header_retry: RetryStyle,
    /// Character limits of quoted drafts and feedback.
    clips: Clips,

    // Session.
    /// How a conversation continues across turns.
    session: SessionMode,
    /// Reuse of one session across sibling functions of a unit.
    warm_session: WarmSession,
    /// Live backend processes kept between turns of a session.
    child_pool: ChildPool,

    // Limits.
    /// Pool whose consecutive failures pause every call that shares it.
    quota_group: QuotaGroup,
    /// Calls allowed in flight at once.
    max_concurrent: Concurrency,
    /// Consecutive failed calls that pause the quota group.
    outage_after_failures: u32,
    /// Client-side request pacing.
    rate_limits: RateLimits,
    /// Longest total pacing wait of one call before it fails.
    max_pacing_wait_secs: u64,

    // Price.
    /// Where the cost of a call comes from.
    price: Price,
}
