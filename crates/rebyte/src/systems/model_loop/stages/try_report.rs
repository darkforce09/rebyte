//! Records one completed model-loop attempt in the call log, prints its progress summary, and
//! names the outcome an unsolved function ends under.

use crate::engines::llm::call_log::{CallRecord, py_round_int, record};
use crate::systems::verify::emulation_check::DivergenceKind;
use crate::systems::verify::unit_check as judge;
use rebyte_core::number_text::float_repr;

/// Logs the completed attempt to the `calls` table, emits its stdout progress line,
/// and returns `true` when the outcome is a timed-out `equivalent` stored as `review`.
#[allow(clippy::too_many_arguments)]
pub(in crate::systems::model_loop) fn record_and_report_try(
    unit_name: &str,
    address: u64,
    size: u64,
    stage: &str,
    attempt: u64,
    outcome: &str,
    result: &judge::FunctionCheck,
    log: &CallRecord,
    started: std::time::Instant,
) -> Result<bool, crate::Error> {
    let check_seconds = Some(py_round_int(started.elapsed().as_secs_f64()) as f64);
    let runs = result.report.as_ref().map(|report| report.runs as u64);
    let coverage = result.report.as_ref().map(|report| report.coverage);
    record(&CallRecord {
        check_seconds,
        outcome: outcome.to_string(),
        identical_bytes: result.same.map(|same| same as u64),
        unit_bytes: result.bytes.map(|bytes| bytes as u64),
        runs,
        coverage,
        ..log.clone()
    })?;
    // An `equivalent` on the runs a check got through before its time ran out.
    let unsettled = outcome == "equivalent" && result.timed_out();
    rebyte_core::job_context::emit_stdout(format!(
        "  {unit_name} {address:#x} ({size} B) {stage} try {attempt}: {outcome}  identical {}/{}  runs {}  coverage {}  out {} tokens{}",
        result
            .same
            .map(|same| same.to_string())
            .unwrap_or_else(|| "-".to_string()),
        result
            .bytes
            .map(|bytes| bytes.to_string())
            .unwrap_or_else(|| "-".to_string()),
        result
            .report
            .as_ref()
            .map(|report| report.runs.to_string())
            .unwrap_or_else(|| "-".to_string()),
        result
            .report
            .as_ref()
            .map(|report| float_repr(report.coverage))
            .unwrap_or_else(|| "-".to_string()),
        log.output_tokens.unwrap_or(0),
        if unsettled {
            "  (check out of time: stored as review)"
        } else {
            ""
        },
    ));
    Ok(unsettled)
}

/// What the emulator found the candidate to differ on first, when its check got that far.
pub(in crate::systems::model_loop) fn divergence_kind(
    result: &judge::FunctionCheck,
) -> Option<DivergenceKind> {
    result
        .report
        .as_ref()
        .and_then(|report| report.divergence.as_ref())
        .map(|divergence| divergence.kind)
}

/// The outcome an unsolved function ends under. A `differs` names what the last try differed
/// on, so the run's totals group the failures and a shared cause shows as one large group.
pub(in crate::systems::model_loop) fn unsolved_outcome(
    outcome: String,
    last_divergence: Option<DivergenceKind>,
) -> String {
    match last_divergence {
        Some(kind) if outcome == "differs" => format!("differs/{}", kind.as_str()),
        _ => outcome,
    }
}
