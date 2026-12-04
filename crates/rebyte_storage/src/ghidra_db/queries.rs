//! Scoped read-only handle (`Ghidra`) for attached `ghidra.*` tables on [`Database`].

use std::collections::HashMap;

use rusqlite::{OptionalExtension, params};

use super::rows::{
    GhidraFunctionMeta, GhidraFunctionRow, GhidraRttiClass, GhidraRttiTreeLine, GhidraVtable,
    GhidraVtableSlot,
};
use crate::core::database::Database;
use crate::error::{Error, Result, from_sql_u64, to_sql_i64};

/// Scoped read-only query handle against attached `ghidra.*` tables.
#[derive(Clone, Copy)]
pub struct Ghidra<'a> {
    pub(super) db: &'a Database,
}

impl<'a> Ghidra<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    fn has_split_pseudoc(&self) -> Result<bool> {
        crate::core::schema::table_exists_in(&self.db.conn, "ghidra", "function_pseudoc")
    }

    /// Looks up one function row from the attached read-only `ghidra.functions` table
    /// (joining `ghidra.function_pseudoc` on v2 `analysis.db`, with automatic fallback to
    /// inline `pseudo_c` on legacy v1 `ghidra.db`).
    pub fn function(&self, address: u64) -> Result<Option<GhidraFunctionRow>> {
        let addr_i64 = to_sql_i64(address, "ghidra.functions.address")?;
        let sql = if self.has_split_pseudoc()? {
            "SELECT f.address, f.rva, f.name, f.bytes, f.owner, f.attribution, f.file, f.status,
                    f.callers_count, COALESCE(p.pseudo_c, '')
             FROM ghidra.functions f
             LEFT JOIN ghidra.function_pseudoc p ON p.address = f.address
             WHERE f.address = ?1"
        } else {
            "SELECT address, rva, name, bytes, owner, attribution, file, status,
                    callers_count, pseudo_c
             FROM ghidra.functions WHERE address = ?1"
        };
        let mut stmt = self.db.conn.prepare_cached(sql)?;
        let mut rows = stmt.query(params![addr_i64])?;
        let Some(r) = rows.next()? else {
            return Ok(None);
        };
        Ok(Some(GhidraFunctionRow {
            address: from_sql_u64(r.get(0)?, "ghidra.functions.address")?,
            rva: from_sql_u64(r.get(1)?, "ghidra.functions.rva")?,
            name: r.get(2)?,
            bytes: from_sql_u64(r.get(3)?, "ghidra.functions.bytes")?,
            owner: r.get(4)?,
            attribution: r.get(5)?,
            file: r.get(6)?,
            status: r.get(7)?,
            callers_count: from_sql_u64(r.get(8)?, "ghidra.functions.callers_count")?,
            pseudo_c: r.get(9)?,
        }))
    }

    /// Looks up only `pseudo_c` for one address from attached `ghidra.function_pseudoc`
    /// (or legacy inline `ghidra.functions.pseudo_c`).
    pub fn pseudo_c(&self, address: u64) -> Result<Option<String>> {
        let addr_i64 = to_sql_i64(address, "ghidra.functions.address")?;
        let sql = if self.has_split_pseudoc()? {
            "SELECT pseudo_c FROM ghidra.function_pseudoc WHERE address = ?1"
        } else {
            "SELECT pseudo_c FROM ghidra.functions WHERE address = ?1"
        };
        let mut stmt = self.db.conn.prepare_cached(sql)?;
        stmt.query_row(params![addr_i64], |r| r.get(0))
            .optional()
            .map_err(Error::from)
    }

    /// Batch-fetches `address -> pseudo_c` for `addresses` from attached `ghidra.function_pseudoc`
    /// (or legacy inline `ghidra.functions.pseudo_c`) using one cached primary-key point-lookup.
    pub fn pseudo_c_batch(&self, addresses: &[u64]) -> Result<HashMap<u64, String>> {
        let mut out = HashMap::with_capacity(addresses.len());
        if addresses.is_empty() {
            return Ok(out);
        }
        let sql = if self.has_split_pseudoc()? {
            "SELECT pseudo_c FROM ghidra.function_pseudoc WHERE address = ?1"
        } else {
            "SELECT pseudo_c FROM ghidra.functions WHERE address = ?1"
        };
        let mut stmt = self.db.conn.prepare_cached(sql)?;
        for &address in addresses {
            if out.contains_key(&address) {
                continue;
            }
            let addr_i64 = to_sql_i64(address, "ghidra.functions.address")?;
            if let Some(code) = stmt
                .query_row(params![addr_i64], |r| r.get::<_, String>(0))
                .optional()?
            {
                out.insert(address, code);
            }
        }
        Ok(out)
    }

    /// Returns sorted callee addresses for `caller_address` from attached `ghidra.callees`.
    pub fn callees(&self, caller_address: u64) -> Result<Vec<u64>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT callee_address FROM ghidra.callees
             WHERE caller_address = ?1 ORDER BY callee_address ASC",
        )?;
        let mut rows = stmt.query(params![to_sql_i64(
            caller_address,
            "ghidra.callees.caller"
        )?])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(from_sql_u64(r.get(0)?, "ghidra.callees.callee")?);
        }
        Ok(out)
    }

    /// Returns all vtables (with slots sorted by `slot`) for `class_name` from `ghidra.vtables`,
    /// preserving SQL `(this_offset ASC, vftable_va ASC)` ordering.
    pub fn vtables_for_class(&self, class_name: &str) -> Result<Vec<GhidraVtable>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT v.id, v.class_name, v.vftable_va, v.vftable_rva, v.this_offset,
                    s.slot, s.function_va, s.function_rva, s.function
             FROM ghidra.vtables v
             LEFT JOIN ghidra.vtable_slots s ON s.vtable_id = v.id
             WHERE v.class_name = ?1
             ORDER BY v.this_offset ASC, v.vftable_va ASC, v.id ASC, s.slot ASC",
        )?;
        collect_vtables_linear(stmt.query(params![class_name])?)
    }

    /// Resolves `class_name` by `vftable_va` from attached `ghidra.vtables`.
    pub fn vtable_class_by_va(&self, vftable_va: u64) -> Result<Option<String>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT class_name FROM ghidra.vtables WHERE vftable_va = ?1 LIMIT 1",
        )?;
        stmt.query_row(
            params![to_sql_i64(vftable_va, "ghidra.vtables.vftable_va")?],
            |r| r.get(0),
        )
        .optional()
        .map_err(Error::from)
    }

    /// Looks up one RTTI class row from attached `ghidra.rtti_classes`.
    pub fn rtti_class(&self, class_name: &str) -> Result<Option<GhidraRttiClass>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT class_name, type_descriptor_va, num_bases, direct_bases, ancestors,
                    vftables_summary, attributed_functions, file
             FROM ghidra.rtti_classes WHERE class_name = ?1",
        )?;
        let mut rows = stmt.query(params![class_name])?;
        let Some(r) = rows.next()? else {
            return Ok(None);
        };
        Ok(Some(GhidraRttiClass {
            class_name: r.get(0)?,
            type_descriptor_va: from_sql_u64(r.get(1)?, "ghidra.rtti_classes.type_descriptor_va")?,
            num_bases: from_sql_u64(r.get(2)?, "ghidra.rtti_classes.num_bases")?,
            direct_bases: r.get(3)?,
            ancestors: from_sql_u64(r.get(4)?, "ghidra.rtti_classes.ancestors")?,
            vftables_summary: r.get(5)?,
            attributed_functions: from_sql_u64(
                r.get(6)?,
                "ghidra.rtti_classes.attributed_functions",
            )?,
            file: r.get(7)?,
        }))
    }

    /// Loads all `(class_name, direct_bases)` rows from attached `ghidra.rtti_classes`.
    pub fn all_rtti_direct_bases(&self) -> Result<Vec<(String, String)>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT class_name, direct_bases FROM ghidra.rtti_classes ORDER BY class_name ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push((r.get(0)?, r.get(1)?));
        }
        Ok(out)
    }

    /// Loads all lines from attached `ghidra.rtti_tree` in line order.
    pub fn rtti_tree(&self) -> Result<Vec<GhidraRttiTreeLine>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT line_no, indent, text FROM ghidra.rtti_tree ORDER BY line_no ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(GhidraRttiTreeLine {
                line_no: from_sql_u64(r.get(0)?, "ghidra.rtti_tree.line_no")?,
                indent: from_sql_u64(r.get(1)?, "ghidra.rtti_tree.indent")?,
                text: r.get(2)?,
            });
        }
        Ok(out)
    }

    /// Lists sorted referrer VAs for `function_va` from attached `ghidra.data_references`.
    pub fn data_references(&self, function_va: u64) -> Result<Vec<u64>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT referrer_va FROM ghidra.data_references
             WHERE function_va = ?1 ORDER BY referrer_va ASC",
        )?;
        let mut rows = stmt.query(params![to_sql_i64(
            function_va,
            "ghidra.data_references.function_va"
        )?])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(from_sql_u64(
                r.get(0)?,
                "ghidra.data_references.referrer_va",
            )?);
        }
        Ok(out)
    }

    /// Loads lightweight metadata (without `pseudo_c`) for all functions in `ghidra.functions`.
    pub fn all_function_meta(&self) -> Result<Vec<GhidraFunctionMeta>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, rva, name, bytes, owner, attribution, file, status, callers_count
             FROM ghidra.functions ORDER BY address ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(GhidraFunctionMeta {
                address: from_sql_u64(r.get(0)?, "ghidra.functions.address")?,
                rva: from_sql_u64(r.get(1)?, "ghidra.functions.rva")?,
                name: r.get(2)?,
                bytes: from_sql_u64(r.get(3)?, "ghidra.functions.bytes")?,
                owner: r.get(4)?,
                attribution: r.get(5)?,
                file: r.get(6)?,
                status: r.get(7)?,
                callers_count: from_sql_u64(r.get(8)?, "ghidra.functions.callers_count")?,
            });
        }
        Ok(out)
    }

    /// Loads all `(caller_address, callee_address)` edges from attached `ghidra.callees`.
    pub fn all_callees(&self) -> Result<Vec<(u64, u64)>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT caller_address, callee_address FROM ghidra.callees
             ORDER BY caller_address ASC, callee_address ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push((
                from_sql_u64(r.get(0)?, "ghidra.callees.caller")?,
                from_sql_u64(r.get(1)?, "ghidra.callees.callee")?,
            ));
        }
        Ok(out)
    }

    /// Loads all vtables (with slots ordered by `slot`) from attached `ghidra.vtables`,
    /// grouping linearly in SQL `v.id` order without redundant `class_name` allocations.
    pub fn all_vtables(&self) -> Result<Vec<GhidraVtable>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT v.id, v.class_name, v.vftable_va, v.vftable_rva, v.this_offset,
                    s.slot, s.function_va, s.function_rva, s.function
             FROM ghidra.vtables v
             LEFT JOIN ghidra.vtable_slots s ON s.vtable_id = v.id
             ORDER BY v.id ASC, s.slot ASC",
        )?;
        collect_vtables_linear(stmt.query([])?)
    }

    /// Builds `vftable_va -> class_name` from attached `ghidra.vtables` (ordered by `id ASC`
    /// so the first entry for a given vftable wins).
    pub fn vtable_map_by_va(&self) -> Result<HashMap<u64, String>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT vftable_va, class_name FROM ghidra.vtables ORDER BY id ASC")?;
        let mut rows = stmt.query([])?;
        let mut out = HashMap::new();
        while let Some(r) = rows.next()? {
            let va = from_sql_u64(r.get(0)?, "ghidra.vtables.vftable_va")?;
            if let std::collections::hash_map::Entry::Vacant(entry) = out.entry(va) {
                entry.insert(r.get(1)?);
            }
        }
        Ok(out)
    }
}

fn collect_vtables_linear(mut rows: rusqlite::Rows<'_>) -> Result<Vec<GhidraVtable>> {
    let mut out: Vec<GhidraVtable> = Vec::new();
    let mut current_id: Option<i64> = None;
    while let Some(r) = rows.next()? {
        let id: i64 = r.get(0)?;
        if current_id != Some(id) {
            current_id = Some(id);
            out.push(GhidraVtable {
                id,
                class_name: r.get(1)?,
                vftable_va: from_sql_u64(r.get(2)?, "ghidra.vtables.vftable_va")?,
                vftable_rva: from_sql_u64(r.get(3)?, "ghidra.vtables.vftable_rva")?,
                this_offset: from_sql_u64(r.get(4)?, "ghidra.vtables.this_offset")?,
                slots: Vec::new(),
            });
        }
        if let (Some(slot), Some(fn_va), Some(fn_rva), Some(function)) = (
            r.get::<_, Option<i64>>(5)?,
            r.get::<_, Option<i64>>(6)?,
            r.get::<_, Option<i64>>(7)?,
            r.get::<_, Option<String>>(8)?,
        ) && let Some(current) = out.last_mut()
        {
            current.slots.push(GhidraVtableSlot {
                slot: from_sql_u64(slot, "ghidra.vtable_slots.slot")?,
                function_va: from_sql_u64(fn_va, "ghidra.vtable_slots.function_va")?,
                function_rva: from_sql_u64(fn_rva, "ghidra.vtable_slots.function_rva")?,
                function,
            });
        }
    }
    Ok(out)
}
