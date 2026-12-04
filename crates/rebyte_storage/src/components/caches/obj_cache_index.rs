//! Scoped handle for `cache.obj_cache_index`: strictly ephemeral portable `.obj` and verdict
//! cache metadata indexed by cross-OS `portable_key`. Never writes to `state.db::ops`.

use rusqlite::{OptionalExtension, params};

use crate::core::database::Database;
use crate::error::{Result, from_sql_u64, to_sql_i64};

/// One portable `.obj` / verdict cache entry stored in `cache.obj_cache_index`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjCacheEntry {
    /// Cross-OS deterministic key derived from toolset, `cl.exe` SHA-256, normalized flags,
    /// normalized includes, and source/header content hashes.
    pub portable_key: String,
    /// Lowercase hex SHA-256 of the cached `.obj` blob bytes.
    pub obj_sha256: String,
    /// Byte length of the cached `.obj` blob.
    pub size_bytes: u64,
    /// Checker digest that produced `verdict_json` (empty when only `.obj` is cached).
    pub checker_digest: String,
    /// Optional serialized verdict payload produced under `checker_digest`.
    pub verdict_json: Option<String>,
    /// Optional peer ID (hex) that supplied this entry (`None` for locally compiled entries).
    pub peer_id: Option<String>,
    /// Unix timestamp (seconds) when this entry was inserted or last touched.
    pub updated_at: i64,
}

/// Summary statistics for `cache.obj_cache_index`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObjCacheStats {
    /// Total indexed portable `.obj` entries.
    pub total_entries: u64,
    /// Sum of `size_bytes` across all indexed entries.
    pub total_bytes: u64,
    /// Number of entries originally fetched from a remote peer (`peer_id IS NOT NULL`).
    pub peer_entries: u64,
    /// Number of entries carrying a non-empty cached `verdict_json`.
    pub with_verdict: u64,
}

/// Scoped handle for disposable `cache.obj_cache_index` operations.
#[derive(Clone, Copy)]
pub struct ObjCacheIndex<'a> {
    db: &'a Database,
}

impl<'a> ObjCacheIndex<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Looks up one portable `.obj` cache entry by its `portable_key`.
    pub fn get(&self, portable_key: &str) -> Result<Option<ObjCacheEntry>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT portable_key, obj_sha256, size_bytes, checker_digest,
                    verdict_json, peer_id, updated_at
             FROM cache.obj_cache_index
             WHERE portable_key = ?1",
        )?;
        stmt.query_row(params![portable_key], row_to_entry)
            .optional()?
            .transpose()
    }

    /// Inserts or updates one portable `.obj` cache entry in `cache.obj_cache_index`.
    pub fn upsert(&self, entry: &ObjCacheEntry) -> Result<()> {
        let size_sql = to_sql_i64(entry.size_bytes, "obj_cache_index.size_bytes")?;
        let mut stmt = self.db.conn.prepare_cached(
            "INSERT INTO cache.obj_cache_index (
                portable_key, obj_sha256, size_bytes, checker_digest,
                verdict_json, peer_id, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(portable_key) DO UPDATE SET
                obj_sha256     = excluded.obj_sha256,
                size_bytes     = excluded.size_bytes,
                checker_digest = excluded.checker_digest,
                verdict_json   = COALESCE(excluded.verdict_json, cache.obj_cache_index.verdict_json),
                peer_id        = COALESCE(excluded.peer_id, cache.obj_cache_index.peer_id),
                updated_at     = excluded.updated_at",
        )?;
        stmt.execute(params![
            entry.portable_key,
            entry.obj_sha256,
            size_sql,
            entry.checker_digest,
            entry.verdict_json,
            entry.peer_id,
            entry.updated_at,
        ])?;
        Ok(())
    }

    /// Removes one entry by `portable_key`, returning `true` if a row was deleted.
    pub fn delete(&self, portable_key: &str) -> Result<bool> {
        let deleted = self.db.conn.execute(
            "DELETE FROM cache.obj_cache_index WHERE portable_key = ?1",
            params![portable_key],
        )?;
        Ok(deleted > 0)
    }

    /// Updates `updated_at` for an existing entry, returning `true` if present.
    pub fn touch(&self, portable_key: &str, updated_at: i64) -> Result<bool> {
        let changed = self.db.conn.execute(
            "UPDATE cache.obj_cache_index SET updated_at = ?2 WHERE portable_key = ?1",
            params![portable_key, updated_at],
        )?;
        Ok(changed > 0)
    }

    /// Returns up to `limit` most recently updated entries.
    pub fn list_recent(&self, limit: usize) -> Result<Vec<ObjCacheEntry>> {
        let cap = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT portable_key, obj_sha256, size_bytes, checker_digest,
                    verdict_json, peer_id, updated_at
             FROM cache.obj_cache_index
             ORDER BY updated_at DESC, portable_key ASC
             LIMIT ?1",
        )?;
        let mut rows = stmt.query(params![cap])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(row_to_entry(r)??);
        }
        Ok(out)
    }

    /// Returns entries present in `cache.obj_cache_index` matching any key in `keys`.
    pub fn filter_existing(&self, keys: &[String]) -> Result<Vec<ObjCacheEntry>> {
        let mut out = Vec::new();
        for key in keys {
            if let Some(entry) = self.get(key)? {
                out.push(entry);
            }
        }
        Ok(out)
    }

    /// Returns total number of rows in `cache.obj_cache_index`.
    pub fn count(&self) -> Result<u64> {
        let n: i64 =
            self.db
                .conn
                .query_row("SELECT COUNT(*) FROM cache.obj_cache_index", [], |r| {
                    r.get(0)
                })?;
        from_sql_u64(n, "COUNT(obj_cache_index)")
    }

    /// Computes aggregate counts and byte totals for `cache.obj_cache_index`.
    pub fn stats(&self) -> Result<ObjCacheStats> {
        let (total_entries, total_bytes, peer_entries, with_verdict): (i64, i64, i64, i64) =
            self.db.conn.query_row(
                "SELECT
                    COUNT(*),
                    COALESCE(SUM(size_bytes), 0),
                    COALESCE(SUM(CASE WHEN peer_id IS NOT NULL AND peer_id != '' THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN verdict_json IS NOT NULL AND verdict_json != '' THEN 1 ELSE 0 END), 0)
                 FROM cache.obj_cache_index",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?;
        Ok(ObjCacheStats {
            total_entries: from_sql_u64(total_entries, "obj_cache_index.total_entries")?,
            total_bytes: from_sql_u64(total_bytes, "obj_cache_index.total_bytes")?,
            peer_entries: from_sql_u64(peer_entries, "obj_cache_index.peer_entries")?,
            with_verdict: from_sql_u64(with_verdict, "obj_cache_index.with_verdict")?,
        })
    }
}

fn row_to_entry(r: &rusqlite::Row<'_>) -> rusqlite::Result<Result<ObjCacheEntry>> {
    let portable_key: String = r.get(0)?;
    let obj_sha256: String = r.get(1)?;
    let size_raw: i64 = r.get(2)?;
    let checker_digest: String = r.get(3)?;
    let verdict_json: Option<String> = r.get(4)?;
    let peer_id: Option<String> = r.get(5)?;
    let updated_at: i64 = r.get(6)?;
    Ok(
        from_sql_u64(size_raw, "obj_cache_index.size_bytes").map(|size_bytes| ObjCacheEntry {
            portable_key,
            obj_sha256,
            size_bytes,
            checker_digest,
            verdict_json,
            peer_id,
            updated_at,
        }),
    )
}
