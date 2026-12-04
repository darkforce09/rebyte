//! Non-destructive lossless migration from legacy single-file `rebyte.db` (+ `trace.db`) and
//! `ghidra.db` into the 4-DB layout (`state.db`, `telemetry.db`, `cache.db`, `analysis.db`).
//!
//! Legacy database files are never modified or deleted. All three target files are staged in
//! `.migrating` temp files, verified for exact row counts, WAL-checkpointed and switched to
//! `DELETE` journal mode before dropping handles, and published atomically (`state.db` last)
//! for Windows and Linux crash-safety.

use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use super::paths::{
    build_readonly_sqlite_uri, cache_db_path_for_state, migrating_temp_path, plain_sqlite_path,
    publish_file, remove_sqlite_and_sidecars, telemetry_db_path_for_state,
};
use crate::core::schema::{
    self, HISTORY_SCHEMA_VERSION, META_KEY_HISTORY_VERSION, META_KEY_REBUILDABLE_VERSION,
    REBUILDABLE_SCHEMA_VERSION, table_exists_in,
};
use crate::error::{Error, Result, from_sql_u64, io_err};

/// Row-count and pruning summary returned by [`migrate_legacy_to_split`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SplitMigrationReport {
    pub ops_copied: u64,
    pub jobs_copied: u64,
    pub calls_copied: u64,
    pub trace_links_copied: u64,
    pub trace_blobs_copied: u64,
    pub verdicts_copied: u64,
    pub worktrees_kept: usize,
    pub worktrees_pruned: usize,
}

fn checkpoint_legacy_if_writable(path: &Path) -> Result<()> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let Ok(conn) = Connection::open_with_flags(path, flags) else {
        return Ok(());
    };
    conn.execute_batch("PRAGMA busy_timeout = 5000;")?;
    let busy: i64 = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))?;
    if busy != 0 {
        return Err(Error::SchemaMismatch {
            message: format!(
                "pre-migration wal_checkpoint(TRUNCATE) for {} reported busy={busy}; stop active rebyte processes before migrating",
                path.display()
            ),
        });
    }
    Ok(())
}

pub(super) fn table_columns(
    conn: &Connection,
    schema_name: &str,
    table: &str,
) -> Result<Vec<String>> {
    let sql = format!("PRAGMA {schema_name}.table_info({table})");
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query([])?;
    let mut cols = Vec::new();
    while let Some(r) = rows.next()? {
        cols.push(r.get::<_, String>(1)?);
    }
    Ok(cols)
}

fn count_rows(conn: &Connection, schema_name: &str, table: &str) -> Result<u64> {
    if !table_exists_in(conn, schema_name, table)? {
        return Ok(0);
    }
    let sql = format!("SELECT COUNT(*) FROM {schema_name}.{table}");
    let count: i64 = conn.query_row(&sql, [], |r| r.get(0))?;
    from_sql_u64(count, &format!("COUNT({schema_name}.{table})"))
}

pub(super) fn copy_common_columns(
    conn: &Connection,
    src_schema: &str,
    dst_schema: &str,
    table: &str,
    where_clause: Option<&str>,
) -> Result<u64> {
    if !table_exists_in(conn, src_schema, table)? {
        return Ok(0);
    }
    let src_cols: HashSet<String> = table_columns(conn, src_schema, table)?
        .into_iter()
        .collect();
    let dst_cols = table_columns(conn, dst_schema, table)?;
    let shared: Vec<String> = dst_cols
        .into_iter()
        .filter(|c| src_cols.contains(c))
        .collect();
    if shared.is_empty() {
        return Ok(0);
    }
    let col_list = shared.join(", ");
    let filter = where_clause
        .map(|w| format!(" WHERE {w}"))
        .unwrap_or_default();
    let sql = format!(
        "INSERT OR REPLACE INTO {dst_schema}.{table} ({col_list})
         SELECT {col_list} FROM {src_schema}.{table}{filter}"
    );
    let copied = conn.execute(&sql, [])?;
    Ok(copied as u64)
}

fn detect_pruned_worktrees(conn: &Connection) -> Result<(HashSet<String>, usize, usize)> {
    if !table_exists_in(conn, "legacy", "worktrees")? {
        return Ok((HashSet::new(), 0, 0));
    }
    let mut stmt = conn.prepare("SELECT worktree, checkout_path FROM legacy.worktrees")?;
    let mut rows = stmt.query([])?;
    let mut entries: Vec<(String, String)> = Vec::new();
    while let Some(r) = rows.next()? {
        entries.push((r.get(0)?, r.get(1)?));
    }
    let main_exists = entries
        .iter()
        .find(|(wt, _)| wt == "main")
        .is_some_and(|(_, cp)| !cp.is_empty() && Path::new(cp).is_dir());
    if !main_exists {
        return Ok((HashSet::new(), entries.len(), 0));
    }
    let mut dirty_worktrees = HashSet::new();
    if table_exists_in(conn, "legacy", "units")? {
        let mut dstmt =
            conn.prepare("SELECT DISTINCT worktree FROM legacy.units WHERE dirty_export != 0")?;
        let mut drows = dstmt.query([])?;
        while let Some(r) = drows.next()? {
            dirty_worktrees.insert(r.get::<_, String>(0)?);
        }
    }
    let mut pruned = HashSet::new();
    let mut kept = 0usize;
    for (wt, cp) in entries {
        let alive = wt == "main"
            || (!cp.is_empty() && Path::new(&cp).is_dir())
            || dirty_worktrees.contains(&wt);
        if alive {
            kept += 1;
        } else {
            pruned.insert(wt);
        }
    }
    let pruned_count = pruned.len();
    Ok((pruned, kept, pruned_count))
}

pub(super) fn verify_row_count(
    conn: &Connection,
    src_schema: &str,
    dst_schema: &str,
    table: &str,
) -> Result<u64> {
    let expected = count_rows(conn, src_schema, table)?;
    let actual = count_rows(conn, dst_schema, table)?;
    if expected != actual {
        return Err(Error::SchemaMismatch {
            message: format!(
                "split migration row count mismatch on {table}: legacy had {expected}, migrated has {actual}"
            ),
        });
    }
    Ok(actual)
}

/// Losslessly migrates a legacy monolithic `rebyte.db` (and optional `trace.db`) into the split
/// `state.db`, `telemetry.db`, and `cache.db` files.
///
/// Original legacy files are never modified or deleted. No-ops when `target_state_db` already exists.
pub fn migrate_legacy_to_split(
    legacy_rebyte_db: &Path,
    legacy_trace_db: Option<&Path>,
    target_state_db: &Path,
) -> Result<SplitMigrationReport> {
    if target_state_db.exists() {
        return Ok(SplitMigrationReport::default());
    }
    if let Some(parent) = target_state_db.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| io_err(parent, e))?;
    }

    checkpoint_legacy_if_writable(legacy_rebyte_db)?;
    let trace_src = legacy_trace_db.filter(|p| p.is_file());
    if let Some(trace_path) = trace_src {
        checkpoint_legacy_if_writable(trace_path)?;
    }

    let target_telemetry = telemetry_db_path_for_state(target_state_db);
    let target_cache = cache_db_path_for_state(target_state_db);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_state = migrating_temp_path(target_state_db, stamp);
    let tmp_telemetry = migrating_temp_path(&target_telemetry, stamp);
    let tmp_cache = migrating_temp_path(&target_cache, stamp);
    for tmp in [&tmp_state, &tmp_telemetry, &tmp_cache] {
        remove_sqlite_and_sidecars(tmp);
    }

    let result = stage_split_migration(
        legacy_rebyte_db,
        trace_src,
        &tmp_state,
        &tmp_telemetry,
        &tmp_cache,
    );
    let report = match result {
        Ok(report) => report,
        Err(err) => {
            for tmp in [&tmp_state, &tmp_telemetry, &tmp_cache] {
                remove_sqlite_and_sidecars(tmp);
            }
            return Err(err);
        }
    };

    if target_state_db.exists() {
        for tmp in [&tmp_state, &tmp_telemetry, &tmp_cache] {
            remove_sqlite_and_sidecars(tmp);
        }
        return Ok(SplitMigrationReport::default());
    }

    if let Err(err) = publish_file(&tmp_telemetry, &target_telemetry)
        .and_then(|()| publish_file(&tmp_cache, &target_cache))
        .and_then(|()| publish_file(&tmp_state, target_state_db))
    {
        for tmp in [&tmp_state, &tmp_telemetry, &tmp_cache] {
            remove_sqlite_and_sidecars(tmp);
        }
        return Err(err);
    }
    Ok(report)
}

fn stage_split_migration(
    legacy_rebyte_db: &Path,
    legacy_trace_db: Option<&Path>,
    tmp_state: &Path,
    tmp_telemetry: &Path,
    tmp_cache: &Path,
) -> Result<SplitMigrationReport> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    let mut conn = Connection::open_with_flags(tmp_state, flags)?;
    conn.execute_batch(
        "PRAGMA busy_timeout = 5000;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = OFF;
         PRAGMA temp_store = MEMORY;
         PRAGMA cache_size = -64000;",
    )?;
    conn.execute(
        "ATTACH DATABASE ?1 AS telemetry",
        params![plain_sqlite_path(tmp_telemetry)],
    )?;
    conn.execute(
        "ATTACH DATABASE ?1 AS cache",
        params![plain_sqlite_path(tmp_cache)],
    )?;
    conn.execute_batch(
        "PRAGMA telemetry.journal_mode = WAL;
         PRAGMA telemetry.synchronous = NORMAL;
         PRAGMA cache.journal_mode = WAL;
         PRAGMA cache.synchronous = NORMAL;",
    )?;
    schema::ensure_schema(&mut conn, None)?;

    let legacy_uri = build_readonly_sqlite_uri(legacy_rebyte_db)?;
    conn.execute("ATTACH DATABASE ?1 AS legacy", params![legacy_uri])?;
    let has_legacy_trace = if let Some(trace_path) = legacy_trace_db {
        let trace_uri = build_readonly_sqlite_uri(trace_path)?;
        conn.execute("ATTACH DATABASE ?1 AS legacy_trace", params![trace_uri])?;
        true
    } else {
        false
    };

    let (pruned_worktrees, worktrees_kept, worktrees_pruned) = detect_pruned_worktrees(&conn)?;

    let report = {
        let tx = conn.transaction()?;

        // 1. `state.db`: meta, oplog (`ops` + `log_*`), and live `worktrees`.
        if table_exists_in(&tx, "legacy", "meta")? {
            tx.execute(
                "INSERT OR REPLACE INTO main.meta (key, value)
                 SELECT key, value FROM legacy.meta
                 WHERE key != 'schema_opt_version'",
                [],
            )?;
        }
        copy_common_columns(&tx, "legacy", "main", "ops", None)?;

        let legacy_oplog_ver: Option<u32> = tx
            .query_row(
                "SELECT value FROM legacy.meta WHERE key = ?1",
                params![crate::oplog::schema::META_KEY_OPLOG_STATE_VERSION],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .and_then(|s| s.trim().parse().ok());
        let oplog_tables = [
            "log_peers",
            "log_claims",
            "log_waivers",
            "log_units",
            "log_functions",
            "log_verdicts",
            "log_config",
            "log_pins",
            "log_bugs",
            "log_data_states",
        ];
        let mut all_oplog_present =
            legacy_oplog_ver == Some(crate::oplog::schema::OPLOG_STATE_VERSION);
        if all_oplog_present {
            for tbl in oplog_tables {
                if !table_exists_in(&tx, "legacy", tbl)? {
                    all_oplog_present = false;
                    break;
                }
            }
        }
        if all_oplog_present {
            for tbl in oplog_tables {
                copy_common_columns(&tx, "legacy", "main", tbl, None)?;
            }
        } else if count_rows(&tx, "main", "ops")? > 0 {
            crate::oplog::apply::rebuild(&tx)?;
        }

        // Copy `worktrees` and per-worktree cache tables excluding pruned dead worktrees.
        let wt_filter = if pruned_worktrees.is_empty() {
            None
        } else {
            tx.execute_batch(
                "CREATE TEMP TABLE IF NOT EXISTS _pruned_worktrees (worktree TEXT PRIMARY KEY);",
            )?;
            let mut ins =
                tx.prepare("INSERT OR IGNORE INTO temp._pruned_worktrees (worktree) VALUES (?1)")?;
            for wt in &pruned_worktrees {
                ins.execute(params![wt])?;
            }
            Some("worktree NOT IN (SELECT worktree FROM temp._pruned_worktrees)")
        };
        copy_common_columns(&tx, "legacy", "main", "worktrees", wt_filter)?;

        // 2. `telemetry.db`: permanent local `jobs`, `calls`, and traces (`trace_blobs`, `call_trace`).
        copy_common_columns(&tx, "legacy", "telemetry", "jobs", None)?;
        copy_common_columns(&tx, "legacy", "telemetry", "calls", None)?;
        if has_legacy_trace {
            copy_common_columns(&tx, "legacy_trace", "telemetry", "trace_blobs", None)?;
            copy_common_columns(&tx, "legacy_trace", "telemetry", "call_trace", None)?;
        }

        // 3. `cache.db`: live per-checkout projections and shared workstation caches.
        for tbl in ["units", "functions", "claims", "waivers", "cache_stamps"] {
            copy_common_columns(&tx, "legacy", "cache", tbl, wt_filter)?;
        }
        for tbl in [
            "source_hashes",
            "verdicts",
            "undname",
            "embeddings",
            "corpus_features",
            "skipped_addrs",
            "gemini_quota",
        ] {
            copy_common_columns(&tx, "legacy", "cache", tbl, None)?;
        }

        // Stamp current schema versions across all three files.
        for (schema_name, table, key, val) in [
            (
                "main",
                "meta",
                META_KEY_HISTORY_VERSION,
                HISTORY_SCHEMA_VERSION,
            ),
            (
                "main",
                "meta",
                META_KEY_REBUILDABLE_VERSION,
                REBUILDABLE_SCHEMA_VERSION,
            ),
            (
                "main",
                "meta",
                crate::oplog::schema::META_KEY_OPLOG_STATE_VERSION,
                crate::oplog::schema::OPLOG_STATE_VERSION,
            ),
            (
                "telemetry",
                "telemetry_meta",
                META_KEY_HISTORY_VERSION,
                HISTORY_SCHEMA_VERSION,
            ),
            (
                "cache",
                "cache_meta",
                META_KEY_REBUILDABLE_VERSION,
                REBUILDABLE_SCHEMA_VERSION,
            ),
        ] {
            let sql = format!(
                "INSERT INTO {schema_name}.{table} (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value"
            );
            tx.execute(&sql, params![key, val.to_string()])?;
        }

        // 4. Strict lossless row-count verification before committing.
        let ops_copied = verify_row_count(&tx, "legacy", "main", "ops")?;
        let jobs_copied = verify_row_count(&tx, "legacy", "telemetry", "jobs")?;
        let calls_copied = verify_row_count(&tx, "legacy", "telemetry", "calls")?;
        let (trace_blobs_copied, trace_links_copied) = if has_legacy_trace {
            (
                verify_row_count(&tx, "legacy_trace", "telemetry", "trace_blobs")?,
                verify_row_count(&tx, "legacy_trace", "telemetry", "call_trace")?,
            )
        } else {
            (0, 0)
        };
        let verdicts_copied = verify_row_count(&tx, "legacy", "cache", "verdicts")?;
        for tbl in [
            "undname",
            "embeddings",
            "corpus_features",
            "skipped_addrs",
            "gemini_quota",
        ] {
            verify_row_count(&tx, "legacy", "cache", tbl)?;
        }

        tx.commit()?;
        SplitMigrationReport {
            ops_copied,
            jobs_copied,
            calls_copied,
            trace_links_copied,
            trace_blobs_copied,
            verdicts_copied,
            worktrees_kept,
            worktrees_pruned,
        }
    };

    if has_legacy_trace {
        conn.execute("DETACH DATABASE legacy_trace", [])?;
    }
    conn.execute("DETACH DATABASE legacy", [])?;
    // Checkpoint and clear WAL sidecars on all three staged files before closing handles so
    // atomic rename works cleanly on Windows and Linux without stray `-wal`/`-shm` files.
    conn.execute_batch(
        "PRAGMA main.wal_checkpoint(TRUNCATE);
         PRAGMA telemetry.wal_checkpoint(TRUNCATE);
         PRAGMA cache.wal_checkpoint(TRUNCATE);
         PRAGMA main.journal_mode = DELETE;
         PRAGMA telemetry.journal_mode = DELETE;
         PRAGMA cache.journal_mode = DELETE;",
    )?;
    drop(conn);
    Ok(report)
}
