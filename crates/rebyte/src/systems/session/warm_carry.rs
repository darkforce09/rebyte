//! Session execution modes and [`WarmCarry`] handoff state enabling zero-cold-start escalation
//! from one-shot model retries into an interactive tool-using agent session on the same model.

use crate::engines::llm::catalog::{ModelRef, Profile, WarmSession};
use crate::engines::llm::providers::PromptMode;
use rebyte_core::number_text::{head, tail};

/// Execution mode of one unified LLM session turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionMode {
    /// Non-interactive code-block-only retry mode (`model_loop`).
    OneShot,
    /// Interactive multi-turn tool-calling mode (`agent_session`).
    ToolAgent {
        /// Hard upper bound on total turns (check turns + read-only inspect turns).
        max_turns: u64,
        /// Maximum checker executions allowed in the session.
        check_budget: u64,
    },
}

impl SessionMode {
    /// Returns the provider [`PromptMode`] corresponding to this session mode.
    pub const fn prompt_mode(self) -> PromptMode {
        match self {
            Self::OneShot => PromptMode::CodeBlocksOnly,
            Self::ToolAgent { .. } => PromptMode::AgentToolLoop,
        }
    }
}

/// Live provider session state carried out of an exhausted `model_loop` step so `agent_session`
/// can resume the exact same provider conversation ID with a compact tool-unlock turn when the
/// target agent model matches `model`.
#[derive(Debug, Clone, PartialEq)]
pub struct WarmCarry {
    /// Exact model reference that owns `provider_session_id`.
    pub model: ModelRef,
    /// Provider-side session / conversation ID returned by the last turn.
    pub provider_session_id: String,
    /// Most recent compiler or emulator feedback from the one-shot stage.
    pub prior_feedback: Option<String>,
    /// Last or best candidate C++ code produced in the one-shot stage.
    pub best_code: Option<String>,
    /// Active trial header edit carried inside the live provider session, if any.
    pub best_header: Option<String>,
    /// Context tokens (`input + cache_read`) reported on the final one-shot turn.
    pub last_turn_context_tokens: u64,
    /// Final non-accepted outcome label from the one-shot stage (e.g. `"differs"`).
    pub last_outcome: String,
}

impl WarmCarry {
    /// Returns the model profile's maximum context token cap for warm session reuse (`0` = no cap).
    pub const fn max_context_tokens_for(profile: &Profile) -> u64 {
        match profile.warm_session {
            WarmSession::Reuse {
                max_context_tokens, ..
            } => max_context_tokens,
            WarmSession::Off => 0,
        }
    }

    /// Returns `true` when this warm session may be continued directly for `target_model` under
    /// `max_context_tokens` (`0` means uncapped): requires a non-empty `provider_session_id`, an
    /// exact `ModelRef` match, and context usage strictly below any non-zero cap.
    pub fn can_continue(&self, target_model: ModelRef, max_context_tokens: u64) -> bool {
        if self.provider_session_id.trim().is_empty() || self.model != target_model {
            return false;
        }
        max_context_tokens == 0 || self.last_turn_context_tokens < max_context_tokens
    }

    /// Renders a compact tool-unlock continuation prompt for L3 turn 1 on a live warm session.
    ///
    /// Because the provider session already holds the function page, disassembly, pseudo-C,
    /// class header, and prior attempts in its KV cache, this prompt unlocks the interactive
    /// tools without resending the full cold `AGENT_PAGE`.
    pub fn build_tool_unlock_prompt(&self, address: u64, size: u64, check_budget: u64) -> String {
        let mut out = format!(
            "# Escalating to Interactive Tool Mode ({address:#x}, {size} B)\n\n\
             Your one-shot retries on `{address:#x}` ended without acceptance (last outcome: `{}`). \
             This same session is now unlocked in **interactive tool mode** with a budget of \
             `{check_budget}` checker runs (you already have the full disassembly, pseudo-C, \
             class header, and prior drafts in context above — do not ask for them to be repeated).\n\n\
             ## Available Tools\n\
             Emit one or more fenced ```` ```tool ```` JSON blocks per turn:\n\
             - `{{\"tool\": \"disasm\", \"offset\": 0, \"bytes\": 256}}` (or `\"address\": \"0x...\"`) — inspect exact game instructions.\n\
             - `{{\"tool\": \"pseudo\", \"address\": \"0x...\"}}` — inspect a callee's decompiled pseudo-C.\n\
             - `{{\"tool\": \"data\", \"address\": \"0x...\", \"bytes\": 64}}` — read `.rdata`/`.data` bytes (floats, strings, vtables).\n\
             - `{{\"tool\": \"read_file\", \"path\": \"include/...\", \"start_line\": 1, \"end_line\": 80}}` — read workspace headers/sources.\n\
             - `{{\"tool\": \"diagnose_seed\", \"seed\": N}}` / `{{\"tool\": \"dataflow_slice\", \"seed\": N}}` — replay one failing seed after a `check`.\n\
             - `{{\"tool\": \"check\", \"runs\": 5000}}` — compile and check your ```` ```cpp ```` `// UNIT` (and optional `// HEADER` / `// HEADER_PATCH` / `// HEADER_FIELDS`) blocks.\n\
             - `{{\"tool\": \"finish_review\"}}` — commit a verified full-run `not-covered` candidate as `review`.\n\
             - `{{\"tool\": \"give_up\", \"reason\": \"...\"}}` — stop early if blocked by an external constraint.",
            self.last_outcome
        );
        if self.best_header.is_some() {
            out.push_str(
                "\n\nNote: your earlier trial header edit from this session is still active; \
                 send a `// HEADER_PATCH` against it (or a full `// HEADER`) if you want to modify or revert it.",
            );
        }
        if let Some(fb) = self
            .prior_feedback
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            out.push_str(&format!(
                "\n\n## Most Recent Checker Feedback\n\n{}",
                head(fb.trim(), 2400)
            ));
        }
        out.push_str(
            "\n\nStart by inspecting the root cause of the divergence with read-only tools or submitting a targeted `check`.",
        );
        out
    }

    /// Formats `best_code` and `prior_feedback` for a cold-start `AGENT_PAGE` when `WarmCarry`
    /// cannot be resumed (different model, context cap exceeded, or evicted provider session).
    pub fn format_cold_prior_context(&self) -> String {
        let mut prior = String::new();
        if let Some(draft) = self.best_code.as_deref().filter(|s| !s.trim().is_empty()) {
            prior.push_str(&format!(
                "L2 exhausted without acceptance (last outcome: `{}`). Last L2 draft:\n```cpp\n{}\n```",
                self.last_outcome,
                tail(draft.trim(), 4000)
            ));
        }
        if let Some(fb) = self
            .prior_feedback
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            if !prior.is_empty() {
                prior.push_str("\n\n");
            }
            prior.push_str(&format!("Last L2 checker feedback:\n\n{}", head(fb, 3000)));
        }
        prior
    }
}
