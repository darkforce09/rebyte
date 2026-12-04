//! Ghidra database builders for `functions`, `pseudo_c`, `callees`, and `data_references`.

use std::collections::BTreeSet;
use std::path::Path;

use rusqlite::{Connection, params};

use super::build::{col_index, read_text_unix, split_tsv_cells};
use super::rows::GhidraBuildStats;
use crate::core::hex::parse_hex_u64;
use crate::error::{Result, to_sql_i64};

/// Inserts function metadata rows from `functions.tsv` and returns referenced `.c` file paths.
pub(super) fn insert_functions(
    tx: &Connection,
    export_dir: &Path,
    image_base: u64,
    stats: &mut GhidraBuildStats,
) -> Result<BTreeSet<String>> {
    let path = export_dir.join("functions.tsv");
    let text = read_text_unix(&path)?;
    let mut lines = text.lines();
    let header = lines.next().unwrap_or("");
    let cols = [
        col_index(header, "rva"),
        col_index(header, "name"),
        col_index(header, "bytes"),
        col_index(header, "owner"),
        col_index(header, "attribution"),
        col_index(header, "file"),
        col_index(header, "status"),
    ];

    let mut stmt = tx.prepare(
        "INSERT OR REPLACE INTO functions
         (address, rva, name, bytes, owner, attribution, file, status, callers_count)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0)",
    )?;
    let mut c_files = BTreeSet::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let [
            raw_rva,
            raw_name,
            raw_bytes,
            raw_owner,
            raw_attr,
            raw_file,
            raw_status,
        ] = split_tsv_cells(line, cols);
        let Some(rva) = parse_hex_u64(raw_rva) else {
            continue;
        };
        let address = image_base + rva;
        let bytes = raw_bytes.trim().parse::<u64>().unwrap_or(0);
        let file = raw_file.trim();
        if !file.is_empty() && !c_files.contains(file) {
            c_files.insert(file.to_string());
        }
        stmt.execute(params![
            to_sql_i64(address, "ghidra.functions.address")?,
            to_sql_i64(rva, "ghidra.functions.rva")?,
            raw_name.trim(),
            to_sql_i64(bytes, "ghidra.functions.bytes")?,
            raw_owner.trim(),
            raw_attr.trim(),
            file,
            raw_status.trim(),
        ])?;
        stats.functions += 1;
    }
    Ok(c_files)
}

/// Extracts `// ---- ... | VA 0x<hex> |` blocks from each `.c` file once and stores them in
/// `function_pseudoc` (only for known function addresses present in `functions`).
pub(super) fn attach_pseudo_c(
    tx: &Connection,
    export_dir: &Path,
    referenced_files: &BTreeSet<String>,
    stats: &mut GhidraBuildStats,
) -> Result<()> {
    let mut stmt = tx.prepare(
        "INSERT OR REPLACE INTO function_pseudoc (address, pseudo_c)
         SELECT address, ?1 FROM functions WHERE address = ?2",
    )?;
    for rel in referenced_files {
        let path = export_dir.join(rel);
        if !path.is_file() {
            continue;
        }
        let text = read_text_unix(&path)?;
        for (va, block) in split_pseudo_c_blocks(&text) {
            let changed = stmt.execute(params![block, to_sql_i64(va, "ghidra.pseudo_c.va")?])?;
            if changed > 0 {
                stats.pseudo_c_attached += 1;
            }
        }
    }
    Ok(())
}

/// Splits one decompiled `.c` file into `(va, trimmed_block)` pairs using `// ---- ` boundaries.
pub(crate) fn split_pseudo_c_blocks(text: &str) -> Vec<(u64, &str)> {
    let mut starts = Vec::new();
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        if line.starts_with("// ---- ") {
            starts.push(offset);
        }
        offset += line.len();
    }
    let mut blocks = Vec::with_capacity(starts.len());
    for (idx, &start) in starts.iter().enumerate() {
        let end = starts.get(idx + 1).copied().unwrap_or(text.len());
        let block = text[start..end].trim();
        let first_line = block.lines().next().unwrap_or("");
        if let Some(after_va) = first_line.split("| VA ").nth(1) {
            let hex_part = after_va.split('|').next().unwrap_or("").trim();
            if let Some(va) = parse_hex_u64(hex_part) {
                blocks.push((va, block));
            }
        }
    }
    blocks
}

/// Populates `callees` edges and `functions.callers_count` from `callgraph-functions.tsv`.
pub(super) fn insert_callgraph(
    tx: &Connection,
    export_dir: &Path,
    image_base: u64,
    stats: &mut GhidraBuildStats,
) -> Result<()> {
    let path = export_dir.join("callgraph-functions.tsv");
    let text = read_text_unix(&path)?;
    let mut lines = text.lines();
    let header = lines.next().unwrap_or("");
    let cols = [
        col_index(header, "rva"),
        col_index(header, "callers"),
        col_index(header, "callee_rvas"),
    ];

    let mut update_callers =
        tx.prepare("UPDATE functions SET callers_count = ?1 WHERE address = ?2")?;
    let mut insert_callee = tx.prepare(
        "INSERT OR IGNORE INTO callees (caller_address, callee_address) VALUES (?1, ?2)",
    )?;

    for line in lines {
        if line.is_empty() {
            continue;
        }
        let [raw_rva, raw_callers, raw_callee_rvas] = split_tsv_cells(line, cols);
        let Some(rva) = parse_hex_u64(raw_rva) else {
            continue;
        };
        let caller_va = image_base + rva;
        let caller_sql = to_sql_i64(caller_va, "ghidra.callees.caller")?;
        if let Ok(callers_count) = raw_callers.trim().parse::<u64>() {
            update_callers.execute(params![
                to_sql_i64(callers_count, "ghidra.functions.callers_count")?,
                caller_sql,
            ])?;
        }
        for token in raw_callee_rvas.split(',') {
            let trimmed = token.trim();
            if (trimmed.starts_with("0x") || trimmed.starts_with("0X"))
                && let Some(target_rva) = parse_hex_u64(trimmed)
            {
                let target_va = image_base + target_rva;
                let inserted = insert_callee.execute(params![
                    caller_sql,
                    to_sql_i64(target_va, "ghidra.callees.callee")?,
                ])?;
                if inserted > 0 {
                    stats.callees += 1;
                }
            }
        }
    }
    Ok(())
}

/// Inserts function-to-referrer edges from `data-references.tsv` into `data_references`.
pub(super) fn insert_data_references(
    tx: &Connection,
    export_dir: &Path,
    image_base: u64,
    stats: &mut GhidraBuildStats,
) -> Result<()> {
    let path = export_dir.join("data-references.tsv");
    let text = read_text_unix(&path)?;
    let mut lines = text.lines();
    let header = lines.next().unwrap_or("");
    let cols = [
        col_index(header, "function_rva"),
        col_index(header, "referrer_rva"),
    ];

    let mut stmt = tx.prepare(
        "INSERT OR IGNORE INTO data_references (function_va, referrer_va) VALUES (?1, ?2)",
    )?;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let [raw_fn_rva, raw_ref_rva] = split_tsv_cells(line, cols);
        let (Some(fn_rva), Some(ref_rva)) = (parse_hex_u64(raw_fn_rva), parse_hex_u64(raw_ref_rva))
        else {
            continue;
        };
        let inserted = stmt.execute(params![
            to_sql_i64(image_base + fn_rva, "ghidra.data_references.function_va")?,
            to_sql_i64(image_base + ref_rva, "ghidra.data_references.referrer_va")?,
        ])?;
        if inserted > 0 {
            stats.data_references += 1;
        }
    }
    Ok(())
}
