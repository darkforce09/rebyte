//! Non-destructive, lock-serialized one-time migration of legacy SQLite databases
//! (`.rebyte/db/{rebyte,trace,ghidra}.db`, `.workstation/rebyte/db/{rebyte,trace,ghidra}.db`,
//! and flat `.workstation/{rebyte,ghidra}.db`) into the 4-DB split under
//! `<main>/.rebyte/db/{state,telemetry,cache,analysis}.db`.
//!
//! Legacy database files are never modified or deleted; an active legacy daemon holding
//! `.workstation/rebyte/run/daemon.lock` or `.workstation/daemon.lock` causes migration to fail
//! closed so WAL state is never copied mid-write.

use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::daemon_ipc::wire::daemon_files::{
    legacy_app_lock_path_for, legacy_rebyte_app_lock_path_for, migrate_lock_path_for,
};
use crate::daemon_ipc::wire::daemon_lock::is_app_lock_held;
use crate::{Error, workspace};

struct MigrateLockGuard {
    file: File,
}

impl MigrateLockGuard {
    fn acquire(root: &Path) -> Result<Self, Error> {
        let path = migrate_lock_path_for(root);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| Error::FileIo {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|source| Error::FileIo {
                path: path.clone(),
                source,
            })?;
        file.lock()
            .map_err(|source| Error::FileIo { path, source })?;
        Ok(Self { file })
    }
}

impl Drop for MigrateLockGuard {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

fn note_once(path: &Path, message: &str) {
    if cfg!(test) {
        return;
    }
    static NOTED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    let seen = NOTED.get_or_init(|| Mutex::new(HashSet::new()));
    let mut guard = seen.lock().unwrap_or_else(|err| err.into_inner());
    if guard.insert(path.to_path_buf()) {
        eprintln!("note: {message}");
    }
}

fn ensure_no_legacy_daemon(root: &Path, legacy_db: &Path, new_db: &Path) -> Result<(), Error> {
    for legacy_lock in [
        legacy_rebyte_app_lock_path_for(root),
        legacy_app_lock_path_for(root),
    ] {
        if is_app_lock_held(&legacy_lock) {
            return Err(Error::Message(format!(
                "an older `rebyte daemon` still holds {}; stop it before migrating {} to {}",
                legacy_lock.display(),
                legacy_db.display(),
                new_db.display()
            )));
        }
    }
    Ok(())
}

fn first_existing_file(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.is_file()).cloned()
}

/// Non-destructively migrates legacy `rebyte.db` (+ sibling `trace.db` when present) from
/// `.rebyte/db/` or `.workstation/` into `<main>/.rebyte/db/{state,telemetry,cache}.db`.
///
/// Original legacy files are never modified or deleted. Returns `Ok(true)` when a migration was
/// performed, `Ok(false)` when `state.db` already exists or no legacy database is present.
pub fn ensure_rebyte_db_migrated(root: &Path) -> Result<bool, Error> {
    let state_db = workspace::state_db_path_for(root);
    if state_db.exists() {
        return Ok(false);
    }
    let db_dir = workspace::db_dir_for(root);
    let ws = workspace::legacy_workstation_for(root);
    let candidates = [
        db_dir.join("rebyte.db"),
        ws.join("rebyte").join("db").join("rebyte.db"),
        ws.join("rebyte.db"),
    ];
    let Some(legacy_db) = first_existing_file(&candidates) else {
        return Ok(false);
    };
    ensure_no_legacy_daemon(root, &legacy_db, &state_db)?;

    let _guard = MigrateLockGuard::acquire(root)?;
    if state_db.exists() {
        return Ok(false);
    }
    let Some(legacy_db) = first_existing_file(&candidates) else {
        return Ok(false);
    };
    ensure_no_legacy_daemon(root, &legacy_db, &state_db)?;

    let legacy_trace_candidate = legacy_db.with_file_name("trace.db");
    let legacy_trace = legacy_trace_candidate
        .is_file()
        .then_some(legacy_trace_candidate);
    let report =
        rebyte_storage::migrate_legacy_to_split(&legacy_db, legacy_trace.as_deref(), &state_db)?;
    note_once(
        &state_db,
        &format!(
            "migrated {} -> state.db + telemetry.db + cache.db (ops={}, jobs={}, calls={}, pruned {} stale worktrees; original kept as backup)",
            legacy_db.display(),
            report.ops_copied,
            report.jobs_copied,
            report.calls_copied,
            report.worktrees_pruned,
        ),
    );
    Ok(true)
}

/// Ensures legacy `trace.db` rows have been folded into `<main>/.rebyte/db/telemetry.db` via
/// [`ensure_rebyte_db_migrated`]. Returns `Ok(true)` only when that split migration ran on this call.
pub fn ensure_trace_db_migrated(root: &Path) -> Result<bool, Error> {
    ensure_rebyte_db_migrated(root)
}

/// Non-destructively migrates legacy `ghidra.db` (`.rebyte/db/ghidra.db`,
/// `.workstation/rebyte/db/ghidra.db`, or flat `.workstation/ghidra.db`) into the v2 read-only
/// `<main>/.rebyte/db/analysis.db` schema (`function_pseudoc` split + `idx_export_vtable_slots_fn`).
///
/// Original `ghidra.db` is never modified or deleted. Returns `Ok(true)` when a migration ran.
pub fn ensure_export_db_migrated(root: &Path) -> Result<bool, Error> {
    let analysis_db = workspace::analysis_db_path_for(root);
    if analysis_db.exists() {
        return Ok(false);
    }
    let db_dir = workspace::db_dir_for(root);
    let ws = workspace::legacy_workstation_for(root);
    let candidates = [
        db_dir.join("ghidra.db"),
        ws.join("rebyte").join("db").join("ghidra.db"),
        ws.join("ghidra.db"),
    ];
    let Some(legacy_db) = first_existing_file(&candidates) else {
        return Ok(false);
    };
    ensure_no_legacy_daemon(root, &legacy_db, &analysis_db)?;

    let _guard = MigrateLockGuard::acquire(root)?;
    if analysis_db.exists() {
        return Ok(false);
    }
    let Some(legacy_db) = first_existing_file(&candidates) else {
        return Ok(false);
    };
    ensure_no_legacy_daemon(root, &legacy_db, &analysis_db)?;

    rebyte_storage::migrate_ghidra_to_analysis(&legacy_db, &analysis_db)?;
    note_once(
        &analysis_db,
        &format!(
            "migrated {} -> {} (original kept as backup)",
            legacy_db.display(),
            analysis_db.display()
        ),
    );
    Ok(true)
}
