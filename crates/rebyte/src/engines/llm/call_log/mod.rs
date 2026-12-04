//! Per-attempt model-call records and their persistence: one `calls` row per call, with the
//! call's texts written to `trace.db` in the same transaction.

mod record;

use std::path::Path;

use super::providers::ModelReply;
use rebyte_core::{db_access as store, workspace as paths};

pub use record::{CallRecord, CallTexts};

/// Rounds `value` to the nearest integer using round-half-to-even ties.
pub fn py_round_int(value: f64) -> i64 {
    let floor = value.floor();
    let delta = value - floor;
    if delta < 0.5 {
        floor as i64
    } else if delta > 0.5 {
        (floor + 1.0) as i64
    } else if (floor % 2.0) == 0.0 {
        floor as i64
    } else {
        (floor + 1.0) as i64
    }
}

fn parse_opt_f64(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        trimmed.parse::<f64>().ok().filter(|v| v.is_finite())
    }
}

/// Inserts one call record and its texts into the workspace `rebyte.db` and `trace.db`.
pub fn record(row: &CallRecord) -> Result<(), crate::Error> {
    let root = paths::root()?;
    let db_path = store::db_path_for(&root);
    let worktree = store::worktree_for(&root);
    insert_call_row(&db_path, &worktree, row)
}

/// Inserts one call record into an explicit database path via the sole writer or direct WAL,
/// with its texts in the `trace.db` beside it.
pub fn insert_call_row(
    db_path: &Path,
    worktree: &str,
    row: &CallRecord,
) -> Result<(), crate::Error> {
    let storage_row = row.to_storage(worktree);
    let traces = row.texts.to_traces();
    let inserted_id = store::write_db_at(db_path, move |db| {
        db.calls().insert_with_trace(&storage_row, &traces)
    })?;
    super::stop_rules::note_recorded_call(
        db_path,
        inserted_id.max(0) as u64,
        row.output_tokens.unwrap_or(0),
    );
    Ok(())
}

/// Digest of the checker that wrote the newest cached verdict for `address`, read from
/// `rebyte.db` `verdicts` right after a check of the function.
pub fn checker_digest_for(address: u64) -> Option<String> {
    let root = paths::root().ok()?;
    let db = rebyte_storage::Database::open_ro(&store::db_path_for(&root)).ok()?;
    db.verdicts()
        .list_by_address(address)
        .ok()?
        .into_iter()
        .next()
        .map(|verdict| verdict.checker_digest)
}

/// Builds a [`CallRecord`] populated with unit, function, stage label, attempt, model, usage,
/// cost, timing, what the call sent and what came back.
pub fn log_call(
    unit_name: &str,
    address: u64,
    size: u64,
    level: &str,
    attempt: u64,
    model: &str,
    reply: &ModelReply,
) -> CallRecord {
    let logged_model = reply.model.as_deref().unwrap_or(model);
    let sent = reply.sent.as_deref();
    CallRecord {
        class: unit_name.to_string(),
        address: (address != 0).then_some(address),
        bytes: Some(size),
        level: level.to_string(),
        attempt: i64::try_from(attempt).ok(),
        model: logged_model.to_string(),
        input_tokens: Some(reply.usage.input),
        output_tokens: Some(reply.usage.output),
        cache_read_tokens: Some(reply.usage.cache_read),
        cache_write_tokens: Some(reply.usage.cache_write),
        session_cost_usd: parse_opt_f64(&reply.cost),
        model_seconds: reply.seconds.is_finite().then_some(reply.seconds),
        provider: sent.map(|s| s.provider.to_string()),
        effort: sent.and_then(|s| s.effort).map(str::to_string),
        session_kind: sent.map(|s| s.session_kind.as_str().to_string()),
        error_kind: reply.error_kind.stored().map(str::to_string),
        error_text: reply.is_error.then(|| record::clipped_error(&reply.result)),
        thinking_tokens: Some(reply.thinking_tokens),
        prompt_chars: sent.map(|s| s.prompt.chars().count() as u64),
        profile_hash: sent.map(|s| s.profile_hash.clone()),
        prompt_hash: sent.map(|s| rebyte_storage::sha256_hex(s.prompt.as_bytes())),
        texts: CallTexts {
            request: sent.map(|s| s.request.clone()),
            system: sent.map(|s| s.system.clone()),
            prompt: sent.map(|s| s.prompt.clone()),
            reply_raw: sent.and_then(|s| s.reply_raw.clone()),
            reply_text: Some(reply.result.clone()),
            ..CallTexts::default()
        },
        ..CallRecord::default()
    }
}
