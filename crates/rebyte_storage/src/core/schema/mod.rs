//! SQLite DDL schemas for the 4-DB split (`state.db`, `telemetry.db`, `cache.db`, and read-only
//! `analysis.db`), plus split schema versioning (`history_schema_version` vs.
//! `rebuildable_schema_version`).

mod ghidra_tables;
mod tables;

pub(crate) use ghidra_tables::GHIDRA_DB_DDL;

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use tables::{
    CACHE_DDL, DROP_CACHE_SQL, HISTORY_V2_COLUMNS_SQL, HISTORY_V3_COLUMNS_SQL, STATE_META_DDL,
    TELEMETRY_DDL,
};

use crate::core::database::{DEFAULT_APP_IDLE_TIMEOUT_SECS, telemetry_db_path_for_state};
use crate::error::{Error, Result, io_err};

/// Current schema version for non-rebuildable local telemetry (`telemetry.db`: `jobs`, `calls`, traces).
pub(crate) const HISTORY_SCHEMA_VERSION: u32 = 3;
/// Current schema version for disposable `cache.db` tables (v5 adds strictly ephemeral
/// `cache.compiler_insights` and `cache.obj_cache_index` for portable `.obj`/verdict sharing).
pub(crate) const REBUILDABLE_SCHEMA_VERSION: u32 = 5;
/// Current schema version for read-only `analysis.db` (v3 adds deterministically mined
/// `strings`/`string_refs`, `rtti_inheritance`, `rtti_lambdas`, `sqf_commands`,
/// `extracted_fields`, `function_metrics`, and `inlined_runs`).
pub(crate) const EXPORT_SCHEMA_VERSION: u32 = 3;

pub(crate) const META_KEY_HISTORY_VERSION: &str = "history_schema_version";
pub(crate) const META_KEY_REBUILDABLE_VERSION: &str = "rebuildable_schema_version";
pub(crate) const META_KEY_EXPORT_VERSION: &str = "ghidra_schema_version";
pub(crate) const META_KEY_EXPORT_SHA256: &str = "ghidra_sha256";
pub(crate) const META_KEY_EMBEDDING_DIM: &str = "embedding_dim";
pub(crate) const META_KEY_EMBEDDING_MODEL: &str = "embedding_model";
pub(crate) const META_KEY_APP_IDLE_TIMEOUT_SECS: &str = "app_idle_timeout_secs";
pub(crate) const META_KEY_UNITS_REVISION: &str = "units_revision";

/// Target schema versions for split database initialization/upgrade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SchemaTargets {
    pub(crate) history: u32,
    pub(crate) rebuildable: u32,
}

impl Default for SchemaTargets {
    fn default() -> Self {
        Self {
            history: HISTORY_SCHEMA_VERSION,
            rebuildable: REBUILDABLE_SCHEMA_VERSION,
        }
    }
}

/// Computes the backup path `<db_path>.pre-v<target>.bak` (e.g., `telemetry.db.pre-v3.bak`).
pub(crate) fn pre_migration_backup_path(db_path: &Path, target_version: u32) -> PathBuf {
    let mut name = db_path.as_os_str().to_os_string();
    name.push(format!(".pre-v{target_version}.bak"));
    PathBuf::from(name)
}

pub(crate) fn table_exists_in(conn: &Connection, schema: &str, table: &str) -> Result<bool> {
    let sql = format!("SELECT 1 FROM {schema}.sqlite_master WHERE type = 'table' AND name = ?1");
    let found: Option<i64> = conn
        .query_row(&sql, params![table], |r| r.get(0))
        .optional()?;
    Ok(found.is_some())
}

fn read_meta_u32(conn: &Connection, schema: &str, table: &str, key: &str) -> Result<Option<u32>> {
    if !table_exists_in(conn, schema, table)? {
        return Ok(None);
    }
    let sql = format!("SELECT value FROM {schema}.{table} WHERE key = ?1");
    let raw: Option<String> = conn
        .query_row(&sql, params![key], |r| r.get(0))
        .optional()?;
    match raw {
        None => Ok(None),
        Some(text) => text
            .trim()
            .parse::<u32>()
            .map(Some)
            .map_err(|_| Error::SchemaMismatch {
                message: format!("invalid integer for {schema}.{table} `{key}`: `{text}`"),
            }),
    }
}

fn write_meta_u32(
    conn: &Connection,
    schema: &str,
    table: &str,
    key: &str,
    value: u32,
) -> Result<()> {
    let sql = format!(
        "INSERT INTO {schema}.{table} (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value"
    );
    conn.execute(&sql, params![key, value.to_string()])?;
    Ok(())
}

fn ensure_app_idle_timeout_seeded(conn: &mut Connection) -> Result<()> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM main.meta WHERE key = ?1",
            params![META_KEY_APP_IDLE_TIMEOUT_SECS],
            |r| r.get(0),
        )
        .optional()?;
    if exists.is_none() {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT OR IGNORE INTO main.meta (key, value) VALUES (?1, ?2)",
            params![
                META_KEY_APP_IDLE_TIMEOUT_SECS,
                DEFAULT_APP_IDLE_TIMEOUT_SECS.to_string(),
            ],
        )?;
        tx.commit()?;
    }
    Ok(())
}

/// Initializes or upgrades `state.db` (`main`), `telemetry.db` (`telemetry`), and `cache.db`
/// (`cache`) with independent `history_schema_version` vs. `rebuildable_schema_version` tracking.
///
/// `history_migrator` runs inside an `IMMEDIATE` transaction when upgrading `history_schema_version`
/// from `from` to `to` (after verifying `PRAGMA telemetry.wal_checkpoint(TRUNCATE)` reports
/// `busy == 0` and creating `<telemetry_path>.pre-v<to>.bak` for file-backed DBs).
pub(crate) fn ensure_schema_with<F>(
    conn: &mut Connection,
    state_db_path: Option<&Path>,
    targets: SchemaTargets,
    mut history_migrator: F,
) -> Result<()>
where
    F: FnMut(&Connection, u32, u32) -> Result<()>,
{
    // Fast path: when all three schemas already have current version stamps and sentinel tables,
    // skip all DDL batches so steady-state opens acquire zero write locks.
    if table_exists_in(conn, "main", "meta")?
        && table_exists_in(conn, "telemetry", "jobs")?
        && table_exists_in(conn, "cache", "units")?
        && table_exists_in(conn, "cache", "work_queue")?
        && table_exists_in(conn, "cache", "canonical_signatures")?
        && table_exists_in(conn, "cache", "compiler_insights")?
        && table_exists_in(conn, "cache", "obj_cache_index")?
        && table_exists_in(conn, "cache", "c2_traces")?
    {
        let main_hist = read_meta_u32(conn, "main", "meta", META_KEY_HISTORY_VERSION)?;
        let telem_hist = read_meta_u32(
            conn,
            "telemetry",
            "telemetry_meta",
            META_KEY_HISTORY_VERSION,
        )?;
        let main_cache = read_meta_u32(conn, "main", "meta", META_KEY_REBUILDABLE_VERSION)?;
        let local_cache = read_meta_u32(conn, "cache", "cache_meta", META_KEY_REBUILDABLE_VERSION)?;
        if main_hist == Some(targets.history)
            && telem_hist == Some(targets.history)
            && main_cache == Some(targets.rebuildable)
            && local_cache == Some(targets.rebuildable)
            && crate::oplog::schema::is_current(conn)?
        {
            ensure_app_idle_timeout_seeded(conn)?;
            return Ok(());
        }
    }

    // Slow path: initialize tables or run migrations inside IMMEDIATE transactions so concurrent
    // openers never hit SQLITE_BUSY on DEFERRED read->write upgrades.
    {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(STATE_META_DDL)?;
        tx.commit()?;
    }

    // 1. Permanent local telemetry schema (`telemetry.db`: `jobs`, `calls`, traces): NEVER dropped.
    let stored_history = read_meta_u32(
        conn,
        "telemetry",
        "telemetry_meta",
        META_KEY_HISTORY_VERSION,
    )?
    .or(read_meta_u32(
        conn,
        "main",
        "meta",
        META_KEY_HISTORY_VERSION,
    )?);
    let telemetry_has_tables = table_exists_in(conn, "telemetry", "jobs")?;
    match stored_history {
        None => {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute_batch(TELEMETRY_DDL)?;
            write_meta_u32(
                &tx,
                "telemetry",
                "telemetry_meta",
                META_KEY_HISTORY_VERSION,
                targets.history,
            )?;
            write_meta_u32(
                &tx,
                "main",
                "meta",
                META_KEY_HISTORY_VERSION,
                targets.history,
            )?;
            tx.commit()?;
        }
        Some(current) if current == targets.history || !telemetry_has_tables => {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute_batch(TELEMETRY_DDL)?;
            write_meta_u32(
                &tx,
                "telemetry",
                "telemetry_meta",
                META_KEY_HISTORY_VERSION,
                targets.history,
            )?;
            write_meta_u32(
                &tx,
                "main",
                "meta",
                META_KEY_HISTORY_VERSION,
                targets.history,
            )?;
            tx.commit()?;
        }
        Some(current) if current > targets.history => {
            return Err(Error::SchemaMismatch {
                message: format!(
                    "telemetry.db history_schema_version is {current}, newer than supported version {}",
                    targets.history
                ),
            });
        }
        Some(current) => {
            if let Some(state_path) = state_db_path {
                let telem_path = telemetry_db_path_for_state(state_path);
                if telem_path.is_file() {
                    let busy: i64 =
                        conn.query_row("PRAGMA telemetry.wal_checkpoint(TRUNCATE)", [], |r| {
                            r.get(0)
                        })?;
                    if busy != 0 {
                        return Err(Error::SchemaMismatch {
                            message: format!(
                                "pre-migration wal_checkpoint(TRUNCATE) for {} reported busy={busy}; close active connections before migrating",
                                telem_path.display()
                            ),
                        });
                    }
                    let backup = pre_migration_backup_path(&telem_path, targets.history);
                    std::fs::copy(&telem_path, &backup).map_err(|e| io_err(&backup, e))?;
                }
            }
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            history_migrator(&tx, current, targets.history)?;
            tx.execute_batch(TELEMETRY_DDL)?;
            write_meta_u32(
                &tx,
                "telemetry",
                "telemetry_meta",
                META_KEY_HISTORY_VERSION,
                targets.history,
            )?;
            write_meta_u32(
                &tx,
                "main",
                "meta",
                META_KEY_HISTORY_VERSION,
                targets.history,
            )?;
            tx.commit()?;
        }
    }

    // 2. Disposable cache schema (`cache.db`): drop & recreate cleanly on version bump,
    // or recreate cleanly if `cache.db` was deleted on disk.
    let stored_rebuildable =
        read_meta_u32(conn, "cache", "cache_meta", META_KEY_REBUILDABLE_VERSION)?;
    let cache_has_tables = table_exists_in(conn, "cache", "units")?;
    match stored_rebuildable {
        None => {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            if cache_has_tables {
                tx.execute_batch(DROP_CACHE_SQL)?;
            }
            tx.execute_batch(CACHE_DDL)?;
            write_meta_u32(
                &tx,
                "cache",
                "cache_meta",
                META_KEY_REBUILDABLE_VERSION,
                targets.rebuildable,
            )?;
            write_meta_u32(
                &tx,
                "main",
                "meta",
                META_KEY_REBUILDABLE_VERSION,
                targets.rebuildable,
            )?;
            tx.commit()?;
        }
        Some(current) if current == targets.rebuildable && cache_has_tables => {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute_batch(CACHE_DDL)?;
            write_meta_u32(
                &tx,
                "main",
                "meta",
                META_KEY_REBUILDABLE_VERSION,
                targets.rebuildable,
            )?;
            tx.commit()?;
        }
        Some(_) => {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute_batch(DROP_CACHE_SQL)?;
            tx.execute_batch(CACHE_DDL)?;
            write_meta_u32(
                &tx,
                "cache",
                "cache_meta",
                META_KEY_REBUILDABLE_VERSION,
                targets.rebuildable,
            )?;
            write_meta_u32(
                &tx,
                "main",
                "meta",
                META_KEY_REBUILDABLE_VERSION,
                targets.rebuildable,
            )?;
            tx.commit()?;
        }
    }

    // 3. Operation log (`state.db`): `ops` is permanent; `log_*` replays when its version changes.
    crate::oplog::schema::ensure(conn)?;

    // Seed configurable `app_idle_timeout_secs` default (300s) without overwriting user edits.
    ensure_app_idle_timeout_seeded(conn)?;

    Ok(())
}

/// Default production schema initialization with additive history migrations.
pub(crate) fn ensure_schema(conn: &mut Connection, state_db_path: Option<&Path>) -> Result<()> {
    ensure_schema_with(
        conn,
        state_db_path,
        SchemaTargets::default(),
        migrate_history,
    )
}

/// Additive history migrations on `telemetry.db`:
/// - v1 -> v2 adds per-call tuning columns and `jobs.build_id`.
/// - v2 -> v3 adds `context_providers_json`, `match_pct`, `difficulty`, and `diff_summary_json`.
fn migrate_history(tx: &Connection, from: u32, to: u32) -> Result<()> {
    match (from, to) {
        (1, 2) => {
            tx.execute_batch(HISTORY_V2_COLUMNS_SQL)?;
            tx.execute_batch(TELEMETRY_DDL)?;
            Ok(())
        }
        (1, 3) => {
            tx.execute_batch(HISTORY_V2_COLUMNS_SQL)?;
            tx.execute_batch(HISTORY_V3_COLUMNS_SQL)?;
            tx.execute_batch(TELEMETRY_DDL)?;
            Ok(())
        }
        (2, 3) => {
            tx.execute_batch(HISTORY_V3_COLUMNS_SQL)?;
            tx.execute_batch(TELEMETRY_DDL)?;
            Ok(())
        }
        _ => Err(Error::SchemaMismatch {
            message: format!("no history migration defined from v{from} to v{to}"),
        }),
    }
}
