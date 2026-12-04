//! Scoped `worktrees` handle and row type for registered worktree sessions and cleanup.

use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::db::Database;
use crate::error::Result;

/// Registered worktree session row (`worktrees`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeRecord {
    pub worktree: String,
    pub checkout_path: String,
    pub branch: String,
    pub git_head: String,
    pub registered_at: i64,
    pub last_seen_at: i64,
}

/// Scoped handle for registered `worktrees` operations on a [`Database`].
#[derive(Clone, Copy)]
pub struct Worktrees<'a> {
    db: &'a Database,
}

impl<'a> Worktrees<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Registers or refreshes one worktree session row in `worktrees`.
    pub fn upsert(&self, record: &WorktreeRecord) -> Result<()> {
        let mut stmt = self.db.conn.prepare_cached(
            "INSERT INTO worktrees (worktree, checkout_path, branch, git_head, registered_at, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(worktree) DO UPDATE SET
                 checkout_path = excluded.checkout_path,
                 branch        = CASE WHEN excluded.branch != '' THEN excluded.branch ELSE worktrees.branch END,
                 git_head      = CASE WHEN excluded.git_head != '' THEN excluded.git_head ELSE worktrees.git_head END,
                 last_seen_at  = excluded.last_seen_at",
        )?;
        stmt.execute(params![
            record.worktree,
            record.checkout_path,
            record.branch,
            record.git_head,
            record.registered_at,
            record.last_seen_at,
        ])?;
        Ok(())
    }

    /// Lists all registered worktrees ordered by `worktree ASC`.
    pub fn list(&self) -> Result<Vec<WorktreeRecord>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT worktree, checkout_path, branch, git_head, registered_at, last_seen_at
             FROM worktrees ORDER BY worktree ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(WorktreeRecord {
                worktree: row.get(0)?,
                checkout_path: row.get(1)?,
                branch: row.get(2)?,
                git_head: row.get(3)?,
                registered_at: row.get(4)?,
                last_seen_at: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Removes a worktree and its per-checkout cache rows (`functions`, `units`,
    /// `claims`, `waivers`, `cache_stamps`, `worktrees`), bumping
    /// `units_revision` and NEVER touching permanent `jobs` or `calls` history.
    pub fn remove(&self, worktree: &str) -> Result<()> {
        self.db.with_transaction(|db| {
            for sql in [
                "DELETE FROM cache.functions WHERE worktree = ?1",
                "DELETE FROM cache.units WHERE worktree = ?1",
                "DELETE FROM cache.claims WHERE worktree = ?1",
                "DELETE FROM cache.waivers WHERE worktree = ?1",
                "DELETE FROM cache.cache_stamps WHERE worktree = ?1",
                "DELETE FROM main.worktrees WHERE worktree = ?1",
            ] {
                let mut stmt = db.conn.prepare_cached(sql)?;
                stmt.execute(params![worktree])?;
            }
            let _ = db.meta().bump_units_revision()?;
            Ok(())
        })
    }
}
