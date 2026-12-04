//! Scoped handle (`Calls`) for permanent history operations on the `calls` table.
//!
//! Rows in this table are NEVER deleted when a worktree is removed and NEVER dropped on
//! schema version upgrades.

use rusqlite::params;
use rusqlite::types::Value;
use serde::{Deserialize, Serialize};

use super::traces::{TraceText, write_traces};
use crate::core::Database;
use crate::error::{Result, from_sql_u64, to_sql_i64};

/// Stored row from `calls` (permanent model-loop and agent-session spend history).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CallRecord {
    pub id: Option<i64>,
    pub logged_at: i64,
    pub worktree: String,
    pub job_id: Option<i64>,
    pub class: String,
    pub address: Option<u64>,
    pub address_text: String,
    pub bytes: Option<u64>,
    pub level: String,
    pub try_no: Option<i64>,
    pub model: String,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub cache_read_tokens: Option<i64>,
    pub cache_write_tokens: Option<i64>,
    pub cost_usd: Option<f64>,
    pub model_seconds: Option<f64>,
    pub check_seconds: Option<f64>,
    pub outcome: String,
    pub identical_bytes: Option<i64>,
    pub unit_bytes: Option<i64>,
    pub runs: Option<i64>,
    pub coverage: Option<f64>,
    /// Catalog provider id (`claude`, `gemini-api`, ...).
    pub provider: Option<String>,
    /// Reasoning effort the call was made at.
    pub effort: Option<String>,
    /// Ladder the call's step came from.
    pub ladder: Option<String>,
    /// 1-based ladder step of a model-loop call.
    pub step_index: Option<i64>,
    /// Running attempt number of the function within its run.
    pub run_seq: Option<i64>,
    /// `cold` (fresh session), `warm` (continued session) or `stateless`.
    pub session_kind: Option<String>,
    /// Classified call failure.
    pub error_kind: Option<String>,
    /// Failure text of an errored call.
    pub error_text: Option<String>,
    pub thinking_tokens: Option<i64>,
    /// Characters of the prompt text sent.
    pub prompt_chars: Option<i64>,
    /// SHA-256 of the serialized resolved profile.
    pub profile_hash: Option<String>,
    /// SHA-256 of the prompt text sent.
    pub prompt_hash: Option<String>,
    /// Digest of the checker that judged the candidate.
    pub checker_digest: Option<String>,
    /// What the emulator found the candidate to differ on first.
    pub divergence_kind: Option<String>,
    /// Best-of-N sample number of the call.
    pub sample_index: Option<i64>,
    /// Whether the call's candidate was accepted.
    pub accepted: Option<bool>,
    /// JSON attribution of context providers rendered into the prompt (`id`, `chars`, `ms`, `status`).
    pub context_providers_json: Option<String>,
    /// Function-level matched-byte percentage (`0.0..=100.0`).
    pub match_pct: Option<f64>,
    /// Static function difficulty score from `analysis.db` (`function_metrics.difficulty`).
    pub difficulty: Option<f64>,
    /// JSON summary of classified instruction diff categories on non-identical attempts.
    pub diff_summary_json: Option<String>,
}

macro_rules! call_columns {
    () => {
        "id, logged_at, worktree, job_id, class, address, address_text, bytes,
       level, try_no, model, input_tokens, output_tokens, cache_read_tokens,
       cache_write_tokens, cost_usd, model_seconds, check_seconds, outcome,
       identical_bytes, unit_bytes, runs, coverage, provider, effort, ladder, step_index,
       run_seq, session_kind, error_kind, error_text, thinking_tokens, prompt_chars,
       profile_hash, prompt_hash, checker_digest, divergence_kind, sample_index, accepted,
       context_providers_json, match_pct, difficulty, diff_summary_json"
    };
}

const INSERT_CALL_SQL: &str = "\
INSERT INTO telemetry.calls (
    logged_at, worktree, job_id, class, address, address_text, bytes,
    level, try_no, model, input_tokens, output_tokens, cache_read_tokens,
    cache_write_tokens, cost_usd, model_seconds, check_seconds, outcome,
    identical_bytes, unit_bytes, runs, coverage, provider, effort, ladder, step_index,
    run_seq, session_kind, error_kind, error_text, thinking_tokens, prompt_chars,
    profile_hash, prompt_hash, checker_digest, divergence_kind, sample_index, accepted,
    context_providers_json, match_pct, difficulty, diff_summary_json
) VALUES (
    ?1, ?2, ?3, ?4, ?5, ?6, ?7,
    ?8, ?9, ?10, ?11, ?12, ?13,
    ?14, ?15, ?16, ?17, ?18,
    ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26,
    ?27, ?28, ?29, ?30, ?31, ?32,
    ?33, ?34, ?35, ?36, ?37, ?38,
    ?39, ?40, ?41, ?42
)";

const SELECT_CALL_BOTH_SQL: &str = concat!(
    "SELECT ",
    call_columns!(),
    " FROM telemetry.calls WHERE worktree = ?1 AND address = ?2 ORDER BY logged_at DESC, id DESC LIMIT ?3"
);
const SELECT_CALL_WORKTREE_SQL: &str = concat!(
    "SELECT ",
    call_columns!(),
    " FROM telemetry.calls WHERE worktree = ?1 ORDER BY logged_at DESC, id DESC LIMIT ?2"
);
const SELECT_CALL_ADDRESS_SQL: &str = concat!(
    "SELECT ",
    call_columns!(),
    " FROM telemetry.calls WHERE address = ?1 ORDER BY logged_at DESC, id DESC LIMIT ?2"
);
const SELECT_CALL_ALL_SQL: &str = concat!(
    "SELECT ",
    call_columns!(),
    " FROM telemetry.calls ORDER BY logged_at DESC, id DESC LIMIT ?1"
);
const SELECT_CALL_AFTER_ID_SQL: &str = concat!(
    "SELECT ",
    call_columns!(),
    " FROM telemetry.calls WHERE id > ?1 ORDER BY id ASC"
);
const SELECT_CALL_LEGACY_SQL: &str = concat!(
    "SELECT ",
    call_columns!(),
    " FROM telemetry.calls WHERE job_id IS NULL AND logged_at = 0 ORDER BY id ASC"
);
const SELECT_CALL_BY_ID_SQL: &str = concat!(
    "SELECT ",
    call_columns!(),
    " FROM telemetry.calls WHERE id = ?1"
);
const SELECT_CALL_FILTERED_SQL: &str = concat!("SELECT ", call_columns!(), " FROM telemetry.calls");

/// Conditions of a filtered `calls` listing; every `None` field matches all rows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallFilter {
    pub provider: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub outcome: Option<String>,
    pub job_id: Option<i64>,
    pub ladder: Option<String>,
    pub address: Option<u64>,
    /// Rows logged at or after this Unix time.
    pub since: Option<i64>,
    pub checker_digest: Option<String>,
    /// Newest rows only, at most this many (still returned oldest first).
    pub limit: Option<usize>,
}

impl CallFilter {
    fn where_clause(&self) -> Result<(String, Vec<Value>)> {
        let mut terms = Vec::new();
        let mut values = Vec::new();
        let mut text = |column: &str, value: &Option<String>| {
            if let Some(value) = value {
                values.push(Value::Text(value.clone()));
                terms.push(format!("{column} = ?{}", values.len()));
            }
        };
        text("provider", &self.provider);
        text("model", &self.model);
        text("effort", &self.effort);
        text("outcome", &self.outcome);
        text("ladder", &self.ladder);
        text("checker_digest", &self.checker_digest);
        if let Some(job) = self.job_id {
            values.push(Value::Integer(job));
            terms.push(format!("job_id = ?{}", values.len()));
        }
        if let Some(address) = self.address {
            values.push(Value::Integer(to_sql_i64(address, "calls.address")?));
            terms.push(format!("address = ?{}", values.len()));
        }
        if let Some(since) = self.since {
            values.push(Value::Integer(since));
            terms.push(format!("logged_at >= ?{}", values.len()));
        }
        let clause = if terms.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", terms.join(" AND "))
        };
        Ok((clause, values))
    }
}

/// Scoped handle for permanent model-loop and agent-session history in `calls`.
#[derive(Clone, Copy)]
pub struct Calls<'a> {
    db: &'a Database,
}

impl<'a> Calls<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Inserts one row into `calls` and returns its autoincrement `id`.
    pub fn insert(&self, call: &CallRecord) -> Result<i64> {
        let mut stmt = self.db.conn.prepare_cached(INSERT_CALL_SQL)?;
        exec_insert(&mut stmt, call)?;
        Ok(self.db.conn.last_insert_rowid())
    }

    /// Inserts one row into `calls` and its texts into the attached `trace` schema in one
    /// transaction; returns the new `id`. Fails when `trace.db` is not attached.
    pub fn insert_with_trace(&self, call: &CallRecord, traces: &[TraceText]) -> Result<i64> {
        self.db.with_transaction(|db| {
            let id = db.calls().insert(call)?;
            write_traces(db, id, traces)?;
            Ok(id)
        })
    }

    /// Inserts a batch of call rows inside a single transaction using one cached statement.
    pub fn insert_batch(&self, calls: &[CallRecord]) -> Result<usize> {
        if calls.is_empty() {
            return Ok(0);
        }
        self.db.with_transaction(|db| {
            let mut stmt = db.conn.prepare_cached(INSERT_CALL_SQL)?;
            for call in calls {
                exec_insert(&mut stmt, call)?;
            }
            Ok(calls.len())
        })
    }

    /// Lists `calls` rows filtered optionally by `worktree` and/or `address`, newest first,
    /// optionally capped at `limit` rows (`None` returns all matching rows).
    pub fn list(
        &self,
        worktree: Option<&str>,
        address: Option<u64>,
        limit: Option<usize>,
    ) -> Result<Vec<CallRecord>> {
        let addr_i64 = address
            .map(|a| to_sql_i64(a, "calls.address"))
            .transpose()?;
        let limit_i64 = limit_param(limit);
        match (worktree, addr_i64) {
            (Some(wt), Some(addr)) => {
                let mut stmt = self.db.conn.prepare_cached(SELECT_CALL_BOTH_SQL)?;
                collect_call_rows(stmt.query(params![wt, addr, limit_i64])?)
            }
            (Some(wt), None) => {
                let mut stmt = self.db.conn.prepare_cached(SELECT_CALL_WORKTREE_SQL)?;
                collect_call_rows(stmt.query(params![wt, limit_i64])?)
            }
            (None, Some(addr)) => {
                let mut stmt = self.db.conn.prepare_cached(SELECT_CALL_ADDRESS_SQL)?;
                collect_call_rows(stmt.query(params![addr, limit_i64])?)
            }
            (None, None) => {
                let mut stmt = self.db.conn.prepare_cached(SELECT_CALL_ALL_SQL)?;
                collect_call_rows(stmt.query(params![limit_i64])?)
            }
        }
    }

    /// Rows matching `filter` across all worktrees, oldest first (`id ASC`).
    pub fn list_filtered(&self, filter: &CallFilter) -> Result<Vec<CallRecord>> {
        let (clause, mut values) = filter.where_clause()?;
        let sql = match filter.limit {
            Some(limit) => {
                values.push(Value::Integer(limit_param(Some(limit))));
                format!(
                    "SELECT * FROM ({SELECT_CALL_FILTERED_SQL}{clause} ORDER BY id DESC LIMIT ?{}) ORDER BY id ASC",
                    values.len()
                )
            }
            None => format!("{SELECT_CALL_FILTERED_SQL}{clause} ORDER BY id ASC"),
        };
        let mut stmt = self.db.conn.prepare(&sql)?;
        collect_call_rows(stmt.query(rusqlite::params_from_iter(values))?)
    }

    /// The row with `id`, if any.
    pub fn get(&self, id: i64) -> Result<Option<CallRecord>> {
        let mut stmt = self.db.conn.prepare_cached(SELECT_CALL_BY_ID_SQL)?;
        Ok(collect_call_rows(stmt.query(params![id])?)?
            .into_iter()
            .next())
    }

    /// Returns total row count in `telemetry.calls`.
    pub fn count(&self) -> Result<u64> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT COUNT(*) FROM telemetry.calls")?;
        let count: i64 = stmt.query_row([], |r| r.get(0))?;
        from_sql_u64(count, "COUNT(*)")
    }

    /// Returns the highest `id` currently in `telemetry.calls` (or `0` when empty).
    pub fn max_id(&self) -> Result<i64> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT COALESCE(MAX(id), 0) FROM telemetry.calls")?;
        Ok(stmt.query_row([], |r| r.get(0))?)
    }

    /// Sums `output_tokens` across `telemetry.calls` rows inserted after `after_id`.
    pub fn sum_output_tokens_since(&self, after_id: i64) -> Result<u64> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT COALESCE(SUM(COALESCE(output_tokens, 0)), 0) FROM telemetry.calls WHERE id > ?1",
        )?;
        let total: i64 = stmt.query_row(params![after_id], |r| r.get(0))?;
        from_sql_u64(total.max(0), "SUM(output_tokens)")
    }

    /// Lists `calls` rows with `id > after_id`, ordered oldest-first (`id ASC`).
    pub fn list_after_id(&self, after_id: i64) -> Result<Vec<CallRecord>> {
        let mut stmt = self.db.conn.prepare_cached(SELECT_CALL_AFTER_ID_SQL)?;
        collect_call_rows(stmt.query(params![after_id])?)
    }

    /// Lists legacy rows imported from `calls.tsv` (`job_id IS NULL AND logged_at = 0`),
    /// ordered by `id ASC` for idempotent prefix verification.
    pub fn list_legacy(&self) -> Result<Vec<CallRecord>> {
        let mut stmt = self.db.conn.prepare_cached(SELECT_CALL_LEGACY_SQL)?;
        collect_call_rows(stmt.query([])?)
    }

    /// Returns the newest non-empty `checker_digest` recorded per address in `telemetry.calls`
    /// for `worktree` (used by `work_queue` auto-requeue detection on checker upgrades).
    pub fn latest_checker_digests(
        &self,
        worktree: &str,
    ) -> Result<std::collections::HashMap<u64, String>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, checker_digest
             FROM telemetry.calls
             WHERE worktree = ?1
               AND address IS NOT NULL
               AND checker_digest IS NOT NULL
               AND checker_digest != ''
             ORDER BY logged_at ASC, id ASC",
        )?;
        let mut rows = stmt.query(params![worktree])?;
        let mut out = std::collections::HashMap::new();
        while let Some(r) = rows.next()? {
            let addr = from_sql_u64(r.get(0)?, "calls.address")?;
            let digest: String = r.get(1)?;
            out.insert(addr, digest);
        }
        Ok(out)
    }
}

fn limit_param(limit: Option<usize>) -> i64 {
    match limit {
        Some(n) => i64::try_from(n).unwrap_or(i64::MAX),
        None => -1,
    }
}

fn exec_insert(stmt: &mut rusqlite::CachedStatement<'_>, call: &CallRecord) -> Result<()> {
    let addr_i64 = call
        .address
        .map(|a| to_sql_i64(a, "calls.address"))
        .transpose()?;
    let bytes_i64 = call
        .bytes
        .map(|b| to_sql_i64(b, "calls.bytes"))
        .transpose()?;
    stmt.execute(params![
        call.logged_at,
        call.worktree,
        call.job_id,
        call.class,
        addr_i64,
        call.address_text,
        bytes_i64,
        call.level,
        call.try_no,
        call.model,
        call.input_tokens,
        call.output_tokens,
        call.cache_read_tokens,
        call.cache_write_tokens,
        call.cost_usd,
        call.model_seconds,
        call.check_seconds,
        call.outcome,
        call.identical_bytes,
        call.unit_bytes,
        call.runs,
        call.coverage,
        call.provider,
        call.effort,
        call.ladder,
        call.step_index,
        call.run_seq,
        call.session_kind,
        call.error_kind,
        call.error_text,
        call.thinking_tokens,
        call.prompt_chars,
        call.profile_hash,
        call.prompt_hash,
        call.checker_digest,
        call.divergence_kind,
        call.sample_index,
        call.accepted,
        call.context_providers_json,
        call.match_pct,
        call.difficulty,
        call.diff_summary_json,
    ])?;
    Ok(())
}

fn collect_call_rows(mut rows: rusqlite::Rows<'_>) -> Result<Vec<CallRecord>> {
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let addr: Option<i64> = r.get(5)?;
        let bytes: Option<i64> = r.get(7)?;
        out.push(CallRecord {
            id: Some(r.get(0)?),
            logged_at: r.get(1)?,
            worktree: r.get(2)?,
            job_id: r.get(3)?,
            class: r.get(4)?,
            address: addr.map(|a| from_sql_u64(a, "calls.address")).transpose()?,
            address_text: r.get(6)?,
            bytes: bytes.map(|b| from_sql_u64(b, "calls.bytes")).transpose()?,
            level: r.get(8)?,
            try_no: r.get(9)?,
            model: r.get(10)?,
            input_tokens: r.get(11)?,
            output_tokens: r.get(12)?,
            cache_read_tokens: r.get(13)?,
            cache_write_tokens: r.get(14)?,
            cost_usd: r.get(15)?,
            model_seconds: r.get(16)?,
            check_seconds: r.get(17)?,
            outcome: r.get(18)?,
            identical_bytes: r.get(19)?,
            unit_bytes: r.get(20)?,
            runs: r.get(21)?,
            coverage: r.get(22)?,
            provider: r.get(23)?,
            effort: r.get(24)?,
            ladder: r.get(25)?,
            step_index: r.get(26)?,
            run_seq: r.get(27)?,
            session_kind: r.get(28)?,
            error_kind: r.get(29)?,
            error_text: r.get(30)?,
            thinking_tokens: r.get(31)?,
            prompt_chars: r.get(32)?,
            profile_hash: r.get(33)?,
            prompt_hash: r.get(34)?,
            checker_digest: r.get(35)?,
            divergence_kind: r.get(36)?,
            sample_index: r.get(37)?,
            accepted: r.get(38)?,
            context_providers_json: r.get(39)?,
            match_pct: r.get(40)?,
            difficulty: r.get(41)?,
            diff_summary_json: r.get(42)?,
        });
    }
    Ok(out)
}
