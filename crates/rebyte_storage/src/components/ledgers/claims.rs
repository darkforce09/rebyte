//! Scoped handle (`Claims`) for branch-scoped `claims` table operations.

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::core::Database;
use crate::error::{Result, from_sql_u64, to_sql_i64};

/// Area/byte-band contributor claim (`claims`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimRecord {
    pub owner: String,
    pub area: String,
    pub min_bytes: u64,
    pub max_bytes: u64,
    pub status: String,
    pub note: String,
}

/// Scoped handle for branch-scoped `claims` table operations.
#[derive(Clone, Copy)]
pub struct Claims<'a> {
    db: &'a Database,
}

impl<'a> Claims<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Replaces all `claims` rows for `worktree` inside an active transaction.
    pub(crate) fn replace_in_tx(&self, worktree: &str, claims: &[ClaimRecord]) -> Result<()> {
        {
            let mut del = self
                .db
                .conn
                .prepare_cached("DELETE FROM cache.claims WHERE worktree = ?1")?;
            del.execute(params![worktree])?;
        }
        if !claims.is_empty() {
            let mut stmt = self.db.conn.prepare_cached(
                "INSERT INTO cache.claims (worktree, owner, area, min_bytes, max_bytes, status, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for claim in claims {
                stmt.execute(params![
                    worktree,
                    claim.owner,
                    claim.area,
                    to_sql_i64(claim.min_bytes, "claims.min_bytes")?,
                    to_sql_i64(claim.max_bytes, "claims.max_bytes")?,
                    claim.status,
                    claim.note,
                ])?;
            }
        }
        Ok(())
    }

    /// Atomically replaces all `claims` rows for `worktree` and bumps `units_revision`.
    pub fn replace(&self, worktree: &str, claims: &[ClaimRecord]) -> Result<()> {
        self.db.with_transaction(|db| {
            Claims::new(db).replace_in_tx(worktree, claims)?;
            let _ = db.meta().bump_units_revision()?;
            Ok(())
        })
    }

    /// Lists all `claims` rows for `worktree` in canonical order (`all-engine` first).
    pub fn list(&self, worktree: &str) -> Result<Vec<ClaimRecord>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT owner, area, min_bytes, max_bytes, status, note
             FROM cache.claims
             WHERE worktree = ?1
             ORDER BY (area != 'all-engine'), area ASC, min_bytes ASC, max_bytes ASC, owner ASC",
        )?;
        let mut rows = stmt.query(params![worktree])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(ClaimRecord {
                owner: r.get(0)?,
                area: r.get(1)?,
                min_bytes: from_sql_u64(r.get(2)?, "claims.min_bytes")?,
                max_bytes: from_sql_u64(r.get(3)?, "claims.max_bytes")?,
                status: r.get(4)?,
                note: r.get(5)?,
            });
        }
        Ok(out)
    }
}
