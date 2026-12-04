//! Scoped handle (`GeminiQuota`) for shared workstation cache operations on `gemini_quota`.

use rusqlite::params;

use crate::core::Database;
use crate::error::{Result, from_sql_u64, to_sql_i64};

/// Active per-key, per-model Gemini API exhaustion entry (`gemini_quota`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeminiQuotaRecord {
    pub key_index: u32,
    pub model: String,
    pub exhausted_until_epoch: u64,
    pub updated_at: i64,
}

const UPSERT_QUOTA_SQL: &str = "\
INSERT INTO cache.gemini_quota (key_index, model, exhausted_until_epoch, updated_at)
VALUES (?1, ?2, ?3, ?4)
ON CONFLICT(key_index, model) DO UPDATE SET
    exhausted_until_epoch = excluded.exhausted_until_epoch,
    updated_at = excluded.updated_at";

/// Scoped handle for Gemini API key/model exhaustion timestamps in `cache.gemini_quota`.
#[derive(Clone, Copy)]
pub struct GeminiQuota<'a> {
    db: &'a Database,
}

impl<'a> GeminiQuota<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Loads all active exhaustion rows whose `exhausted_until_epoch > now_epoch`,
    /// ordered by `(key_index, model)`.
    pub fn load_active(&self, now_epoch: u64) -> Result<Vec<GeminiQuotaRecord>> {
        let now_i64 = to_sql_i64(now_epoch, "gemini_quota.now_epoch")?;
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT key_index, model, exhausted_until_epoch, updated_at
             FROM cache.gemini_quota
             WHERE exhausted_until_epoch > ?1
             ORDER BY key_index ASC, model ASC",
        )?;
        let mut rows = stmt.query(params![now_i64])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let key_index_raw: i64 = r.get(0)?;
            let key_index = u32::try_from(key_index_raw).unwrap_or(0);
            out.push(GeminiQuotaRecord {
                key_index,
                model: r.get(1)?,
                exhausted_until_epoch: from_sql_u64(
                    r.get(2)?,
                    "gemini_quota.exhausted_until_epoch",
                )?,
                updated_at: r.get(3)?,
            });
        }
        Ok(out)
    }

    /// Upserts one `(key_index, model)` exhaustion entry.
    pub fn upsert(
        &self,
        key_index: u32,
        model: &str,
        exhausted_until_epoch: u64,
        updated_at: i64,
    ) -> Result<()> {
        let until_i64 = to_sql_i64(exhausted_until_epoch, "gemini_quota.exhausted_until_epoch")?;
        let mut stmt = self.db.conn.prepare_cached(UPSERT_QUOTA_SQL)?;
        stmt.execute(params![i64::from(key_index), model, until_i64, updated_at])?;
        Ok(())
    }

    /// Atomically replaces all `cache.gemini_quota` rows with entries still active (`until > now_epoch`).
    pub fn replace_active(
        &self,
        entries: &[(u32, String, u64)],
        now_epoch: u64,
        updated_at: i64,
    ) -> Result<usize> {
        self.db.with_transaction(|db| {
            {
                let mut del = db.conn.prepare_cached("DELETE FROM cache.gemini_quota")?;
                del.execute([])?;
            }
            let mut stored = 0usize;
            let mut stmt = db.conn.prepare_cached(UPSERT_QUOTA_SQL)?;
            for (key_index, model, until) in entries {
                if *until <= now_epoch {
                    continue;
                }
                let until_i64 = to_sql_i64(*until, "gemini_quota.exhausted_until_epoch")?;
                stmt.execute(params![i64::from(*key_index), model, until_i64, updated_at])?;
                stored += 1;
            }
            Ok(stored)
        })
    }

    /// Deletes all expired rows whose `exhausted_until_epoch <= now_epoch`.
    pub fn prune_expired(&self, now_epoch: u64) -> Result<usize> {
        let now_i64 = to_sql_i64(now_epoch, "gemini_quota.now_epoch")?;
        let mut stmt = self
            .db
            .conn
            .prepare_cached("DELETE FROM cache.gemini_quota WHERE exhausted_until_epoch <= ?1")?;
        let deleted = stmt.execute(params![now_i64])?;
        Ok(deleted)
    }
}
