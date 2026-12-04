//! Bookkeeping of the per-checkout caches derived from the operation log: the stamps the cache
//! was built at, and the remembered source hashes with the file stats they were computed from.

use std::collections::HashMap;

use rusqlite::{OptionalExtension, params};

use super::db::Database;
use crate::error::Result;
use crate::oplog::{decode_value, encode_value};

/// A file a source hash depends on: its `engine/`-relative path, size and modification time.
pub type FileStat = (String, u64, i64);

/// A remembered source hash and the files it was computed from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedSourceHash {
    pub deps: Vec<FileStat>,
    pub hash: [u8; 32],
}

/// Scoped handle over `cache_stamps` and `source_hashes`.
#[derive(Clone, Copy)]
pub struct CacheState<'a> {
    db: &'a Database,
}

impl<'a> CacheState<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// `(log stamp, source tree stamp)` the checkout's cache was last built at.
    pub fn stamps(&self, worktree: &str) -> Result<Option<(String, String)>> {
        Ok(self
            .db
            .conn
            .prepare_cached(
                "SELECT log_stamp, tree_stamp FROM cache.cache_stamps WHERE worktree = ?1",
            )?
            .query_row(params![worktree], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?)
    }

    /// Records the stamps the checkout's cache now matches.
    pub fn set_stamps(&self, worktree: &str, log_stamp: &str, tree_stamp: &str) -> Result<()> {
        self.db.conn.execute(
            "INSERT INTO cache.cache_stamps (worktree, log_stamp, tree_stamp) VALUES (?1, ?2, ?3)
             ON CONFLICT(worktree) DO UPDATE SET log_stamp = excluded.log_stamp,
                tree_stamp = excluded.tree_stamp",
            params![worktree, log_stamp, tree_stamp],
        )?;
        Ok(())
    }

    /// Every remembered source hash under `engine_dir`, keyed by source.
    pub fn source_hashes(&self, engine_dir: &str) -> Result<HashMap<String, CachedSourceHash>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT source, deps, hash FROM cache.source_hashes WHERE engine_dir = ?1",
        )?;
        let mut rows = stmt.query(params![engine_dir])?;
        let mut out = HashMap::new();
        while let Some(row) = rows.next()? {
            let deps: Vec<u8> = row.get(1)?;
            let hash: Vec<u8> = row.get(2)?;
            let Ok(hash) = <[u8; 32]>::try_from(hash) else {
                continue;
            };
            out.insert(
                row.get(0)?,
                CachedSourceHash {
                    deps: decode_value(&deps)?,
                    hash,
                },
            );
        }
        Ok(out)
    }

    /// Remembers the hash of `source` under `engine_dir`.
    pub fn put_source_hash(
        &self,
        engine_dir: &str,
        source: &str,
        cached: &CachedSourceHash,
    ) -> Result<()> {
        self.db
            .conn
            .prepare_cached(
                "INSERT INTO cache.source_hashes (engine_dir, source, deps, hash) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(engine_dir, source) DO UPDATE SET deps = excluded.deps,
                    hash = excluded.hash",
            )?
            .execute(params![
                engine_dir,
                source,
                encode_value(&cached.deps)?,
                cached.hash.as_slice()
            ])?;
        Ok(())
    }
}
