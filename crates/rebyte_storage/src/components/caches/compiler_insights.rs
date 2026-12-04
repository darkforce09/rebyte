//! Scoped handle for `cache.compiler_insights`: strictly ephemeral mined MSVC 14.43
//! failure-to-fix cookbook entries cached in disposable `cache.db` (zero writes to `state.db::ops`).

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::core::database::Database;
use crate::core::{format_hex_addr, parse_hex_u64};
use crate::error::{Error, Result};

/// One mined MSVC 14.43 failure/recovery cookbook entry stored in `cache.compiler_insights`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompilerInsightRecord {
    /// Autoincrement row ID assigned by SQLite (`None` prior to insertion).
    pub id: Option<i64>,
    /// Stable unique slug identifying the recurring pattern category.
    pub pattern_key: String,
    /// Primary failure or divergence category associated with the pattern.
    pub divergence_kind: String,
    /// Concise description of the recurring MSVC 14.43 codegen or build symptom.
    pub msvc_pattern: String,
    /// Actionable C++ rewrite or diagnostic hint mined from recovered functions.
    pub fix_hint: String,
    /// Number of distinct `(failed -> accepted)` recovery transitions supporting this rule.
    pub support_count: u64,
    /// Empirical recovery confidence in `0.0..=1.0`.
    pub confidence: f64,
    /// Representative recovered function virtual addresses.
    pub example_addrs: Vec<u64>,
    /// Unix timestamp (seconds) when this entry was mined or refreshed.
    pub updated_at: i64,
}

/// Scoped handle for strictly ephemeral `cache.compiler_insights` operations.
#[derive(Clone, Copy)]
pub struct CompilerInsights<'a> {
    db: &'a Database,
}

impl<'a> CompilerInsights<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Inserts or updates one mined insight keyed by `pattern_key`, returning its row ID.
    pub fn upsert(&self, record: &CompilerInsightRecord) -> Result<i64> {
        let example_addrs_json = encode_addrs_json(&record.example_addrs)?;
        let support_i64 = i64::try_from(record.support_count).unwrap_or(i64::MAX);
        let mut stmt = self.db.conn.prepare_cached(
            "INSERT INTO cache.compiler_insights (
                pattern_key, divergence_kind, msvc_pattern, fix_hint,
                support_count, confidence, example_addrs_json, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(pattern_key) DO UPDATE SET
                divergence_kind = excluded.divergence_kind,
                msvc_pattern = excluded.msvc_pattern,
                fix_hint = excluded.fix_hint,
                support_count = excluded.support_count,
                confidence = excluded.confidence,
                example_addrs_json = excluded.example_addrs_json,
                updated_at = excluded.updated_at",
        )?;
        stmt.execute(params![
            record.pattern_key,
            record.divergence_kind,
            record.msvc_pattern,
            record.fix_hint,
            support_i64,
            record.confidence,
            example_addrs_json,
            record.updated_at,
        ])?;
        let mut id_stmt = self
            .db
            .conn
            .prepare_cached("SELECT id FROM cache.compiler_insights WHERE pattern_key = ?1")?;
        let id: i64 = id_stmt.query_row(params![record.pattern_key], |r| r.get(0))?;
        Ok(id)
    }

    /// Atomically replaces all cached compiler insights with `records`.
    pub fn replace_all(&self, records: &[CompilerInsightRecord]) -> Result<usize> {
        self.db.with_transaction(|db| {
            db.conn.execute("DELETE FROM cache.compiler_insights", [])?;
            let handle = db.compiler_insights();
            for rec in records {
                handle.upsert(rec)?;
            }
            Ok(records.len())
        })
    }

    /// Looks up one cached compiler insight by its unique `pattern_key`.
    pub fn get(&self, pattern_key: &str) -> Result<Option<CompilerInsightRecord>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT id, pattern_key, divergence_kind, msvc_pattern, fix_hint,
                    support_count, confidence, example_addrs_json, updated_at
             FROM cache.compiler_insights
             WHERE pattern_key = ?1",
        )?;
        stmt.query_row(params![pattern_key], row_to_record)
            .optional()?
            .transpose()
    }

    /// Lists cached compiler insights ranked by `support_count DESC, confidence DESC, pattern_key ASC`.
    pub fn list(&self, limit: Option<usize>) -> Result<Vec<CompilerInsightRecord>> {
        let limit_i64 = match limit {
            Some(n) => i64::try_from(n).unwrap_or(i64::MAX),
            None => -1,
        };
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT id, pattern_key, divergence_kind, msvc_pattern, fix_hint,
                    support_count, confidence, example_addrs_json, updated_at
             FROM cache.compiler_insights
             ORDER BY support_count DESC, confidence DESC, pattern_key ASC
             LIMIT ?1",
        )?;
        collect_rows(stmt.query(params![limit_i64])?)
    }

    /// Lists cached compiler insights matching `divergence_kind`, ranked by support and confidence.
    pub fn list_for_divergence(
        &self,
        divergence_kind: &str,
        limit: usize,
    ) -> Result<Vec<CompilerInsightRecord>> {
        let limit_i64 = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT id, pattern_key, divergence_kind, msvc_pattern, fix_hint,
                    support_count, confidence, example_addrs_json, updated_at
             FROM cache.compiler_insights
             WHERE divergence_kind = ?1
             ORDER BY support_count DESC, confidence DESC, pattern_key ASC
             LIMIT ?2",
        )?;
        collect_rows(stmt.query(params![divergence_kind, limit_i64])?)
    }

    /// Deletes one insight by `pattern_key`, returning `true` if a row existed.
    pub fn delete(&self, pattern_key: &str) -> Result<bool> {
        let deleted = self.db.conn.execute(
            "DELETE FROM cache.compiler_insights WHERE pattern_key = ?1",
            params![pattern_key],
        )?;
        Ok(deleted > 0)
    }

    /// Removes all rows from `cache.compiler_insights`, returning the number of rows deleted.
    pub fn clear(&self) -> Result<usize> {
        let deleted = self
            .db
            .conn
            .execute("DELETE FROM cache.compiler_insights", [])?;
        Ok(deleted)
    }

    /// Returns the total number of rows currently stored in `cache.compiler_insights`.
    pub fn count(&self) -> Result<usize> {
        let n: i64 =
            self.db
                .conn
                .query_row("SELECT COUNT(*) FROM cache.compiler_insights", [], |r| {
                    r.get(0)
                })?;
        Ok(n.max(0) as usize)
    }
}

fn encode_addrs_json(addrs: &[u64]) -> Result<String> {
    let hex_list: Vec<String> = addrs.iter().map(|a| format_hex_addr(*a)).collect();
    serde_json::to_string(&hex_list).map_err(|e| Error::InvalidArgument(e.to_string()))
}

fn decode_addrs_json(raw: &str) -> Result<Vec<u64>> {
    let items: Vec<serde_json::Value> = serde_json::from_str(raw)
        .map_err(|e| Error::InvalidArgument(format!("invalid example_addrs_json: {e}")))?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        match item {
            serde_json::Value::String(s) => {
                let va = parse_hex_u64(&s).ok_or_else(|| {
                    Error::InvalidArgument(format!("invalid hex example address `{s}`"))
                })?;
                out.push(va);
            }
            serde_json::Value::Number(n) => {
                let va = n.as_u64().ok_or_else(|| {
                    Error::InvalidArgument(format!("invalid numeric example address `{n}`"))
                })?;
                out.push(va);
            }
            other => {
                return Err(Error::InvalidArgument(format!(
                    "unexpected example_addrs_json entry `{other}`"
                )));
            }
        }
    }
    Ok(out)
}

fn row_to_record(r: &rusqlite::Row<'_>) -> rusqlite::Result<Result<CompilerInsightRecord>> {
    let id: i64 = r.get(0)?;
    let pattern_key: String = r.get(1)?;
    let divergence_kind: String = r.get(2)?;
    let msvc_pattern: String = r.get(3)?;
    let fix_hint: String = r.get(4)?;
    let support_count: i64 = r.get(5)?;
    let confidence: f64 = r.get(6)?;
    let example_addrs_json: String = r.get(7)?;
    let updated_at: i64 = r.get(8)?;
    Ok(
        decode_addrs_json(&example_addrs_json).map(|example_addrs| CompilerInsightRecord {
            id: Some(id),
            pattern_key,
            divergence_kind,
            msvc_pattern,
            fix_hint,
            support_count: support_count.max(0) as u64,
            confidence,
            example_addrs,
            updated_at,
        }),
    )
}

fn collect_rows(mut rows: rusqlite::Rows<'_>) -> Result<Vec<CompilerInsightRecord>> {
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        out.push(row_to_record(row)??);
    }
    Ok(out)
}
