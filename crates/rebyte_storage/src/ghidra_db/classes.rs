//! Ghidra database builders for `vtables`, `vtable_slots`, `rtti_classes`, and `rtti_tree`.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{Connection, params};

use super::build::{col_index, parse_offset_u64, read_text_unix, split_tsv_cells};
use super::rows::GhidraBuildStats;
use crate::core::hex::parse_hex_u64;
use crate::error::{Result, to_sql_i64};

/// Inserts class vtables and their slot rows from `vtables.tsv`.
pub(super) fn insert_vtables(
    tx: &Connection,
    export_dir: &Path,
    image_base: u64,
    stats: &mut GhidraBuildStats,
) -> Result<()> {
    let path = export_dir.join("vtables.tsv");
    let text = read_text_unix(&path)?;
    let mut lines = text.lines();
    let header = lines.next().unwrap_or("");
    let cols = [
        col_index(header, "class"),
        col_index(header, "vftable_rva"),
        col_index(header, "this_offset"),
        col_index(header, "slot"),
        col_index(header, "function_rva"),
        col_index(header, "function"),
    ];

    let mut ins_vtable = tx.prepare(
        "INSERT INTO vtables (class_name, vftable_va, vftable_rva, this_offset)
         VALUES (?1, ?2, ?3, ?4)",
    )?;
    let mut ins_slot = tx.prepare(
        "INSERT OR REPLACE INTO vtable_slots
         (vtable_id, slot, function_va, function_rva, function)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    let mut vtable_ids: HashMap<(&str, u64, u64), i64> = HashMap::new();

    for line in lines {
        if line.is_empty() {
            continue;
        }
        let [
            raw_class,
            raw_vf_rva,
            raw_offset,
            raw_slot,
            raw_fn_rva,
            raw_fn_name,
        ] = split_tsv_cells(line, cols);
        let class_name = raw_class.trim();
        if class_name.is_empty() {
            continue;
        }
        let Some(vf_rva) = parse_hex_u64(raw_vf_rva) else {
            continue;
        };
        let vf_va = image_base + vf_rva;
        let this_offset = parse_offset_u64(raw_offset).unwrap_or(0);
        let slot = raw_slot.trim().parse::<u64>().unwrap_or(0);
        let fn_rva = parse_hex_u64(raw_fn_rva).unwrap_or(0);
        let fn_va = image_base + fn_rva;
        let fn_name = raw_fn_name.trim();

        let key = (class_name, vf_va, this_offset);
        let vtable_id = match vtable_ids.get(&key) {
            Some(&id) => id,
            None => {
                ins_vtable.execute(params![
                    class_name,
                    to_sql_i64(vf_va, "ghidra.vtables.vftable_va")?,
                    to_sql_i64(vf_rva, "ghidra.vtables.vftable_rva")?,
                    to_sql_i64(this_offset, "ghidra.vtables.this_offset")?,
                ])?;
                let id = tx.last_insert_rowid();
                vtable_ids.insert(key, id);
                stats.vtables += 1;
                id
            }
        };
        ins_slot.execute(params![
            vtable_id,
            to_sql_i64(slot, "ghidra.vtable_slots.slot")?,
            to_sql_i64(fn_va, "ghidra.vtable_slots.function_va")?,
            to_sql_i64(fn_rva, "ghidra.vtable_slots.function_rva")?,
            fn_name,
        ])?;
        stats.vtable_slots += 1;
    }
    Ok(())
}

/// Inserts RTTI class metadata rows from `rtti-classes.tsv`.
pub(super) fn insert_rtti_classes(
    tx: &Connection,
    export_dir: &Path,
    image_base: u64,
    stats: &mut GhidraBuildStats,
) -> Result<()> {
    let path = export_dir.join("rtti-classes.tsv");
    let text = read_text_unix(&path)?;
    let mut lines = text.lines();
    let header = lines.next().unwrap_or("");
    let cols = [
        col_index(header, "class"),
        col_index(header, "type_descriptor_rva"),
        col_index(header, "num_bases"),
        col_index(header, "direct_bases"),
        col_index(header, "ancestors"),
        col_index(header, "vftables(rva:offset:slots)"),
        col_index(header, "attributed_functions"),
        col_index(header, "file"),
    ];

    let mut stmt = tx.prepare(
        "INSERT OR REPLACE INTO rtti_classes
         (class_name, type_descriptor_va, num_bases, direct_bases, ancestors,
          vftables_summary, attributed_functions, file)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let [
            raw_class,
            raw_td_rva,
            raw_num_bases,
            raw_direct_bases,
            raw_ancestors,
            raw_vftables,
            raw_attr_fns,
            raw_file,
        ] = split_tsv_cells(line, cols);
        let class_name = raw_class.trim();
        if class_name.is_empty() {
            continue;
        }
        let td_va = image_base + parse_hex_u64(raw_td_rva).unwrap_or(0);
        let num_bases = raw_num_bases.trim().parse::<u64>().unwrap_or(0);
        let ancestors = raw_ancestors.trim().parse::<u64>().unwrap_or(0);
        let attr_fns = raw_attr_fns.trim().parse::<u64>().unwrap_or(0);
        stmt.execute(params![
            class_name,
            to_sql_i64(td_va, "ghidra.rtti_classes.type_descriptor_va")?,
            to_sql_i64(num_bases, "ghidra.rtti_classes.num_bases")?,
            raw_direct_bases.trim(),
            to_sql_i64(ancestors, "ghidra.rtti_classes.ancestors")?,
            raw_vftables.trim(),
            to_sql_i64(attr_fns, "ghidra.rtti_classes.attributed_functions")?,
            raw_file.trim(),
        ])?;
        stats.rtti_classes += 1;
    }
    Ok(())
}

/// Inserts indented class-hierarchy lines from `rtti-tree.txt`.
pub(super) fn insert_rtti_tree(
    tx: &Connection,
    export_dir: &Path,
    stats: &mut GhidraBuildStats,
) -> Result<()> {
    let path = export_dir.join("rtti-tree.txt");
    let text = read_text_unix(&path)?;
    let mut stmt =
        tx.prepare("INSERT INTO rtti_tree (line_no, indent, text) VALUES (?1, ?2, ?3)")?;
    for (idx, line) in text.lines().enumerate() {
        let indent = line.len() - line.trim_start().len();
        stmt.execute(params![
            to_sql_i64((idx + 1) as u64, "ghidra.rtti_tree.line_no")?,
            to_sql_i64(indent as u64, "ghidra.rtti_tree.indent")?,
            line.trim(),
        ])?;
        stats.rtti_tree_lines += 1;
    }
    Ok(())
}
