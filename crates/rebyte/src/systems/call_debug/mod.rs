//! Reads the call record back: filtered call lists, one call with its stored texts from
//! `trace.db`, every attempt on one function, tuning figures, per-job log files, and pruning of
//! old call texts (`rebyte inspect calls|call|history|tuning`, `rebyte logs`, `rebyte debug`).

mod inspect;
mod logs;
mod tuning;

use std::io::Write;
use std::path::Path;

use rebyte_core::job_context::emit_stdout;
use rebyte_core::{db_access as store, size_bands, workspace as paths};
use rebyte_storage::{CallFilter, CallRecord, Database, TraceKind};
use serde_json::json;

pub use inspect::{
    inspect_claims, inspect_fn, inspect_similar, inspect_stats, inspect_unit, inspect_verdict,
    inspect_waivers, inspect_worktrees,
};
pub use logs::show_job_log;
pub use tuning::{Dim, TuningRow, aggregate};

/// The stored text `inspect call` prints instead of the summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallPart {
    Prompt,
    Reply,
    Feedback,
    Request,
}

impl CallPart {
    fn kind(self) -> TraceKind {
        match self {
            Self::Prompt => TraceKind::Prompt,
            Self::Reply => TraceKind::ReplyText,
            Self::Feedback => TraceKind::Feedback,
            Self::Request => TraceKind::Request,
        }
    }
}

/// Which rows `inspect tuning` reads.
#[derive(Debug, Clone, Default)]
pub struct TuningQuery {
    pub job_id: Option<i64>,
    /// `YYYY-MM-DD` (UTC midnight).
    pub since: Option<String>,
    /// `current` (the newest verdict's checker) or a checker digest.
    pub checker: Option<String>,
}

/// Opens `rebyte.db` read-only with its `trace.db` attached when that file exists.
fn open_with_trace(root: &Path) -> Result<(Database, bool), crate::Error> {
    let (db, _) = store::open_ro_fresh(root)?;
    let traced = db.attach_trace_ro(&paths::trace_db_path_beside(&store::db_path_for(root)))?;
    Ok((db, traced))
}

fn opt<T: ToString>(value: &Option<T>) -> String {
    value
        .as_ref()
        .map_or_else(|| "-".to_string(), ToString::to_string)
}

fn utc(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(seconds, 0)
        .map(|at| at.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_else(|| seconds.to_string())
}

/// One call as a single line: id, time, job, function, stage, step, model, tokens, outcome.
fn call_line(c: &CallRecord) -> String {
    format!(
        "#{:<7} {} job={:<4} {:12} {:5} step={} seq={} sample={} {} {} effort={} {} in={} out={} {}{}",
        c.id.unwrap_or(0),
        utc(c.logged_at),
        opt(&c.job_id),
        c.address_text,
        c.level,
        opt(&c.step_index),
        opt(&c.run_seq),
        opt(&c.sample_index),
        opt(&c.provider),
        c.model,
        opt(&c.effort),
        opt(&c.session_kind),
        opt(&c.input_tokens),
        opt(&c.output_tokens),
        c.outcome,
        if c.accepted == Some(true) {
            " (accepted)"
        } else {
            ""
        },
    )
}

fn emit_rows(rows: &[CallRecord], json: bool) {
    if json {
        emit_stdout(serde_json::to_string_pretty(rows).unwrap_or_default());
    } else {
        rows.iter().for_each(|row| emit_stdout(call_line(row)));
    }
}

/// `inspect calls`: rows matching `filter`, oldest first.
pub fn list_calls(filter: &CallFilter, json: bool) -> Result<i32, crate::Error> {
    let (db, _) = store::open_ro_fresh(&paths::root()?)?;
    emit_rows(&db.calls().list_filtered(filter)?, json);
    Ok(0)
}

/// `inspect history`: every call on the function at `address`, in order.
pub fn history(address: u64, json: bool) -> Result<i32, crate::Error> {
    let (db, _) = store::open_ro_fresh(&paths::root()?)?;
    let rows = db.calls().list_filtered(&CallFilter {
        address: Some(address),
        ..CallFilter::default()
    })?;
    if rows.is_empty() && !json {
        emit_stdout(format!("no calls recorded for {address:#x}"));
        return Ok(0);
    }
    emit_rows(&rows, json);
    Ok(0)
}

/// `inspect call`: one call's row and the kinds and sizes of its stored texts, or with `part`
/// that text alone, written byte for byte.
pub fn show_call(id: i64, part: Option<CallPart>, json: bool) -> Result<i32, crate::Error> {
    let (db, traced) = open_with_trace(&paths::root()?)?;
    let Some(row) = db.calls().get(id)? else {
        return Err(crate::Error::Service(format!("no call #{id}")));
    };
    let texts = if traced {
        db.traces().for_call(id)?
    } else {
        Vec::new()
    };
    if let Some(part) = part {
        let Some(text) = texts.iter().find(|t| t.kind == part.kind()) else {
            return Err(crate::Error::Service(format!(
                "call #{id} has no stored {} text",
                part.kind().as_str()
            )));
        };
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(&text.bytes);
        let _ = out.flush();
        return Ok(0);
    }
    if json {
        let kinds: serde_json::Map<String, serde_json::Value> = texts
            .iter()
            .map(|t| (t.kind.as_str().to_string(), json!(t.bytes.len())))
            .collect();
        emit_stdout(
            serde_json::to_string_pretty(&json!({ "call": row, "texts": kinds }))
                .unwrap_or_default(),
        );
        return Ok(0);
    }
    emit_stdout(call_line(&row));
    let value = serde_json::to_value(&row).unwrap_or_default();
    if let Some(fields) = value.as_object() {
        for (name, field) in fields {
            if !field.is_null() {
                emit_stdout(format!("  {name:18} {field}"));
            }
        }
    }
    if !traced {
        emit_stdout("  texts: telemetry.db not found");
    }
    for text in &texts {
        emit_stdout(format!(
            "  text {:18} {} bytes",
            text.kind.as_str(),
            text.bytes.len()
        ));
    }
    Ok(0)
}

/// Unix time of UTC midnight at the start of `date` (`YYYY-MM-DD`).
fn parse_since(date: &str) -> Result<i64, crate::Error> {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .ok()
        .and_then(|day| day.and_hms_opt(0, 0, 0))
        .map(|at| at.and_utc().timestamp())
        .ok_or_else(|| crate::Error::Service(format!("`{date}` is not a YYYY-MM-DD date")))
}

/// `inspect tuning`: figures per group of `dims` over the rows `query` selects.
pub fn tuning(dims: &[Dim], query: &TuningQuery, json: bool) -> Result<i32, crate::Error> {
    let root = paths::root()?;
    let (db, _) = store::open_ro_fresh(&root)?;
    let checker_digest = match query.checker.as_deref() {
        None => None,
        Some("current") => Some(db.verdicts().latest_checker_digest()?.ok_or_else(|| {
            crate::Error::Service("no cached verdict names a current checker".to_string())
        })?),
        Some(digest) => Some(digest.to_string()),
    };
    let filter = CallFilter {
        job_id: query.job_id,
        since: query.since.as_deref().map(parse_since).transpose()?,
        checker_digest,
        ..CallFilter::default()
    };
    let rows = db.calls().list_filtered(&filter)?;
    let groups = aggregate(&rows, dims, &size_bands::size_bands_for(&root));
    if json {
        emit_stdout(serde_json::to_string_pretty(&groups).unwrap_or_default());
        return Ok(0);
    }
    let rate = |value: Option<f64>| value.map_or_else(|| "-".to_string(), |v| format!("{v:.3}"));
    for group in &groups {
        let key: Vec<String> = group.key.iter().map(|(k, v)| format!("{k}={v}")).collect();
        emit_stdout(format!(
            "{}  calls={} accepted={} first-try={}/{} ({}) attempts-to-accept={} tokens/accepted={} cost/accepted={} errors={} ({}) truncated={} ({})",
            key.join(" "),
            group.calls,
            group.accepted,
            group.first_try_accepted,
            group.first_tries,
            rate(group.first_try_pass_rate),
            rate(group.attempts_to_accept),
            rate(group.tokens_per_accepted),
            rate(group.cost_per_accepted),
            group.errors,
            rate(group.error_rate),
            group.truncated,
            rate(group.truncation_rate),
        ));
        for (step, counts) in &group.steps {
            emit_stdout(format!(
                "    step {step}: {}/{} accepted",
                counts.accepted, counts.calls
            ));
        }
    }
    Ok(0)
}

/// `debug prune`: deletes the stored texts of calls older than `days` days and every text no
/// remaining call refers to.
pub fn prune(days: u64) -> Result<i32, crate::Error> {
    let root = paths::root()?;
    let cutoff = store::unix_now() - i64::try_from(days.saturating_mul(86_400)).unwrap_or(i64::MAX);
    let removed = store::write_db(&root, move |db, _| db.traces().prune_before(cutoff))?;
    emit_stdout(format!(
        "removed {} call text links and {} unreferenced texts from calls logged before {}",
        removed.links,
        removed.blobs,
        utc(cutoff)
    ));
    Ok(0)
}

#[cfg(test)]
mod tests;
