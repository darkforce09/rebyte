//! Scoped handle for `cache.kuna_cache`: disposable Kuna PE64 decompilation cache keyed by
//! `(address, assertion_hash, kuna_commit)`.

use rusqlite::{OptionalExtension, params};

use crate::core::database::Database;
use crate::error::{Result, from_sql_u64, to_sql_i64};

/// One cached Kuna decompilation result stored in `cache.kuna_cache`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KunaCacheRecord {
    pub address: u64,
    pub assertion_hash: String,
    pub kuna_commit: String,
    pub pseudo_c: String,
    pub assertions_applied: u64,
    pub assertions_rejected: u64,
    pub updated_at: i64,
}

/// Scoped handle for `cache.kuna_cache` operations.
#[derive(Clone, Copy)]
pub struct KunaCache<'a> {
    db: &'a Database,
}

impl<'a> KunaCache<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Looks up one cached Kuna decompilation for `(address, assertion_hash, kuna_commit)`.
    pub fn get(
        &self,
        address: u64,
        assertion_hash: &str,
        kuna_commit: &str,
    ) -> Result<Option<KunaCacheRecord>> {
        let addr_sql = to_sql_i64(address, "kuna_cache.address")?;
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, assertion_hash, kuna_commit, pseudo_c,
                    assertions_applied, assertions_rejected, updated_at
             FROM cache.kuna_cache
             WHERE address = ?1 AND assertion_hash = ?2 AND kuna_commit = ?3",
        )?;
        let Some((addr, assertion_hash, kuna_commit, pseudo_c, applied, rejected, updated_at)) =
            stmt.query_row(params![addr_sql, assertion_hash, kuna_commit], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                ))
            })
            .optional()?
        else {
            return Ok(None);
        };
        Ok(Some(KunaCacheRecord {
            address: from_sql_u64(addr, "kuna_cache.address")?,
            assertion_hash,
            kuna_commit,
            pseudo_c,
            assertions_applied: applied.max(0) as u64,
            assertions_rejected: rejected.max(0) as u64,
            updated_at,
        }))
    }

    /// Inserts or updates a batch of cached Kuna decompilations atomically.
    pub fn upsert_batch(&self, rows: &[KunaCacheRecord]) -> Result<usize> {
        if rows.is_empty() {
            return Ok(0);
        }
        self.db.with_transaction(|db| {
            let mut stmt = db.conn.prepare_cached(
                "INSERT INTO cache.kuna_cache (
                    address, assertion_hash, kuna_commit, pseudo_c,
                    assertions_applied, assertions_rejected, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(address, assertion_hash, kuna_commit) DO UPDATE SET
                    pseudo_c = excluded.pseudo_c,
                    assertions_applied = excluded.assertions_applied,
                    assertions_rejected = excluded.assertions_rejected,
                    updated_at = excluded.updated_at",
            )?;
            for row in rows {
                stmt.execute(params![
                    to_sql_i64(row.address, "kuna_cache.address")?,
                    row.assertion_hash,
                    row.kuna_commit,
                    row.pseudo_c,
                    i64::try_from(row.assertions_applied).unwrap_or(i64::MAX),
                    i64::try_from(row.assertions_rejected).unwrap_or(i64::MAX),
                    row.updated_at,
                ])?;
            }
            Ok(rows.len())
        })
    }

    /// Counts cached Kuna decompilation rows.
    pub fn count(&self) -> Result<usize> {
        let n: i64 = self
            .db
            .conn
            .query_row("SELECT COUNT(*) FROM cache.kuna_cache", [], |r| r.get(0))?;
        Ok(n.max(0) as usize)
    }
}
