//! Formats stateless single-turn retry prompts and prior-step escalation handoff summaries.

use rebyte_core::number_text::{head, tail};

use crate::engines::llm::catalog::Clips;

/// Builds a self-contained single-turn retry prompt (the full page, the last draft clipped to
/// its trailing `clips.retry_code_chars`, and the feedback) so every retry has flat token usage
/// and works across mid-function model rotation.
pub fn build_stateless_retry_prompt(
    clips: &Clips,
    base_page: &str,
    prev_attempt: u64,
    last_code: &str,
    feedback: &str,
    prior_outcomes: &[String],
) -> String {
    let history_note = if prior_outcomes.len() > 1 {
        format!("\nPrior attempts so far: {}\n", prior_outcomes.join(" -> "))
    } else {
        String::new()
    };
    let shown_code = tail(last_code.trim(), clips.retry_code_chars as usize);
    format!(
        "{base_page}\n\n# Previous Attempt (try {prev_attempt})\n{history_note}\n```cpp\n{shown_code}\n```\n\n# Why It Was Not Accepted\n\n{feedback}\n\nFix the problem above and reply with ONLY the corrected fenced ```cpp block(s) (`// UNIT`, and `// HEADER` if the class header needs an update)."
    )
}

/// Formats a tail-appended handoff summary when escalating from one step
/// to a stronger model step, preserving the failing candidate and divergence details
/// while keeping KV-cache prefixes intact.
pub fn format_prior_step_summary(
    clips: &Clips,
    prev_stage: &str,
    prev_model: &str,
    last_outcome: &str,
    last_draft: &str,
    last_feedback: &str,
    had_discarded_header: bool,
) -> String {
    let draft_clip = head(last_draft.trim(), clips.handoff_draft_chars as usize);
    let fb_clip = head(last_feedback.trim(), clips.handoff_feedback_chars as usize);
    let mut out = format!(
        "# Prior Step Attempt ({prev_stage} / `{prev_model}` ended with `{last_outcome}`)\n"
    );
    if !draft_clip.is_empty() {
        out.push_str(&format!("\nLast candidate:\n```cpp\n{draft_clip}\n```\n"));
    }
    if !fb_clip.is_empty() {
        out.push_str(&format!("\nWhy it failed:\n{fb_clip}\n"));
    }
    if had_discarded_header {
        out.push_str(
            "\nNote: the prior step's trial header edit was NOT saved to disk — re-include any needed `// HEADER_PATCH` against the on-disk header above.",
        );
    }
    out.push_str("\nAvoid repeating that mistake and produce a clean passing implementation.");
    out
}
