//! Single-pass streaming pseudo-C static miners:
//! - Per-function structural complexity metrics (`function_metrics`) and inlined primitive census
//!   (`inlined_runs`)
//! - SQF command registrations (`sqf_commands`) and serialization fields (`extracted_fields`) via
//!   [`super::mining_patterns`].

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};

use super::mining_patterns::{
    RSTRINGB_CTOR, SQF_BINARY_CTOR, SQF_NULAR_CTOR, SQF_UNARY_CTOR, extract_serialization_fields,
    extract_sqf_commands,
};
use super::rows::GhidraBuildStats;
use crate::error::{Result, to_sql_i64};

const RSTRINGB_ERASE: &str = "FUN_140141280";
const AUTOARRAY_REALLOC: &str = "FUN_1401437e0";

/// Runs all pseudo-C static miners in a single streaming read pass over `functions` +
/// `function_pseudoc`, inserting directly into the disjoint mined tables without buffering
/// every function body in memory.
pub(crate) fn mine_pseudoc_tables(
    tx: &Connection,
    strings_by_va: &HashMap<u64, String>,
    stats: &mut GhidraBuildStats,
) -> Result<()> {
    let mut ins_sqf = tx.prepare(
        "INSERT OR IGNORE INTO sqf_commands
         (command_name, arity_kind, handler_va, ret_type_va, left_type_va, right_type_va, docstring, example, category)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;
    let mut ins_field = tx.prepare(
        "INSERT OR IGNORE INTO extracted_fields
         (class_name, offset, field_name, field_type, default_value, origin, source_va)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    let mut ins_metrics = tx.prepare(
        "INSERT OR REPLACE INTO function_metrics
         (address, pseudo_lines, branch_count, loop_count, vcall_count, lock_count,
          field_offsets, has_float_sse, has_rstringb, difficulty)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
    )?;
    let mut ins_inlined = tx.prepare(
        "INSERT OR REPLACE INTO inlined_runs (function_va, pattern_name, occurrences)
         VALUES (?1, ?2, ?3)",
    )?;

    let mut stmt = tx.prepare(
        "SELECT f.address, f.owner, p.pseudo_c
         FROM functions f
         JOIN function_pseudoc p ON p.address = f.address",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let addr_i64: i64 = r.get(0)?;
        if addr_i64 < 0 {
            continue;
        }
        let addr = addr_i64 as u64;
        let owner: String = r.get(1)?;
        let pseudo: String = r.get(2)?;

        let m = compute_metrics(&pseudo);
        ins_metrics.execute(params![
            addr_i64,
            m.pseudo_lines as i64,
            m.branch_count as i64,
            m.loop_count as i64,
            m.vcall_count as i64,
            m.lock_count as i64,
            m.field_offsets as i64,
            i64::from(m.has_float_sse),
            i64::from(m.has_rstringb),
            m.difficulty,
        ])?;
        stats.function_metrics += 1;

        for (pat, count) in m.inlined_counts {
            if count > 0 {
                ins_inlined.execute(params![addr_i64, pat, count as i64])?;
                stats.inlined_runs += 1;
            }
        }

        if pseudo.contains(SQF_NULAR_CTOR)
            || pseudo.contains(SQF_UNARY_CTOR)
            || pseudo.contains(SQF_BINARY_CTOR)
        {
            for cmd in extract_sqf_commands(&pseudo, strings_by_va) {
                let inserted = ins_sqf.execute(params![
                    cmd.command_name,
                    cmd.arity_kind,
                    to_sql_i64(cmd.handler_va, "analysis.sqf.handler_va")?,
                    cmd.ret_type_va.and_then(|v| to_sql_i64(v, "ret").ok()),
                    cmd.left_type_va.and_then(|v| to_sql_i64(v, "left").ok()),
                    cmd.right_type_va.and_then(|v| to_sql_i64(v, "right").ok()),
                    cmd.docstring,
                    cmd.example,
                    cmd.category,
                ])?;
                if inserted > 0 {
                    stats.sqf_commands += 1;
                }
            }
        }

        if !owner.is_empty() && pseudo.contains(RSTRINGB_CTOR) && pseudo.contains("this +") {
            for fld in extract_serialization_fields(&owner, addr, &pseudo, strings_by_va) {
                let inserted = ins_field.execute(params![
                    fld.class_name,
                    to_sql_i64(fld.offset, "analysis.field.offset")?,
                    fld.field_name,
                    fld.field_type,
                    fld.default_value,
                    fld.origin,
                    addr_i64,
                ])?;
                if inserted > 0 {
                    stats.extracted_fields += 1;
                }
            }
        }
    }
    Ok(())
}

struct ComputedMetrics {
    pseudo_lines: usize,
    branch_count: usize,
    loop_count: usize,
    vcall_count: usize,
    lock_count: usize,
    field_offsets: usize,
    has_float_sse: bool,
    has_rstringb: bool,
    difficulty: f64,
    inlined_counts: [(&'static str, usize); 5],
}

fn compute_metrics(pseudo: &str) -> ComputedMetrics {
    let mut pseudo_lines = 0usize;
    let mut branch_count = 0usize;
    let mut loop_count = 0usize;
    let mut vcall_count = 0usize;
    let mut lock_count = 0usize;
    let mut has_float_sse = false;
    let mut rstringb_erase = 0usize;
    let mut rstringb_ctor = 0usize;
    let mut autoarray_realloc = 0usize;
    let mut virtual_dtor = 0usize;
    let mut offsets: HashSet<u64> = HashSet::new();

    for line in pseudo.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with("/*") {
            continue;
        }
        pseudo_lines += 1;
        if trimmed.starts_with("if (")
            || trimmed.starts_with("else if (")
            || trimmed.starts_with("switch (")
            || trimmed.contains("goto ")
        {
            branch_count += 1;
        }
        if trimmed.starts_with("while (")
            || trimmed.starts_with("do {")
            || trimmed.starts_with("for (")
        {
            loop_count += 1;
        }
        if trimmed.contains("(code **)") {
            vcall_count += 1;
            if trimmed.contains(",1)") || trimmed.contains(", 1)") {
                virtual_dtor += 1;
            }
        }
        if trimmed.contains("LOCK()") {
            lock_count += 1;
        }
        if !has_float_sse
            && (trimmed.contains("float")
                || trimmed.contains("double")
                || trimmed.contains("CONCAT44")
                || trimmed.contains("SUB84"))
        {
            has_float_sse = true;
        }
        if trimmed.contains(RSTRINGB_ERASE) {
            rstringb_erase += 1;
        }
        if trimmed.contains(RSTRINGB_CTOR) {
            rstringb_ctor += 1;
        }
        if trimmed.contains(AUTOARRAY_REALLOC) {
            autoarray_realloc += 1;
        }
        collect_this_offsets(trimmed, &mut offsets);
    }

    let has_rstringb = rstringb_erase > 0 || rstringb_ctor > 0 || pseudo.contains("AcquireSRWLock");
    let field_offsets = offsets.len();
    let difficulty = pseudo_lines as f64
        + 1.5 * branch_count as f64
        + 3.0 * loop_count as f64
        + 2.0 * vcall_count as f64
        + 1.5 * lock_count as f64
        + 0.5 * field_offsets as f64
        + if has_float_sse { 6.0 } else { 0.0 };

    ComputedMetrics {
        pseudo_lines,
        branch_count,
        loop_count,
        vcall_count,
        lock_count,
        field_offsets,
        has_float_sse,
        has_rstringb,
        difficulty,
        inlined_counts: [
            ("~RStringB", rstringb_erase),
            ("RStringB_ctor", rstringb_ctor),
            ("LOCK_refcount", lock_count),
            ("virtual_deleting_dtor", virtual_dtor),
            ("AutoArray_realloc", autoarray_realloc),
        ],
    }
}

fn collect_this_offsets(line: &str, out: &mut HashSet<u64>) {
    for needle in ["this + ", "param_1 + "] {
        let mut cursor = line;
        while let Some(pos) = cursor.find(needle) {
            let after = &cursor[pos + needle.len()..];
            if let Some(val) = parse_leading_u64(after)
                && val <= 0x20000
            {
                out.insert(val);
            }
            cursor = after;
        }
    }
}

pub(super) fn parse_leading_u64(s: &str) -> Option<u64> {
    let trimmed = s.trim_start();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        let end = hex.bytes().take_while(|b| b.is_ascii_hexdigit()).count();
        if end == 0 {
            return None;
        }
        u64::from_str_radix(&hex[..end], 16).ok()
    } else {
        let end = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
        if end == 0 {
            return None;
        }
        trimmed[..end].parse::<u64>().ok()
    }
}
