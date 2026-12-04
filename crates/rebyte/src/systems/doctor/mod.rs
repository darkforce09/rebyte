//! Workstation and repository diagnostics (`rebyte doctor [--json] [--fix-stale]`).

mod checks;

#[cfg(test)]
mod tests;

use clap::Args;
use rebyte_core::job_context::emit_stdout;
use rebyte_core::workspace as paths;

pub use checks::{CheckResult, CheckStatus, DoctorReport, run_checks};

/// Arguments for `rebyte doctor`.
#[derive(Args, Debug, Clone, Default, PartialEq, Eq)]
pub struct DoctorArgs {
    /// Emit machine-readable JSON diagnostics.
    #[arg(long)]
    pub json: bool,
    /// Re-verify units containing stale `review` rows via `verify --update` (Law 2 compliant).
    #[arg(long)]
    pub fix_stale: bool,
}

/// Runs all workstation health checks (and optional `--fix-stale` reconciliation), returning
/// exit code `0` if every mandatory check passed or `1` if any check failed.
pub fn run(args: &DoctorArgs) -> Result<i32, crate::Error> {
    let root = paths::root()?;
    let mut report = run_checks(&root)?;

    if args.fix_stale && !report.stale_review_units.is_empty() {
        let fixed_msg = checks::reconcile_stale_reviews(&report.stale_review_units)?;
        report.fix_stale_summary = Some(fixed_msg);
        // Re-run checks so reported status reflects reconciled state.
        let mut refreshed = run_checks(&root)?;
        refreshed.fix_stale_summary = report.fix_stale_summary;
        report = refreshed;
    }

    if args.json {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|e| crate::Error::Service(format!("serializing doctor report: {e}")))?;
        emit_stdout(text);
    } else {
        emit_stdout(format_report_text(&report));
    }
    Ok(if report.ok { 0 } else { 1 })
}

/// Renders a human-readable summary of a [`DoctorReport`].
pub fn format_report_text(report: &DoctorReport) -> String {
    let mut lines = vec![format!("rebyte doctor ({})", report.repo_root)];
    for check in &report.checks {
        let tag = match check.status {
            CheckStatus::Ok => "OK  ",
            CheckStatus::Warn => "WARN",
            CheckStatus::Fail => "FAIL",
        };
        lines.push(format!("  [{tag}] {:14} {}", check.name, check.detail));
        if let Some(ref hint) = check.hint {
            lines.push(format!("         hint: {hint}"));
        }
    }
    if let Some(ref fix) = report.fix_stale_summary {
        lines.push(format!("  [FIX ] stale_reviews  {fix}"));
    }
    lines.push(if report.ok {
        "status: healthy".to_string()
    } else {
        "status: unhealthy (mandatory check failed)".to_string()
    });
    lines.join("\n")
}
