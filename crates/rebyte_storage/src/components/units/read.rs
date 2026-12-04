//! Read and projection queries for the scoped [`Units`] handle (`units` and `functions`).

use rusqlite::{OptionalExtension, params};

use super::record::{FunctionRow, StateSummaryRow, UiUnitIndex, UiUnitMeta, UnitDoc, UnitRecord};
use super::{
    Units, collect_strings, collect_unit_headers, collect_unit_records, merge_function_rows,
    merge_ui_rows, row_to_function,
};
use crate::error::{Result, from_sql_u64, to_sql_i64};

impl Units<'_> {
    /// Loads one full unit (header + address-sorted function rows) for `worktree`.
    pub fn load_doc(&self, worktree: &str, area: &str, stem: &str) -> Result<Option<UnitDoc>> {
        let class_name: Option<String> = {
            let mut stmt = self.db.conn.prepare_cached(
                "SELECT class_name FROM cache.units WHERE worktree = ?1 AND area = ?2 AND stem = ?3",
            )?;
            stmt.query_row(params![worktree, area, stem], |r| r.get(0))
                .optional()?
        };
        let Some(class_name) = class_name else {
            return Ok(None);
        };
        let rows = self.load_unit_functions(worktree, area, stem)?;
        Ok(Some(UnitDoc {
            area: area.to_string(),
            stem: stem.to_string(),
            class_name,
            rows,
        }))
    }

    /// Lists unit metadata rows for `worktree` (optionally filtered by `area`).
    pub fn list(&self, worktree: &str, area: Option<&str>) -> Result<Vec<UnitRecord>> {
        match area {
            Some(area) => {
                let mut stmt = self.db.conn.prepare_cached(
                    "SELECT worktree, area, stem, class_name, dirty_export, updated_at
                     FROM cache.units WHERE worktree = ?1 AND area = ?2 ORDER BY area ASC, stem ASC",
                )?;
                collect_unit_records(stmt.query(params![worktree, area])?)
            }
            None => {
                let mut stmt = self.db.conn.prepare_cached(
                    "SELECT worktree, area, stem, class_name, dirty_export, updated_at
                     FROM cache.units WHERE worktree = ?1 ORDER BY area ASC, stem ASC",
                )?;
                collect_unit_records(stmt.query(params![worktree])?)
            }
        }
    }

    /// Lists `(area, stem)` pairs for all units with `dirty_export != 0` in `worktree`.
    pub fn list_dirty(&self, worktree: &str) -> Result<Vec<(String, String)>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT area, stem FROM cache.units
             WHERE worktree = ?1 AND dirty_export != 0 ORDER BY area ASC, stem ASC",
        )?;
        let mut rows = stmt.query(params![worktree])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push((r.get(0)?, r.get(1)?));
        }
        Ok(out)
    }

    /// Lists distinct worktree names that currently hold any `dirty_export != 0` unit.
    pub fn list_worktrees_with_dirty(&self) -> Result<Vec<String>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT DISTINCT worktree FROM cache.units WHERE dirty_export != 0 ORDER BY worktree ASC",
        )?;
        collect_strings(stmt.query([])?)
    }

    /// Finds one function row and its `(area, stem)` by `address` in `worktree`.
    pub fn find_function(
        &self,
        worktree: &str,
        address: u64,
    ) -> Result<Option<(String, String, FunctionRow)>> {
        let addr_i64 = to_sql_i64(address, "functions.address")?;
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT area, stem, bytes, state, source, symbol, flags, waiver_json, updated_at
             FROM cache.functions WHERE worktree = ?1 AND address = ?2",
        )?;
        let mut rows = stmt.query(params![worktree, addr_i64])?;
        let Some(r) = rows.next()? else {
            return Ok(None);
        };
        Ok(Some((
            r.get(0)?,
            r.get(1)?,
            row_to_function(r, address, 2)?,
        )))
    }

    /// Lists distinct sorted area names in `cache.units` for `worktree`.
    pub fn list_areas(&self, worktree: &str) -> Result<Vec<String>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT DISTINCT area FROM cache.units WHERE worktree = ?1 ORDER BY area ASC",
        )?;
        collect_strings(stmt.query(params![worktree])?)
    }

    /// Bulk-loads all units (and their address-sorted function rows) for `worktree`
    /// in two index-ordered queries merged linearly (optionally filtered to one `area`).
    pub fn load_all_docs(&self, worktree: &str, area: Option<&str>) -> Result<Vec<UnitDoc>> {
        let mut docs = match area {
            Some(area) => {
                let mut stmt = self.db.conn.prepare_cached(
                    "SELECT area, stem, class_name FROM cache.units
                     WHERE worktree = ?1 AND area = ?2 ORDER BY area ASC, stem ASC",
                )?;
                collect_unit_headers(stmt.query(params![worktree, area])?)?
            }
            None => {
                let mut stmt = self.db.conn.prepare_cached(
                    "SELECT area, stem, class_name FROM cache.units
                     WHERE worktree = ?1 ORDER BY area ASC, stem ASC",
                )?;
                collect_unit_headers(stmt.query(params![worktree])?)?
            }
        };
        if docs.is_empty() {
            return Ok(docs);
        }
        match area {
            Some(area) => {
                let mut stmt = self.db.conn.prepare_cached(
                    "SELECT area, stem, address, bytes, state, source, symbol, flags, waiver_json, updated_at
                     FROM cache.functions WHERE worktree = ?1 AND area = ?2
                     ORDER BY area ASC, stem ASC, address ASC",
                )?;
                merge_function_rows(&mut docs, stmt.query(params![worktree, area])?)?;
            }
            None => {
                let mut stmt = self.db.conn.prepare_cached(
                    "SELECT area, stem, address, bytes, state, source, symbol, flags, waiver_json, updated_at
                     FROM cache.functions WHERE worktree = ?1
                     ORDER BY area ASC, stem ASC, address ASC",
                )?;
                merge_function_rows(&mut docs, stmt.query(params![worktree])?)?;
            }
        }
        Ok(docs)
    }

    /// Loads only units belonging to `areas` via indexed per-area queries, returning them sorted
    /// by `(area ASC, stem ASC)`.
    pub fn load_docs_for_areas(&self, worktree: &str, areas: &[&str]) -> Result<Vec<UnitDoc>> {
        if areas.is_empty() {
            return Ok(Vec::new());
        }
        let mut unique_areas: Vec<&str> = areas.to_vec();
        unique_areas.sort_unstable();
        unique_areas.dedup();
        let mut out = Vec::new();
        for area in unique_areas {
            out.extend(self.load_all_docs(worktree, Some(area))?);
        }
        Ok(out)
    }

    /// Loads a compact single-pass UI projection of all units and functions for `worktree`,
    /// omitting text columns (`source`, `symbol`, `flags`, `waiver_json`) and JSON parsing.
    pub fn load_ui_index_rows(&self, worktree: &str) -> Result<UiUnitIndex> {
        let units = {
            let mut stmt = self.db.conn.prepare_cached(
                "SELECT area, stem, class_name FROM cache.units
                 WHERE worktree = ?1 ORDER BY area ASC, stem ASC",
            )?;
            let mut rows = stmt.query(params![worktree])?;
            let mut units = Vec::new();
            while let Some(r) = rows.next()? {
                units.push(UiUnitMeta {
                    area: r.get(0)?,
                    stem: r.get(1)?,
                    class_name: r.get(2)?,
                });
            }
            units
        };
        if units.is_empty() {
            return Ok(UiUnitIndex::default());
        }
        let mut fn_stmt = self.db.conn.prepare_cached(
            "SELECT f.area, f.stem, f.address, f.bytes, f.state, (s.address IS NOT NULL)
             FROM cache.functions f LEFT JOIN cache.skipped_addrs s ON s.address = f.address
             WHERE f.worktree = ?1 ORDER BY f.area ASC, f.stem ASC, f.address ASC",
        )?;
        let out_rows = merge_ui_rows(&units, fn_stmt.query(params![worktree])?)?;
        Ok(UiUnitIndex {
            units,
            rows: out_rows,
        })
    }

    /// Finds units matching `query`: exact area match first, else matching `class_name` or `stem`.
    pub fn find(&self, worktree: &str, query: &str) -> Result<Vec<UnitDoc>> {
        let is_area = {
            let mut stmt = self.db.conn.prepare_cached(
                "SELECT EXISTS(SELECT 1 FROM cache.units WHERE worktree = ?1 AND area = ?2)",
            )?;
            stmt.query_row(params![worktree, query], |r| r.get::<_, i64>(0))? != 0
        };
        if is_area {
            return self.load_all_docs(worktree, Some(query));
        }
        let matches: Vec<(String, String, String)> = {
            let mut stmt = self.db.conn.prepare_cached(
                "SELECT area, stem, class_name FROM cache.units WHERE worktree = ?1 AND class_name = ?2
                 UNION
                 SELECT area, stem, class_name FROM cache.units WHERE worktree = ?1 AND stem = ?2
                 ORDER BY area ASC, stem ASC",
            )?;
            let mut rows = stmt.query(params![worktree, query])?;
            let mut acc = Vec::new();
            while let Some(r) = rows.next()? {
                acc.push((r.get(0)?, r.get(1)?, r.get(2)?));
            }
            acc
        };
        let mut out = Vec::with_capacity(matches.len());
        for (area, stem, class_name) in matches {
            let rows = self.load_unit_functions(worktree, &area, &stem)?;
            out.push(UnitDoc {
                area,
                stem,
                class_name,
                rows,
            });
        }
        Ok(out)
    }

    /// Returns `(unit_count, function_count)` for `worktree` in one atomic query.
    pub fn count_units_and_functions(&self, worktree: &str) -> Result<(u64, u64)> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT (SELECT COUNT(*) FROM cache.units WHERE worktree = ?1),
                    (SELECT COUNT(*) FROM cache.functions WHERE worktree = ?1)",
        )?;
        let (u, f): (i64, i64) =
            stmt.query_row(params![worktree], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok((
            from_sql_u64(u, "COUNT(units)")?,
            from_sql_u64(f, "COUNT(functions)")?,
        ))
    }

    /// Returns per-state `(state, functions, bytes)` aggregates for `worktree`.
    pub fn function_state_summary(&self, worktree: &str) -> Result<Vec<StateSummaryRow>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT state, COUNT(*), COALESCE(SUM(bytes), 0)
             FROM cache.functions WHERE worktree = ?1 GROUP BY state ORDER BY state ASC",
        )?;
        let mut rows = stmt.query(params![worktree])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(StateSummaryRow {
                state: r.get(0)?,
                functions: from_sql_u64(r.get(1)?, "COUNT(*)")?,
                bytes: from_sql_u64(r.get(2)?, "SUM(bytes)")?,
            });
        }
        Ok(out)
    }

    fn load_unit_functions(
        &self,
        worktree: &str,
        area: &str,
        stem: &str,
    ) -> Result<Vec<FunctionRow>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, bytes, state, source, symbol, flags, waiver_json, updated_at
             FROM cache.functions WHERE worktree = ?1 AND area = ?2 AND stem = ?3 ORDER BY address ASC",
        )?;
        let mut rows_iter = stmt.query(params![worktree, area, stem])?;
        let mut rows = Vec::new();
        while let Some(r) = rows_iter.next()? {
            let addr = from_sql_u64(r.get(0)?, "functions.address")?;
            rows.push(row_to_function(r, addr, 1)?);
        }
        Ok(rows)
    }
}
