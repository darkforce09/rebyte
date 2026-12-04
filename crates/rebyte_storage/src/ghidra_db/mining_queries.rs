//! Read-only query methods on [`Ghidra`] for Phase 1B statically mined `analysis.db` tables
//! (`strings`/`string_refs`, `rtti_inheritance`, `rtti_lambdas`, `sqf_commands`,
//! `extracted_fields`, `function_metrics`, `inlined_runs`).

use rusqlite::{OptionalExtension, params};

use super::queries::Ghidra;
use super::rows::{
    GhidraExtractedField, GhidraFunctionMetrics, GhidraRttiLambda, GhidraSqfCommand,
    GhidraStringRef,
};
use crate::core::schema::table_exists_in;
use crate::error::{Result, from_sql_u64, to_sql_i64};

impl Ghidra<'_> {
    /// Lists all strings referenced by function `address` along with each string's total
    /// function reference count (so callers can distinguish unique strings).
    pub fn strings_for_function(&self, address: u64) -> Result<Vec<GhidraStringRef>> {
        if !table_exists_in(&self.db.conn, "ghidra", "string_refs")? {
            return Ok(Vec::new());
        }
        let addr_sql = to_sql_i64(address, "ghidra.string_refs.ref_va")?;
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT s.va, s.kind, s.text,
                    (SELECT COUNT(*) FROM ghidra.string_refs r2
                     WHERE r2.string_rva = s.rva AND r2.ref_kind = 'fn') AS fn_refs
             FROM ghidra.string_refs r
             JOIN ghidra.strings s ON s.rva = r.string_rva
             WHERE r.ref_kind = 'fn' AND r.ref_va = ?1
             ORDER BY fn_refs ASC, s.va ASC",
        )?;
        let mut rows = stmt.query(params![addr_sql])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(GhidraStringRef {
                va: from_sql_u64(r.get(0)?, "ghidra.strings.va")?,
                kind: r.get(1)?,
                text: r.get(2)?,
                fn_ref_count: from_sql_u64(r.get(3)?, "ghidra.string_refs.count")?,
            });
        }
        Ok(out)
    }

    /// Loads every `(function_va, string_text)` pair where the string is referenced by exactly
    /// one function in the binary (`ref_kind = 'fn'`).
    pub fn all_unique_function_strings(&self) -> Result<Vec<(u64, String)>> {
        if !table_exists_in(&self.db.conn, "ghidra", "string_refs")? {
            return Ok(Vec::new());
        }
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT r.ref_va, s.text
             FROM ghidra.string_refs r
             JOIN ghidra.strings s ON s.rva = r.string_rva
             WHERE r.ref_kind = 'fn'
               AND r.string_rva IN (
                   SELECT string_rva FROM ghidra.string_refs
                   WHERE ref_kind = 'fn'
                   GROUP BY string_rva HAVING COUNT(*) = 1
               )
             ORDER BY r.ref_va ASC, s.va ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push((from_sql_u64(r.get(0)?, "string_refs.ref_va")?, r.get(1)?));
        }
        Ok(out)
    }

    /// Lists all SQF command registrations handled by `handler_va`.
    pub fn sqf_commands_for_handler(&self, handler_va: u64) -> Result<Vec<GhidraSqfCommand>> {
        if !table_exists_in(&self.db.conn, "ghidra", "sqf_commands")? {
            return Ok(Vec::new());
        }
        let va_sql = to_sql_i64(handler_va, "ghidra.sqf_commands.handler_va")?;
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT command_name, arity_kind, handler_va, ret_type_va, left_type_va,
                    right_type_va, docstring, example, category
             FROM ghidra.sqf_commands
             WHERE handler_va = ?1
             ORDER BY arity_kind ASC, command_name ASC",
        )?;
        collect_sqf_rows(stmt.query(params![va_sql])?)
    }

    /// Loads every SQF command registration in `ghidra.sqf_commands`.
    pub fn all_sqf_commands(&self) -> Result<Vec<GhidraSqfCommand>> {
        if !table_exists_in(&self.db.conn, "ghidra", "sqf_commands")? {
            return Ok(Vec::new());
        }
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT command_name, arity_kind, handler_va, ret_type_va, left_type_va,
                    right_type_va, docstring, example, category
             FROM ghidra.sqf_commands
             ORDER BY handler_va ASC, arity_kind ASC, command_name ASC",
        )?;
        collect_sqf_rows(stmt.query([])?)
    }

    /// Loads every parsed RTTI lambda/local-class enclosing C++ signature.
    pub fn all_rtti_lambdas(&self) -> Result<Vec<GhidraRttiLambda>> {
        if !table_exists_in(&self.db.conn, "ghidra", "rtti_lambdas")? {
            return Ok(Vec::new());
        }
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT lambda_class, enclosing_sig, enclosing_class, is_const, is_template
             FROM ghidra.rtti_lambdas
             ORDER BY lambda_class ASC",
        )?;
        collect_lambda_rows(stmt.query([])?)
    }

    /// Lists parsed RTTI lambda enclosing C++ signatures belonging to `enclosing_class`.
    pub fn rtti_lambdas_for_class(&self, enclosing_class: &str) -> Result<Vec<GhidraRttiLambda>> {
        if !table_exists_in(&self.db.conn, "ghidra", "rtti_lambdas")? {
            return Ok(Vec::new());
        }
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT lambda_class, enclosing_sig, enclosing_class, is_const, is_template
             FROM ghidra.rtti_lambdas
             WHERE enclosing_class = ?1
             ORDER BY enclosing_sig ASC",
        )?;
        collect_lambda_rows(stmt.query(params![enclosing_class])?)
    }

    /// Lists deterministically extracted serialization/config fields for `class_name`.
    pub fn extracted_fields_for_class(
        &self,
        class_name: &str,
    ) -> Result<Vec<GhidraExtractedField>> {
        if !table_exists_in(&self.db.conn, "ghidra", "extracted_fields")? {
            return Ok(Vec::new());
        }
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT class_name, offset, field_name, field_type, default_value, origin, source_va
             FROM ghidra.extracted_fields
             WHERE class_name = ?1
             ORDER BY offset ASC, field_name ASC",
        )?;
        let mut rows = stmt.query(params![class_name])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(GhidraExtractedField {
                class_name: r.get(0)?,
                offset: from_sql_u64(r.get(1)?, "extracted_fields.offset")?,
                field_name: r.get(2)?,
                field_type: r.get(3)?,
                default_value: r.get(4)?,
                origin: r.get(5)?,
                source_va: from_sql_u64(r.get(6)?, "extracted_fields.source_va")?,
            });
        }
        Ok(out)
    }

    /// Looks up precomputed structural complexity metrics for `address`.
    pub fn function_metrics(&self, address: u64) -> Result<Option<GhidraFunctionMetrics>> {
        if !table_exists_in(&self.db.conn, "ghidra", "function_metrics")? {
            return Ok(None);
        }
        let addr_sql = to_sql_i64(address, "function_metrics.address")?;
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, pseudo_lines, branch_count, loop_count, vcall_count, lock_count,
                    field_offsets, has_float_sse, has_rstringb, difficulty
             FROM ghidra.function_metrics
             WHERE address = ?1",
        )?;
        let Some(row) = stmt
            .query_row(params![addr_sql], row_to_metrics)
            .optional()?
        else {
            return Ok(None);
        };
        Ok(Some(row?))
    }

    /// Loads precomputed complexity metrics for all functions in `analysis.db`.
    pub fn all_function_metrics(&self) -> Result<Vec<GhidraFunctionMetrics>> {
        if !table_exists_in(&self.db.conn, "ghidra", "function_metrics")? {
            return Ok(Vec::new());
        }
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, pseudo_lines, branch_count, loop_count, vcall_count, lock_count,
                    field_offsets, has_float_sse, has_rstringb, difficulty
             FROM ghidra.function_metrics
             ORDER BY address ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(row_to_metrics(r)??);
        }
        Ok(out)
    }

    /// Lists inlined primitive pattern counts for `function_va`.
    pub fn inlined_runs_for_function(&self, function_va: u64) -> Result<Vec<(String, u64)>> {
        if !table_exists_in(&self.db.conn, "ghidra", "inlined_runs")? {
            return Ok(Vec::new());
        }
        let va_sql = to_sql_i64(function_va, "inlined_runs.function_va")?;
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT pattern_name, occurrences FROM ghidra.inlined_runs
             WHERE function_va = ?1 ORDER BY occurrences DESC, pattern_name ASC",
        )?;
        let mut rows = stmt.query(params![va_sql])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push((
                r.get(0)?,
                from_sql_u64(r.get(1)?, "inlined_runs.occurrences")?,
            ));
        }
        Ok(out)
    }
}

fn collect_sqf_rows(mut rows: rusqlite::Rows<'_>) -> Result<Vec<GhidraSqfCommand>> {
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let opt_u64 = |idx: usize| -> Result<Option<u64>> {
            match r.get::<_, Option<i64>>(idx)? {
                Some(v) => Ok(Some(from_sql_u64(v, "sqf.type_va")?)),
                None => Ok(None),
            }
        };
        out.push(GhidraSqfCommand {
            command_name: r.get(0)?,
            arity_kind: r.get(1)?,
            handler_va: from_sql_u64(r.get(2)?, "sqf.handler_va")?,
            ret_type_va: opt_u64(3)?,
            left_type_va: opt_u64(4)?,
            right_type_va: opt_u64(5)?,
            docstring: r.get(6)?,
            example: r.get(7)?,
            category: r.get(8)?,
        });
    }
    Ok(out)
}

fn collect_lambda_rows(mut rows: rusqlite::Rows<'_>) -> Result<Vec<GhidraRttiLambda>> {
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        out.push(GhidraRttiLambda {
            lambda_class: r.get(0)?,
            enclosing_sig: r.get(1)?,
            enclosing_class: r.get(2)?,
            is_const: r.get::<_, i64>(3)? != 0,
            is_template: r.get::<_, i64>(4)? != 0,
        });
    }
    Ok(out)
}

fn row_to_metrics(r: &rusqlite::Row<'_>) -> rusqlite::Result<Result<GhidraFunctionMetrics>> {
    let address = r.get::<_, i64>(0)?;
    let pseudo_lines = r.get::<_, i64>(1)?;
    let branch_count = r.get::<_, i64>(2)?;
    let loop_count = r.get::<_, i64>(3)?;
    let vcall_count = r.get::<_, i64>(4)?;
    let lock_count = r.get::<_, i64>(5)?;
    let field_offsets = r.get::<_, i64>(6)?;
    let has_float_sse = r.get::<_, i64>(7)? != 0;
    let has_rstringb = r.get::<_, i64>(8)? != 0;
    let difficulty: f64 = r.get(9)?;
    Ok((|| {
        Ok(GhidraFunctionMetrics {
            address: from_sql_u64(address, "function_metrics.address")?,
            pseudo_lines: from_sql_u64(pseudo_lines, "pseudo_lines")? as u32,
            branch_count: from_sql_u64(branch_count, "branch_count")? as u32,
            loop_count: from_sql_u64(loop_count, "loop_count")? as u32,
            vcall_count: from_sql_u64(vcall_count, "vcall_count")? as u32,
            lock_count: from_sql_u64(lock_count, "lock_count")? as u32,
            field_offsets: from_sql_u64(field_offsets, "field_offsets")? as u32,
            has_float_sse,
            has_rstringb,
            difficulty,
        })
    })())
}
