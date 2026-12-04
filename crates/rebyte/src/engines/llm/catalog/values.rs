//! Value types of the tuning fields: prompt handles and the small enums each setting takes.

use serde::Serialize;
use serde::ser::{SerializeStruct, Serializer};

use crate::engines::llm::example_retrieval::sha256_hex;
use crate::engines::llm::prompts;

/// Handle to a prompt constant compiled into the binary. Serialises as its name and the
/// SHA-256 of its text, so a profile hash changes whenever the text changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PromptRef {
    pub name: &'static str,
    pub text: &'static str,
}

impl PromptRef {
    /// SHA-256 of the prompt text as lowercase hex.
    pub fn text_sha256(&self) -> String {
        sha256_hex(self.text)
    }
}

impl Serialize for PromptRef {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("PromptRef", 2)?;
        state.serialize_field("name", self.name)?;
        state.serialize_field("sha256", &self.text_sha256())?;
        state.end()
    }
}

/// System prompt of code-block calls.
pub const SYSTEM: PromptRef = PromptRef {
    name: "SYSTEM",
    text: prompts::SYSTEM,
};
/// System prompt of tool-using agent calls.
pub const AGENT_SYSTEM: PromptRef = PromptRef {
    name: "AGENT_SYSTEM",
    text: prompts::AGENT_SYSTEM,
};
/// Function page template.
pub const PAGE: PromptRef = PromptRef {
    name: "PAGE",
    text: prompts::PAGE,
};
/// Agent session page template.
pub const AGENT_PAGE: PromptRef = PromptRef {
    name: "AGENT_PAGE",
    text: prompts::AGENT_PAGE,
};
/// Class-header page template.
pub const HEADER_PAGE: PromptRef = PromptRef {
    name: "HEADER_PAGE",
    text: prompts::HEADER_PAGE,
};
/// `agy` reply-format guard on code-block calls.
pub const AGY_CODE_BLOCKS_GUARD: PromptRef = PromptRef {
    name: "AGY_CODE_BLOCKS_GUARD",
    text: prompts::AGY_CODE_BLOCKS_GUARD,
};
/// `agy` reply-format guard on agent calls.
pub const AGY_AGENT_GUARD: PromptRef = PromptRef {
    name: "AGY_AGENT_GUARD",
    text: prompts::AGY_AGENT_GUARD,
};
/// `muse` reply-format guard on code-block calls.
pub const MUSE_CODE_BLOCKS_GUARD: PromptRef = PromptRef {
    name: "MUSE_CODE_BLOCKS_GUARD",
    text: prompts::MUSE_CODE_BLOCKS_GUARD,
};
/// `muse` reply-format guard on agent calls.
pub const MUSE_AGENT_GUARD: PromptRef = PromptRef {
    name: "MUSE_AGENT_GUARD",
    text: prompts::MUSE_AGENT_GUARD,
};
/// Decompiler-to-MSVC checklist for small models, prepended to the function page.
pub const GEMMA_GUIDE: PromptRef = PromptRef {
    name: "GEMMA_GUIDE",
    text: prompts::GEMMA_GUIDE,
};

/// Cap on reply tokens sent with the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputCap {
    /// No cap is sent; the backend's own limit applies.
    BackendDefault,
    Tokens(u32),
}

/// Reply-format guard appended after the prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolGuard {
    Off,
    /// `code_blocks` after code-block prompts, `agent` after agent prompts.
    Appended {
        code_blocks: PromptRef,
        agent: PromptRef,
    },
}

/// Where the system prompt travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemPlacement {
    /// In the backend's own system field.
    SystemField,
    /// In front of the user text of a conversation's first turn.
    FirstTurnText,
}

/// Lifetime the backend keeps a cached prompt prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptCache {
    BackendDefault,
    FiveMinutes,
    OneHour,
}

/// When the class header on the function page is cut down to the parts the function uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HeaderCompaction {
    Always,
    /// Only headers longer than `max_lines` lines or `max_bytes` bytes.
    Auto {
        max_lines: u32,
        max_bytes: u32,
    },
}

/// Few-shot examples of verified functions added to the function page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Examples {
    /// Examples for functions under `large_from_bytes`.
    pub small: u32,
    /// Examples for functions of `large_from_bytes` or more.
    pub large: u32,
    pub large_from_bytes: u64,
    /// Examples on the agent session page, at any size.
    pub agent: u32,
    /// Lowest similarity score an example may have.
    pub min_similarity: f32,
}

/// What a retry inside one step sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RetryStyle {
    /// Only the checker feedback, into the open session.
    SessionFeedback,
    /// The full page plus the last draft and its feedback, as a fresh single turn.
    StatelessFull,
}

/// Character limits of the texts quoted back to the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Clips {
    /// Previous step's draft in the step handoff summary (leading characters).
    pub handoff_draft_chars: u32,
    /// Previous step's checker feedback in the step handoff summary (leading characters).
    pub handoff_feedback_chars: u32,
    /// Last draft in a stateless retry (trailing characters).
    pub retry_code_chars: u32,
}

/// How a conversation continues across turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionMode {
    /// Every turn stands alone.
    None,
    /// The backend keeps the conversation and is given its session id.
    Resume,
    /// The client replays earlier turns with each request: the last `turns` messages (a user
    /// turn and a reply are two), or all when `None`.
    History { turns: Option<u32> },
}

/// Reuse of one session for consecutive first tries of sibling functions in a unit
/// (and optionally across consecutive units on the same worker thread).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WarmSession {
    Off,
    Reuse {
        max_functions: u32,
        idle_ttl_secs: u64,
        /// Carry a live session across consecutive units on the same worker thread
        /// (amortizing heavy provider harness prefixes across small units).
        cross_unit: bool,
        /// Rotate the session once the last turn's context tokens reach this cap (`0` = unlimited).
        max_context_tokens: u64,
    },
}

/// Live backend processes kept between turns so a continued session skips the process start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChildPool {
    /// Every turn starts its own process.
    Off,
    /// Up to `max_live` idle processes, each dropped after `idle_ttl_secs` unused.
    Keep { max_live: u32, idle_ttl_secs: u64 },
}

/// Pool whose consecutive failures pause all calls that share it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum QuotaGroup {
    /// The provider's own id.
    Provider,
    Named(&'static str),
}

/// Number of calls to one provider allowed in flight at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Concurrency {
    Unbounded,
    At(u32),
}

/// Client-side pacing of requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RateLimits {
    Unlimited,
    Paced {
        requests_per_minute: u32,
        tokens_per_minute: u32,
        requests_per_day: u32,
    },
    /// Every model of a fallback chain is paced by its own limits.
    PacedPerChainModel,
}

/// Where the cost of a call comes from.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Price {
    /// The backend reports the cost of each call.
    Reported,
    /// Estimated from token counts at these USD prices per million tokens.
    PerMillionTokens {
        input: f64,
        cached_input: f64,
        output: f64,
    },
    /// Calls cost nothing.
    Free,
    /// No cost is recorded.
    NotRecorded,
}

impl Concurrency {
    /// The most calls in flight, or `None` when unbounded.
    pub const fn cap(self) -> Option<usize> {
        match self {
            Self::Unbounded => None,
            Self::At(count) => Some(count as usize),
        }
    }
}

impl HeaderCompaction {
    /// Whether `header` (already trimmed) is compacted on the page.
    pub fn applies_to(self, header: &str) -> bool {
        match self {
            Self::Always => true,
            Self::Auto {
                max_lines,
                max_bytes,
            } => header.len() > max_bytes as usize || header.lines().count() > max_lines as usize,
        }
    }
}

impl Examples {
    /// Examples on the function page of a function of `size` bytes.
    pub fn for_function(self, size: u64) -> usize {
        if size >= self.large_from_bytes {
            self.large as usize
        } else {
            self.small as usize
        }
    }
}

/// `page` with each of `fragments` in front of it, separated by blank lines.
pub fn prepended(fragments: &[PromptRef], page: String) -> String {
    if fragments.is_empty() {
        return page;
    }
    let mut out = String::new();
    for fragment in fragments {
        out.push_str(fragment.text);
        out.push_str("\n\n");
    }
    out.push_str(&page);
    out
}
