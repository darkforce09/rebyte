//! Per-session mutable state, best-attempt ranking and persistence, and stateless prompt assembly.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::engines::binary::object_file::ObjectFile;
use crate::engines::llm::work_files;
use crate::systems::verify::unit_check as judge;
use rebyte_core::number_text;

/// Maximum history turns kept in prompts for calls whose reply carries no session.
const STATELESS_HISTORY_TURNS: usize = 4;

/// Best candidate observed across all `check` calls in one agent session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BestAttempt {
    pub rank: (u8, usize, usize),
    pub verdict: String,
    pub code: String,
    pub header: Option<String>,
    pub runs: usize,
    pub same: usize,
    pub bytes: usize,
    pub check_num: u64,
}

impl BestAttempt {
    /// Computes the comparison rank `(tier, agreeing_runs, identical_bytes)` so
    /// higher is strictly better when selecting the best attempt to preserve.
    pub fn rank_of(verdict: &str, runs: usize, same: usize) -> (u8, usize, usize) {
        let tier = match verdict {
            "identical" => 6,
            "equivalent" => 5,
            "not-covered" | "equivalent-out-of-time" => 4,
            "differs" => 3,
            "breaks-accepted" => 2,
            "no-function" => 1,
            _ => 0,
        };
        (tier, runs, same)
    }
}

/// A full-5,000-run `not-covered` candidate verified with 0 broken siblings,
/// held in memory so the agent can inspect missed instructions and optionally
/// commit it as `review` via `finish_review`.
pub(in crate::systems::agent_session) struct ReviewCandidate {
    pub(in crate::systems::agent_session) source_text: String,
    pub(in crate::systems::agent_session) header_text: Option<String>,
    pub(in crate::systems::agent_session) code: String,
    pub(in crate::systems::agent_session) trial_settled_ids: HashMap<u64, String>,
    pub(in crate::systems::agent_session) own_identity: Option<String>,
}

/// Mutable state carried across turns of a single function agent session.
pub(in crate::systems::agent_session) struct SessionState {
    pub(in crate::systems::agent_session) folder: PathBuf,
    pub(in crate::systems::agent_session) relative: String,
    pub(in crate::systems::agent_session) source_path: PathBuf,
    /// Unit header snapshot read once at session start (immutable until commit).
    pub(in crate::systems::agent_session) raw_header: String,
    /// Unit source snapshot read once at session start (immutable until commit).
    pub(in crate::systems::agent_session) raw_source: String,
    pub(in crate::systems::agent_session) checks_used: u64,
    pub(in crate::systems::agent_session) best: Option<BestAttempt>,
    pub(in crate::systems::agent_session) last_coff: Option<ObjectFile>,
    /// Source and include folder of the last compiled candidate (for `c2_why`).
    pub(in crate::systems::agent_session) last_trial: Option<(PathBuf, PathBuf)>,
    /// Bytes of the last compiled object, for Kuna decompilation by the `audit` tool.
    pub(in crate::systems::agent_session) last_obj: Option<std::sync::Arc<[u8]>>,
    pub(in crate::systems::agent_session) review_candidate: Option<ReviewCandidate>,
    pub(in crate::systems::agent_session) active_header: Option<String>,
    pub(in crate::systems::agent_session) last_outcome: String,
}

/// Truncates a large disassembly listing to `max_lines` so the initial agent prompt
/// stays compact while the agent fetches remaining windows via `disasm`.
pub(super) fn truncate_listing(listing: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = listing.lines().collect();
    if lines.len() <= max_lines {
        return listing.to_string();
    }
    let mut kept: Vec<String> = lines[..max_lines]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    kept.push(format!(
        "... ({} more lines omitted — call `disasm` with `offset` or `address` to inspect)",
        lines.len() - max_lines
    ));
    kept.join("\n")
}

/// Persists the current best attempt under `<folder>/l3/best.{cpp,h,json}`.
pub(in crate::systems::agent_session) fn persist_best(
    folder: &Path,
    best: &BestAttempt,
) -> Result<(), crate::Error> {
    let l3_dir = folder.join("l3");
    work_files::write_text(&l3_dir.join("best.cpp"), &(best.code.clone() + "\n"))?;
    if let Some(ref header) = best.header {
        work_files::write_text(&l3_dir.join("best.h"), &(header.clone() + "\n"))?;
    } else {
        let stale_header = l3_dir.join("best.h");
        if stale_header.exists() {
            let _ = std::fs::remove_file(&stale_header);
        }
    }
    let meta = json!({
        "verdict": best.verdict,
        "runs": best.runs,
        "same": best.same,
        "bytes": best.bytes,
        "check": best.check_num,
    });
    work_files::write_text(&l3_dir.join("best.json"), &(meta.to_string() + "\n"))?;
    Ok(())
}

/// Formats feedback for a `not-covered` candidate inside an agent session so the model
/// can inspect missed instruction addresses or call `finish_review`.
pub(in crate::systems::agent_session) fn format_not_covered_feedback(
    result: &judge::FunctionCheck,
    size: u64,
) -> String {
    let report = result.report.as_ref();
    let runs = report.map(|r| r.runs).unwrap_or(0);
    let coverage = report
        .map(|r| number_text::float_repr(r.coverage))
        .unwrap_or_default();
    let missed: Vec<String> = report
        .map(|r| r.missed.iter().take(40).cloned().collect())
        .unwrap_or_default();
    let total_missed = report.map(|r| r.missed.len()).unwrap_or(0);
    let bytes = result
        .bytes
        .map(|b| b.to_string())
        .unwrap_or_else(|| "?".to_string());
    let mut msg = format!(
        "Agreed on all {runs} runs (coverage {coverage}, your size {bytes} B vs game {size} B), \
         but {total_missed} game instruction(s) were never reached (`not-covered`):\n- {}",
        missed.join("\n- ")
    );
    if total_missed > missed.len() {
        msg.push_str(&format!("\n- ... ({} more)", total_missed - missed.len()));
    }
    msg.push_str(
        "\n\nInspect these addresses with `disasm` to verify whether a guard condition is \
         unreachable or mis-translated. If they are genuinely unreachable dead/defensive paths \
         and you want to commit this verified draft as `review`, call `{\"tool\": \"finish_review\"}`.",
    );
    msg
}

/// Builds a compact stateless prompt for a turn with no session to continue, preserving the static `base_page` prefix plus the
/// most recent tool exchanges and best status.
pub(in crate::systems::agent_session) fn build_stateless_agent_prompt(
    base_page: &str,
    history: &[(String, String)],
    best: Option<&BestAttempt>,
    latest_output: &str,
    checks_used: u64,
    budget: u64,
) -> String {
    let mut out = base_page.to_string();
    if let Some(best) = best {
        out.push_str(&format!(
            "\n\n# Best Attempt So Far (check #{}, verdict `{}`, {} agreeing runs, {}/{} identical B)\n```cpp\n{}\n```",
            best.check_num,
            best.verdict,
            best.runs,
            best.same,
            best.bytes,
            number_text::tail(&best.code, 4000)
        ));
    }
    let prior_end = if history
        .last()
        .is_some_and(|(_, resp)| resp == latest_output)
    {
        history.len().saturating_sub(1)
    } else {
        history.len()
    };
    if prior_end > 0 {
        out.push_str("\n\n# Recent Tool Turns");
        let start = prior_end.saturating_sub(STATELESS_HISTORY_TURNS);
        for (idx, (summary, resp)) in history[start..prior_end].iter().enumerate() {
            let turn_no = start + idx + 1;
            out.push_str(&format!(
                "\n\n## Turn {turn_no}: {summary}\n{}",
                number_text::head(resp, 1500)
            ));
        }
    }
    out.push_str(&format!(
        "\n\n# Latest Tool Output (checker budget: {checks_used}/{budget} used)\n\n{latest_output}\n\n\
         Respond with your next fenced ```tool block(s) (and ```cpp `// UNIT` / `// HEADER` blocks when checking)."
    ));
    out
}
