//! Static string-table miner (`strings.tsv` -> `strings` + `string_refs`).

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{Connection, params};

use super::build::{col_index, read_text_unix, split_tsv_cells};
use super::rows::GhidraBuildStats;
use crate::core::hex::parse_hex_u64;
use crate::error::{Result, to_sql_i64};

/// Imports `strings.tsv` (when present in `export_dir`) into `strings` and `string_refs`,
/// returning a `va -> text` lookup table for downstream SQF and field-name miners.
pub(super) fn insert_strings(
    tx: &Connection,
    export_dir: &Path,
    image_base: u64,
    stats: &mut GhidraBuildStats,
) -> Result<HashMap<u64, String>> {
    let mut by_va = HashMap::new();
    let path = export_dir.join("strings.tsv");
    if !path.is_file() {
        return Ok(by_va);
    }
    let text = read_text_unix(&path)?;
    let mut lines = text.lines();
    let header = lines.next().unwrap_or("");
    let cols = [
        col_index(header, "rva"),
        col_index(header, "type"),
        col_index(header, "length"),
        col_index(header, "referencing_functions"),
        col_index(header, "string"),
    ];

    let mut ins_str = tx.prepare(
        "INSERT OR REPLACE INTO strings (rva, va, kind, length, text)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    let mut ins_ref = tx.prepare(
        "INSERT OR IGNORE INTO string_refs (string_rva, ref_kind, ref_va)
         VALUES (?1, ?2, ?3)",
    )?;

    for line in lines {
        if line.is_empty() {
            continue;
        }
        let [raw_rva, raw_kind, raw_len, raw_refs, raw_str] = split_tsv_cells(line, cols);
        let Some(rva) = parse_hex_u64(raw_rva) else {
            continue;
        };
        let va = image_base + rva;
        let len = raw_len
            .trim()
            .parse::<u64>()
            .unwrap_or(raw_str.len() as u64);
        let rva_sql = to_sql_i64(rva, "analysis.strings.rva")?;
        let va_sql = to_sql_i64(va, "analysis.strings.va")?;
        ins_str.execute(params![
            rva_sql,
            va_sql,
            raw_kind.trim(),
            to_sql_i64(len, "analysis.strings.length")?,
            raw_str,
        ])?;
        stats.strings += 1;
        by_va.insert(va, raw_str.to_string());

        for token in raw_refs.split(';') {
            let trimmed = token.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some((lhs, rhs)) = trimmed.rsplit_once('@') else {
                continue;
            };
            let Some(ref_rva) = parse_hex_u64(rhs) else {
                continue;
            };
            let ref_kind = if lhs.trim() == "data" { "data" } else { "fn" };
            let ref_va = image_base + ref_rva;
            let inserted = ins_ref.execute(params![
                rva_sql,
                ref_kind,
                to_sql_i64(ref_va, "analysis.string_refs.ref_va")?,
            ])?;
            if inserted > 0 {
                stats.string_refs += 1;
            }
        }
    }
    Ok(by_va)
}
