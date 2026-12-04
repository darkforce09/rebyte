//! Permanent Ghidra database builder (invoked by `rebyte setup`), keyed by its pin
//! `"export"` SHA-256 and published atomically as a single immutable SQLite file.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use super::classes::{insert_rtti_classes, insert_rtti_tree, insert_vtables};
use super::functions::{
    attach_pseudo_c, insert_callgraph, insert_data_references, insert_functions,
};
use super::mining_pseudoc::mine_pseudoc_tables;
use super::mining_rtti::mine_rtti_tables;
use super::mining_strings::insert_strings;
use super::rows::GhidraBuildStats;
use crate::core::hex::parse_hex_u64;
use crate::core::schema::{
    EXPORT_SCHEMA_VERSION, GHIDRA_DB_DDL, META_KEY_EXPORT_SHA256, META_KEY_EXPORT_VERSION,
};
use crate::error::{Error, Result, io_err};

/// Builds the read-only Ghidra database permanently from the pinned Ghidra export folder
/// (`functions.tsv`, `callgraph-functions.tsv`, `vtables.tsv`, `rtti-classes.tsv`,
/// `rtti-tree.txt`, `data-references.tsv`, `*/*.c`) using `image_base` to rebase RVAs,
/// and publishes it via atomic rename.
pub fn build_ghidra_db(
    export_dir: &Path,
    output_db: &Path,
    export_pin_sha256: &str,
    image_base: u64,
) -> Result<GhidraBuildStats> {
    if let Some(parent) = output_db.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| io_err(parent, e))?;
    }
    let tmp_path = temp_build_path(output_db);
    let _ = std::fs::remove_file(&tmp_path);

    let build_res = build_ghidra_db_into(export_dir, &tmp_path, export_pin_sha256, image_base);
    match build_res {
        Ok(stats) => {
            #[cfg(windows)]
            if output_db.exists() {
                let _ = std::fs::remove_file(output_db);
            }
            std::fs::rename(&tmp_path, output_db).map_err(|e| io_err(output_db, e))?;
            Ok(stats)
        }
        Err(err) => {
            let _ = std::fs::remove_file(&tmp_path);
            Err(err)
        }
    }
}

/// Returns `true` when `db_path` exists and its `meta` matches both `EXPORT_SCHEMA_VERSION`
/// and `expected_export_sha256`.
///
/// Returns `Ok(false)` only when the file is missing/empty or lacks a `meta` table; real I/O,
/// lock, or database corruption errors are surfaced as `Err`.
pub fn ghidra_db_matches_pin(db_path: &Path, expected_export_sha256: &str) -> Result<bool> {
    let meta = match std::fs::metadata(db_path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(io_err(db_path, err)),
    };
    if !meta.is_file() || meta.len() == 0 {
        return Ok(false);
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = match Connection::open_with_flags(db_path, flags) {
        Ok(conn) => conn,
        Err(_) if !db_path.exists() => return Ok(false),
        Err(err) => return Err(Error::from(err)),
    };
    let Some(version) = query_meta_if_table_exists(&conn, META_KEY_EXPORT_VERSION)? else {
        return Ok(false);
    };
    let Some(digest) = query_meta_if_table_exists(&conn, META_KEY_EXPORT_SHA256)? else {
        return Ok(false);
    };
    Ok(version == EXPORT_SCHEMA_VERSION.to_string() && digest == expected_export_sha256)
}

fn query_meta_if_table_exists(conn: &Connection, key: &str) -> Result<Option<String>> {
    match conn
        .query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| {
            r.get::<_, String>(0)
        })
        .optional()
    {
        Ok(val) => Ok(val),
        Err(err) if is_no_such_table_error(&err) => Ok(None),
        Err(err) => Err(Error::from(err)),
    }
}

fn is_no_such_table_error(err: &rusqlite::Error) -> bool {
    matches!(
        err,
        rusqlite::Error::SqliteFailure(code, Some(msg))
            if code.extended_code == 1 && msg.contains("no such table")
    )
}

fn temp_build_path(output_db: &Path) -> PathBuf {
    let mut name = output_db.as_os_str().to_os_string();
    name.push(format!(".tmp.{}", std::process::id()));
    PathBuf::from(name)
}

/// Reads a UTF-8 file and normalizes CRLF/CR line endings to LF.
pub(super) fn read_text_unix(path: &Path) -> Result<String> {
    let raw = std::fs::read_to_string(path).map_err(|e| io_err(path, e))?;
    if raw.contains('\r') {
        Ok(raw.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Ok(raw)
    }
}

/// Parses a decimal or `0x`-prefixed hexadecimal offset into `u64`.
pub(super) fn parse_offset_u64(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.starts_with("0x") || trimmed.starts_with("0X") {
        parse_hex_u64(trimmed)
    } else {
        trimmed.parse::<u64>().ok()
    }
}

/// Returns the 0-based column index of `name` in a tab-separated header line.
pub(super) fn col_index(header: &str, name: &str) -> Option<usize> {
    header.split('\t').position(|col| col.trim() == name)
}

/// Extracts up to `N` tab-separated columns from `line` in one pass without heap allocation.
pub(super) fn split_tsv_cells<const N: usize>(
    line: &str,
    indices: [Option<usize>; N],
) -> [&str; N] {
    let mut out = [""; N];
    let Some(max_idx) = indices.iter().filter_map(|&i| i).max() else {
        return out;
    };
    for (col, cell) in line.split('\t').enumerate() {
        for (slot, &target) in indices.iter().enumerate() {
            if target == Some(col) {
                out[slot] = cell;
            }
        }
        if col >= max_idx {
            break;
        }
    }
    out
}

fn build_ghidra_db_into(
    export_dir: &Path,
    tmp_db: &Path,
    export_pin_sha256: &str,
    image_base: u64,
) -> Result<GhidraBuildStats> {
    let mut conn = Connection::open(tmp_db)?;
    conn.execute_batch(
        "PRAGMA journal_mode = OFF;
         PRAGMA synchronous = OFF;
         PRAGMA temp_store = MEMORY;
         PRAGMA cache_size = -64000;
         PRAGMA locking_mode = EXCLUSIVE;
         PRAGMA foreign_keys = ON;",
    )?;
    conn.execute_batch(GHIDRA_DB_DDL)?;

    let mut stats = GhidraBuildStats::default();
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    {
        let tx = conn.transaction()?;
        for (key, val) in [
            (META_KEY_EXPORT_VERSION, EXPORT_SCHEMA_VERSION.to_string()),
            (META_KEY_EXPORT_SHA256, export_pin_sha256.to_string()),
            ("image_base", format!("{image_base:#x}")),
            ("built_at", now_secs.to_string()),
        ] {
            tx.execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2)",
                params![key, val],
            )?;
        }

        let c_files = insert_functions(&tx, export_dir, image_base, &mut stats)?;
        attach_pseudo_c(&tx, export_dir, &c_files, &mut stats)?;
        insert_callgraph(&tx, export_dir, image_base, &mut stats)?;
        insert_vtables(&tx, export_dir, image_base, &mut stats)?;
        insert_rtti_classes(&tx, export_dir, image_base, &mut stats)?;
        insert_rtti_tree(&tx, export_dir, &mut stats)?;
        insert_data_references(&tx, export_dir, image_base, &mut stats)?;
        let strings_by_va = insert_strings(&tx, export_dir, image_base, &mut stats)?;
        mine_rtti_tables(&tx, &mut stats)?;
        mine_pseudoc_tables(&tx, &strings_by_va, &mut stats)?;
        tx.commit()?;
    }

    // Finalize as a single self-contained immutable file (no `-wal`/`-shm` sidecars) so
    // `ATTACH DATABASE 'file:...?mode=ro'` succeeds cleanly everywhere.
    conn.execute_batch("PRAGMA journal_mode = DELETE; ANALYZE;")?;
    Ok(stats)
}
