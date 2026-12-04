//! Scoped handle (`Verdicts`) for shared workstation cache operations on `verdicts`.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

use rusqlite::{OptionalExtension, params};

use crate::core::Database;
use crate::error::{Error, Result, from_sql_u64, to_sql_i64};

/// Minimum valid agreed emulation runs required for a 100%-covered `not-covered` verdict to
/// qualify for promotion to `equivalent` (mirrors `seed_loop`'s `min_runs.min(200)` gate).
pub const MIN_PROMOTABLE_RUNS: u64 = 200;

/// One `review` function whose latest cached verdict indicates it is stale and eligible for
/// re-verification via `rebyte verify --update`, or low-run (`coverage == 1.0` with `<200` runs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleReviewRow {
    pub area: String,
    pub stem: String,
    pub address: u64,
    pub verdict: String,
    pub runs: u64,
    pub missed_total: u64,
}

/// Equivalence verdict cache entry (`verdicts`).
#[derive(Debug, Clone, PartialEq)]
pub struct VerdictRecord {
    pub fingerprint: String,
    pub address: u64,
    pub checker_digest: String,
    pub verdict: String,
    pub seed: u64,
    pub runs: u64,
    pub skipped: u64,
    pub coverage: f64,
    pub missed_total: u64,
    pub stopped: String,
    pub seconds: f64,
    pub signature: String,
    pub detail: Vec<String>,
    pub missed: Vec<String>,
    pub statuses: BTreeMap<String, u64>,
    pub divergence_json: Option<String>,
    pub created_at: i64,
}

const UPSERT_VERDICT_SQL: &str = "\
INSERT INTO cache.verdicts (
    fingerprint, address, checker_digest, verdict, seed, runs, skipped,
    coverage, missed_total, stopped, seconds, signature,
    detail_json, missed_json, statuses_json, divergence_json, created_at
) VALUES (
    ?1, ?2, ?3, ?4, ?5, ?6, ?7,
    ?8, ?9, ?10, ?11, ?12,
    ?13, ?14, ?15, ?16, ?17
)
ON CONFLICT(fingerprint) DO UPDATE SET
    address         = excluded.address,
    checker_digest  = excluded.checker_digest,
    verdict         = excluded.verdict,
    seed            = excluded.seed,
    runs            = excluded.runs,
    skipped         = excluded.skipped,
    coverage        = excluded.coverage,
    missed_total    = excluded.missed_total,
    stopped         = excluded.stopped,
    seconds         = excluded.seconds,
    signature       = excluded.signature,
    detail_json     = excluded.detail_json,
    missed_json     = excluded.missed_json,
    statuses_json   = excluded.statuses_json,
    divergence_json = excluded.divergence_json,
    created_at      = excluded.created_at";

const SELECT_VERDICT_BY_FP_SQL: &str = "\
SELECT fingerprint, address, checker_digest, verdict, seed, runs, skipped,
       coverage, missed_total, stopped, seconds, signature,
       detail_json, missed_json, statuses_json, divergence_json, created_at
FROM cache.verdicts WHERE fingerprint = ?1";

const SELECT_VERDICTS_BY_ADDR_SQL: &str = "\
SELECT fingerprint, address, checker_digest, verdict, seed, runs, skipped,
       coverage, missed_total, stopped, seconds, signature,
       detail_json, missed_json, statuses_json, divergence_json, created_at
FROM cache.verdicts WHERE address = ?1
ORDER BY created_at DESC";

/// Scoped handle for the shared `verdicts` equivalence cache table.
#[derive(Clone, Copy)]
pub struct Verdicts<'a> {
    db: &'a Database,
}

impl<'a> Verdicts<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Inserts or updates one cached equivalence verdict keyed by `fingerprint`.
    pub fn upsert(&self, v: &VerdictRecord) -> Result<()> {
        let mut stmt = self.db.conn.prepare_cached(UPSERT_VERDICT_SQL)?;
        exec_upsert(&mut stmt, v)
    }

    /// Inserts or updates a batch of cached verdicts inside a single transaction.
    pub fn upsert_batch(&self, records: &[VerdictRecord]) -> Result<usize> {
        if records.is_empty() {
            return Ok(0);
        }
        self.db.with_transaction(|db| {
            let mut stmt = db.conn.prepare_cached(UPSERT_VERDICT_SQL)?;
            for v in records {
                exec_upsert(&mut stmt, v)?;
            }
            Ok(records.len())
        })
    }

    /// Fetches one cached verdict by its `fingerprint`.
    pub fn get(&self, fingerprint: &str) -> Result<Option<VerdictRecord>> {
        let mut stmt = self.db.conn.prepare_cached(SELECT_VERDICT_BY_FP_SQL)?;
        let mut rows = stmt.query(params![fingerprint])?;
        rows.next()?.map(row_to_verdict).transpose()
    }

    /// Lists all cached verdicts for `address`, newest first (`created_at DESC`).
    pub fn list_by_address(&self, address: u64) -> Result<Vec<VerdictRecord>> {
        let addr_i64 = to_sql_i64(address, "verdicts.address")?;
        let mut stmt = self.db.conn.prepare_cached(SELECT_VERDICTS_BY_ADDR_SQL)?;
        let mut rows = stmt.query(params![addr_i64])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(row_to_verdict(r)?);
        }
        Ok(out)
    }

    /// The checker digest of the most recently written verdict, if any.
    pub fn latest_checker_digest(&self) -> Result<Option<String>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT checker_digest FROM cache.verdicts ORDER BY created_at DESC, rowid DESC LIMIT 1",
        )?;
        Ok(stmt.query_row([], |r| r.get(0)).optional()?)
    }

    /// Returns total number of rows cached in `cache.verdicts`.
    pub fn count(&self) -> Result<u64> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT COUNT(*) FROM cache.verdicts")?;
        let count: i64 = stmt.query_row([], |r| r.get(0))?;
        from_sql_u64(count, "COUNT(verdicts)")
    }

    /// Finds functions recorded as `review` in `worktree` whose latest cached verdict is
    /// already passing (`identical`/`equivalent`) or has `missed_total = 0` with at least
    /// [`MIN_PROMOTABLE_RUNS`] valid runs without timing out.
    pub fn list_stale_reviews(&self, worktree: &str) -> Result<Vec<StaleReviewRow>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT f.area, f.stem, f.address, v.verdict, v.runs, v.missed_total
             FROM cache.functions f
             JOIN cache.verdicts v ON v.rowid = (
                 SELECT v2.rowid FROM cache.verdicts v2
                 WHERE v2.address = f.address
                 ORDER BY v2.created_at DESC, v2.rowid DESC
                 LIMIT 1
             )
             WHERE f.worktree = ?1
               AND f.state = 'review'
               AND v.stopped != 'time budget'
               AND (
                   v.verdict IN ('identical', 'equivalent')
                   OR (v.verdict = 'not-covered' AND v.missed_total = 0 AND v.runs >= ?2)
               )
             ORDER BY f.area ASC, f.stem ASC, f.address ASC",
        )?;
        let mut rows = stmt.query(params![worktree, MIN_PROMOTABLE_RUNS as i64])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(StaleReviewRow {
                area: r.get(0)?,
                stem: r.get(1)?,
                address: from_sql_u64(r.get(2)?, "stale_reviews.address")?,
                verdict: r.get(3)?,
                runs: from_sql_u64(r.get(4)?, "stale_reviews.runs")?,
                missed_total: from_sql_u64(r.get(5)?, "stale_reviews.missed_total")?,
            });
        }
        Ok(out)
    }

    /// Finds `review` functions in `worktree` whose latest non-timed-out cached verdict reached
    /// `missed_total = 0` (`coverage = 1.0`) but recorded fewer than `min_runs` valid runs due
    /// to skipped/faulting seeds.
    pub fn list_low_run_reviews(
        &self,
        worktree: &str,
        min_runs: u64,
    ) -> Result<Vec<StaleReviewRow>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT f.area, f.stem, f.address, v.verdict, v.runs, v.missed_total
             FROM cache.functions f
             JOIN cache.verdicts v ON v.rowid = (
                 SELECT v2.rowid FROM cache.verdicts v2
                 WHERE v2.address = f.address
                 ORDER BY v2.created_at DESC, v2.rowid DESC
                 LIMIT 1
             )
             WHERE f.worktree = ?1
               AND f.state = 'review'
               AND v.stopped != 'time budget'
               AND v.verdict = 'not-covered'
               AND v.missed_total = 0
               AND v.runs < ?2
             ORDER BY f.area ASC, f.stem ASC, f.address ASC",
        )?;
        let mut rows = stmt.query(params![worktree, min_runs as i64])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(StaleReviewRow {
                area: r.get(0)?,
                stem: r.get(1)?,
                address: from_sql_u64(r.get(2)?, "low_run_reviews.address")?,
                verdict: r.get(3)?,
                runs: from_sql_u64(r.get(4)?, "low_run_reviews.runs")?,
                missed_total: from_sql_u64(r.get(5)?, "low_run_reviews.missed_total")?,
            });
        }
        Ok(out)
    }

    /// Returns the newest cached `checker_digest` recorded per function address in `cache.verdicts`.
    pub fn latest_checker_digests(&self) -> Result<HashMap<u64, String>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, checker_digest
             FROM cache.verdicts
             ORDER BY created_at ASC, rowid ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = HashMap::new();
        while let Some(r) = rows.next()? {
            let addr = from_sql_u64(r.get(0)?, "verdicts.address")?;
            let digest: String = r.get(1)?;
            if !digest.is_empty() {
                out.insert(addr, digest);
            }
        }
        Ok(out)
    }
}

fn exec_upsert(stmt: &mut rusqlite::CachedStatement<'_>, v: &VerdictRecord) -> Result<()> {
    let detail_json: Cow<'static, str> = if v.detail.is_empty() {
        Cow::Borrowed("[]")
    } else {
        Cow::Owned(
            serde_json::to_string(&v.detail).map_err(|source| Error::Json {
                context: "verdicts.detail_json".to_string(),
                source,
            })?,
        )
    };
    let missed_json: Cow<'static, str> = if v.missed.is_empty() {
        Cow::Borrowed("[]")
    } else {
        Cow::Owned(
            serde_json::to_string(&v.missed).map_err(|source| Error::Json {
                context: "verdicts.missed_json".to_string(),
                source,
            })?,
        )
    };
    let statuses_json: Cow<'static, str> = if v.statuses.is_empty() {
        Cow::Borrowed("{}")
    } else {
        Cow::Owned(
            serde_json::to_string(&v.statuses).map_err(|source| Error::Json {
                context: "verdicts.statuses_json".to_string(),
                source,
            })?,
        )
    };
    // Preserve all 64 bits of `seed` (including bit 63) across SQLite's signed `INTEGER`.
    let seed_bits = v.seed as i64;
    stmt.execute(params![
        v.fingerprint,
        to_sql_i64(v.address, "verdicts.address")?,
        v.checker_digest,
        v.verdict,
        seed_bits,
        to_sql_i64(v.runs, "verdicts.runs")?,
        to_sql_i64(v.skipped, "verdicts.skipped")?,
        v.coverage,
        to_sql_i64(v.missed_total, "verdicts.missed_total")?,
        v.stopped,
        v.seconds,
        v.signature,
        detail_json.as_ref(),
        missed_json.as_ref(),
        statuses_json.as_ref(),
        v.divergence_json,
        v.created_at,
    ])?;
    Ok(())
}

fn col_str<'a>(r: &'a rusqlite::Row<'_>, idx: usize) -> Result<&'a str> {
    r.get_ref(idx)?.as_str().map_err(|e| {
        Error::from(rusqlite::Error::FromSqlConversionFailure(
            idx,
            rusqlite::types::Type::Text,
            Box::new(e),
        ))
    })
}

fn row_to_verdict(r: &rusqlite::Row<'_>) -> Result<VerdictRecord> {
    let detail_raw = col_str(r, 12)?;
    let detail: Vec<String> = if detail_raw == "[]" {
        Vec::new()
    } else {
        serde_json::from_str(detail_raw).map_err(|source| Error::Json {
            context: "verdicts.detail_json".to_string(),
            source,
        })?
    };
    let missed_raw = col_str(r, 13)?;
    let missed: Vec<String> = if missed_raw == "[]" {
        Vec::new()
    } else {
        serde_json::from_str(missed_raw).map_err(|source| Error::Json {
            context: "verdicts.missed_json".to_string(),
            source,
        })?
    };
    let statuses_raw = col_str(r, 14)?;
    let statuses: BTreeMap<String, u64> = if statuses_raw == "{}" {
        BTreeMap::new()
    } else {
        serde_json::from_str(statuses_raw).map_err(|source| Error::Json {
            context: "verdicts.statuses_json".to_string(),
            source,
        })?
    };
    let raw_seed: i64 = r.get(4)?;
    Ok(VerdictRecord {
        fingerprint: r.get(0)?,
        address: from_sql_u64(r.get(1)?, "verdicts.address")?,
        checker_digest: r.get(2)?,
        verdict: r.get(3)?,
        seed: raw_seed as u64,
        runs: from_sql_u64(r.get(5)?, "verdicts.runs")?,
        skipped: from_sql_u64(r.get(6)?, "verdicts.skipped")?,
        coverage: r.get(7)?,
        missed_total: from_sql_u64(r.get(8)?, "verdicts.missed_total")?,
        stopped: r.get(9)?,
        seconds: r.get(10)?,
        signature: r.get(11)?,
        detail,
        missed,
        statuses,
        divergence_json: r.get(15)?,
        created_at: r.get(16)?,
    })
}
