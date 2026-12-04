//! Write operations for the scoped [`Units`] handle (`units` and `functions`).

use rusqlite::{OptionalExtension, params};

use super::record::{FunctionState, UnitDoc};
use super::{Units, encode_waiver_json};
use crate::error::{Result, to_sql_i64};

impl Units<'_> {
    /// Upserts one unit and its function rows inside an active transaction.
    ///
    /// When `is_new` is `true`, skips `DELETE FROM functions` because no prior rows exist for
    /// `(worktree, area, stem)`.
    pub(crate) fn upsert_doc_in_tx(
        &self,
        worktree: &str,
        doc: &UnitDoc,
        dirty_export: bool,
        updated_at: i64,
        is_new: bool,
    ) -> Result<()> {
        let dirty_int = i64::from(dirty_export);
        {
            let mut unit_stmt = self.db.conn.prepare_cached(
                "INSERT INTO cache.units (worktree, area, stem, class_name, dirty_export, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(worktree, area, stem) DO UPDATE SET
                     class_name   = excluded.class_name,
                     dirty_export = excluded.dirty_export,
                     updated_at   = excluded.updated_at",
            )?;
            unit_stmt.execute(params![
                worktree,
                doc.area,
                doc.stem,
                doc.class_name,
                dirty_int,
                updated_at,
            ])?;
        }
        if !is_new {
            let mut del_stmt = self.db.conn.prepare_cached(
                "DELETE FROM cache.functions WHERE worktree = ?1 AND area = ?2 AND stem = ?3",
            )?;
            del_stmt.execute(params![worktree, doc.area, doc.stem])?;
        }
        if !doc.rows.is_empty() {
            let mut fn_stmt = self.db.conn.prepare_cached(
                "INSERT INTO cache.functions (
                    worktree, address, area, stem, bytes, state,
                    source, symbol, flags, waiver_json, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?;
            for row in &doc.rows {
                let addr_i64 = to_sql_i64(row.address, "functions.address")?;
                let bytes_i64 = to_sql_i64(row.bytes, "functions.bytes")?;
                let waiver_json = encode_waiver_json(&row.waiver)?;
                let row_ts = if row.updated_at != 0 {
                    row.updated_at
                } else {
                    updated_at
                };
                fn_stmt.execute(params![
                    worktree,
                    addr_i64,
                    doc.area,
                    doc.stem,
                    bytes_i64,
                    row.state.as_str(),
                    row.source,
                    row.symbol,
                    row.flags,
                    waiver_json.as_ref(),
                    row_ts,
                ])?;
            }
        }
        Ok(())
    }

    /// Atomically upserts one unit and replaces all of its function rows for `worktree`,
    /// bumping `units_revision` in `meta`.
    pub fn upsert_doc(
        &self,
        worktree: &str,
        doc: &UnitDoc,
        dirty_export: bool,
        updated_at: i64,
    ) -> Result<()> {
        self.db.with_transaction(|db| {
            Units::new(db).upsert_doc_in_tx(worktree, doc, dirty_export, updated_at, false)?;
            db.meta().bump_units_revision()?;
            Ok(())
        })
    }

    /// Marks one unit clean (`dirty_export = 0`) after the log cache records it.
    pub fn mark_clean(&self, worktree: &str, area: &str, stem: &str) -> Result<()> {
        let mut stmt = self.db.conn.prepare_cached(
            "UPDATE cache.units SET dirty_export = 0
             WHERE worktree = ?1 AND area = ?2 AND stem = ?3",
        )?;
        stmt.execute(params![worktree, area, stem])?;
        Ok(())
    }

    /// Updates one function row's state, metadata, waiver, and timestamp, marks its parent unit
    /// `dirty_export = 1`, and bumps `units_revision` in `meta`. Returns `false` if `address` is
    /// not present.
    #[allow(clippy::too_many_arguments)]
    pub fn update_function_state(
        &self,
        worktree: &str,
        address: u64,
        state: FunctionState,
        source: &str,
        symbol: &str,
        flags: &str,
        waiver: &[u64],
        updated_at: i64,
    ) -> Result<bool> {
        let addr_i64 = to_sql_i64(address, "functions.address")?;
        let waiver_json = encode_waiver_json(waiver)?;
        self.db.with_transaction(|db| {
            let parent: Option<(String, String)> = {
                let mut stmt = db.conn.prepare_cached(
                    "UPDATE cache.functions
                     SET state = ?1, source = ?2, symbol = ?3, flags = ?4, waiver_json = ?5, updated_at = ?6
                     WHERE worktree = ?7 AND address = ?8
                     RETURNING area, stem",
                )?;
                stmt.query_row(
                    params![
                        state.as_str(),
                        source,
                        symbol,
                        flags,
                        waiver_json.as_ref(),
                        updated_at,
                        worktree,
                        addr_i64,
                    ],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
            };
            let Some((area, stem)) = parent else {
                return Ok(false);
            };
            {
                let mut unit_stmt = db.conn.prepare_cached(
                    "UPDATE cache.units SET dirty_export = 1, updated_at = ?4
                     WHERE worktree = ?1 AND area = ?2 AND stem = ?3",
                )?;
                unit_stmt.execute(params![worktree, area, stem, updated_at])?;
            }
            db.meta().bump_units_revision()?;
            Ok(true)
        })
    }

    /// Deletes one unit and its `functions` rows for `worktree`, bumping `units_revision` when
    /// any rows were removed.
    pub fn delete(&self, worktree: &str, area: &str, stem: &str) -> Result<()> {
        self.db.with_transaction(|db| {
            let fn_deleted = {
                let mut stmt = db.conn.prepare_cached(
                    "DELETE FROM cache.functions WHERE worktree = ?1 AND area = ?2 AND stem = ?3",
                )?;
                stmt.execute(params![worktree, area, stem])?
            };
            let unit_deleted = {
                let mut stmt = db.conn.prepare_cached(
                    "DELETE FROM cache.units WHERE worktree = ?1 AND area = ?2 AND stem = ?3",
                )?;
                stmt.execute(params![worktree, area, stem])?
            };
            if fn_deleted > 0 || unit_deleted > 0 {
                db.meta().bump_units_revision()?;
            }
            Ok(())
        })
    }
}
