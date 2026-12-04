//! Lossless migration from legacy v1 `ghidra.db` to v2 read-only `analysis.db`
//! (`function_pseudoc` split + `idx_export_vtable_slots_fn`).

use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};

use super::migration::{copy_common_columns, table_columns, verify_row_count};
use super::paths::{
    build_readonly_sqlite_uri, migrating_temp_path, publish_file, remove_sqlite_and_sidecars,
};
use crate::core::schema::{
    EXPORT_SCHEMA_VERSION, GHIDRA_DB_DDL, META_KEY_EXPORT_VERSION, table_exists_in,
};
use crate::error::{Result, io_err};
use crate::ghidra_db::{GhidraBuildStats, mine_pseudoc_tables, mine_rtti_tables};

/// Losslessly migrates a legacy `ghidra.db` (v1 inline `pseudo_c` or already v2) into the
/// read-only v2 `analysis.db` schema (`function_pseudoc` split + `idx_export_vtable_slots_fn`).
///
/// Original `legacy_ghidra_db` is never modified or deleted. No-ops if `target_analysis_db` exists.
pub fn migrate_ghidra_to_analysis(
    legacy_ghidra_db: &Path,
    target_analysis_db: &Path,
) -> Result<()> {
    if target_analysis_db.exists() {
        return Ok(());
    }
    if let Some(parent) = target_analysis_db.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| io_err(parent, e))?;
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = migrating_temp_path(target_analysis_db, stamp);
    remove_sqlite_and_sidecars(&tmp);

    let stage_res = (|| -> Result<()> {
        let mut conn = Connection::open(&tmp)?;
        conn.execute_batch(
            "PRAGMA journal_mode = OFF;
             PRAGMA synchronous = OFF;
             PRAGMA temp_store = MEMORY;
             PRAGMA cache_size = -64000;
             PRAGMA locking_mode = EXCLUSIVE;
             PRAGMA foreign_keys = OFF;",
        )?;
        conn.execute_batch(GHIDRA_DB_DDL)?;

        let legacy_uri = build_readonly_sqlite_uri(legacy_ghidra_db)?;
        conn.execute("ATTACH DATABASE ?1 AS legacy", params![legacy_uri])?;

        {
            let tx = conn.transaction()?;
            let has_strings = table_exists_in(&tx, "legacy", "strings")?;
            let target_version = if has_strings {
                EXPORT_SCHEMA_VERSION
            } else {
                2
            };
            copy_common_columns(&tx, "legacy", "main", "meta", None)?;
            tx.execute(
                "INSERT INTO main.meta (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![META_KEY_EXPORT_VERSION, target_version.to_string()],
            )?;
            copy_common_columns(&tx, "legacy", "main", "functions", None)?;

            if table_exists_in(&tx, "legacy", "function_pseudoc")? {
                copy_common_columns(&tx, "legacy", "main", "function_pseudoc", None)?;
            } else {
                let fn_cols = table_columns(&tx, "legacy", "functions")?;
                if fn_cols.iter().any(|c| c == "pseudo_c") {
                    tx.execute(
                        "INSERT INTO main.function_pseudoc (address, pseudo_c)
                         SELECT address, pseudo_c FROM legacy.functions
                         WHERE pseudo_c IS NOT NULL AND pseudo_c != ''",
                        [],
                    )?;
                }
            }

            for tbl in [
                "callees",
                "vtables",
                "vtable_slots",
                "rtti_classes",
                "rtti_tree",
                "data_references",
            ] {
                copy_common_columns(&tx, "legacy", "main", tbl, None)?;
            }

            if has_strings {
                for tbl in [
                    "strings",
                    "string_refs",
                    "rtti_inheritance",
                    "rtti_lambdas",
                    "sqf_commands",
                    "extracted_fields",
                    "function_metrics",
                    "inlined_runs",
                ] {
                    if table_exists_in(&tx, "legacy", tbl)? {
                        copy_common_columns(&tx, "legacy", "main", tbl, None)?;
                    }
                }
            } else {
                let mut stats = GhidraBuildStats::default();
                mine_rtti_tables(&tx, &mut stats)?;
                mine_pseudoc_tables(&tx, &HashMap::new(), &mut stats)?;
            }

            verify_row_count(&tx, "legacy", "main", "functions")?;
            verify_row_count(&tx, "legacy", "main", "callees")?;
            verify_row_count(&tx, "legacy", "main", "vtables")?;
            verify_row_count(&tx, "legacy", "main", "vtable_slots")?;
            verify_row_count(&tx, "legacy", "main", "rtti_classes")?;
            tx.commit()?;
        }

        conn.execute("DETACH DATABASE legacy", [])?;
        conn.execute_batch("PRAGMA journal_mode = DELETE; ANALYZE;")?;
        drop(conn);
        Ok(())
    })();

    if let Err(err) = stage_res {
        remove_sqlite_and_sidecars(&tmp);
        return Err(err);
    }
    if target_analysis_db.exists() {
        remove_sqlite_and_sidecars(&tmp);
        return Ok(());
    }
    if let Err(err) = publish_file(&tmp, target_analysis_db) {
        remove_sqlite_and_sidecars(&tmp);
        return Err(err);
    }
    Ok(())
}
