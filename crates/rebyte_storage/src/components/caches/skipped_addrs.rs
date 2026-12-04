//! Scoped handle (`SkippedAddrs`) for shared workstation cache operations on `skipped_addrs`.

use std::collections::HashSet;

use rusqlite::params;

use crate::core::Database;
use crate::error::{Result, from_sql_u64, to_sql_i64};

/// Compiler-generated or thunk skip entry (`skipped_addrs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedAddrRecord {
    pub address: u64,
    pub reason: String,
}

const META_KEY_SKIPPED_POPULATED: &str = "skipped_addrs_populated";

const UPSERT_SKIPPED_SQL: &str = "\
INSERT INTO cache.skipped_addrs (address, reason) VALUES (?1, ?2)
ON CONFLICT(address) DO UPDATE SET reason = excluded.reason";

/// Scoped handle for compiler-generated and thunk skip entries in `cache.skipped_addrs`.
#[derive(Clone, Copy)]
pub struct SkippedAddrs<'a> {
    db: &'a Database,
}

impl<'a> SkippedAddrs<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Inserts or updates one compiler-generated/thunk skip entry in `cache.skipped_addrs`
    /// and bumps `units_revision` in `meta`.
    pub fn upsert(&self, address: u64, reason: &str) -> Result<()> {
        let addr_i64 = to_sql_i64(address, "skipped_addrs.address")?;
        self.db.with_transaction(|db| {
            {
                let mut stmt = db.conn.prepare_cached(UPSERT_SKIPPED_SQL)?;
                stmt.execute(params![addr_i64, reason])?;
            }
            db.meta().bump_units_revision()?;
            Ok(())
        })
    }

    /// Lists all `cache.skipped_addrs` entries ordered by `address ASC`.
    pub fn list(&self) -> Result<Vec<SkippedAddrRecord>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, reason FROM cache.skipped_addrs ORDER BY address ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(SkippedAddrRecord {
                address: from_sql_u64(r.get(0)?, "skipped_addrs.address")?,
                reason: r.get(1)?,
            });
        }
        Ok(out)
    }

    /// Loads all skipped virtual addresses into a [`HashSet`] without reading `reason`.
    pub fn load_set(&self) -> Result<HashSet<u64>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT address FROM cache.skipped_addrs")?;
        let mut rows = stmt.query([])?;
        let mut out = HashSet::new();
        while let Some(r) = rows.next()? {
            out.insert(from_sql_u64(r.get(0)?, "skipped_addrs.address")?);
        }
        Ok(out)
    }

    /// Returns `true` when `cache.skipped_addrs` has been populated at least once.
    pub fn has_populated(&self) -> Result<bool> {
        Ok(self.db.meta().get(META_KEY_SKIPPED_POPULATED)?.as_deref() == Some("1"))
    }

    /// Atomically replaces all `cache.skipped_addrs` rows, marks the table populated in `meta`,
    /// and bumps `units_revision`.
    pub fn replace(&self, entries: &[(u64, String)]) -> Result<usize> {
        self.db.with_transaction(|db| {
            {
                let mut del = db.conn.prepare_cached("DELETE FROM cache.skipped_addrs")?;
                del.execute([])?;
            }
            if !entries.is_empty() {
                let mut stmt = db.conn.prepare_cached(UPSERT_SKIPPED_SQL)?;
                for (addr, reason) in entries {
                    stmt.execute(params![to_sql_i64(*addr, "skipped_addrs.address")?, reason])?;
                }
            }
            db.meta().set(META_KEY_SKIPPED_POPULATED, "1")?;
            db.meta().bump_units_revision()?;
            Ok(entries.len())
        })
    }
}
