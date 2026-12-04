//! Process-wide and scoped [`DbContext`] storage configuration (`--db`, `--export-db`,
//! `--worktree`), sole `WriterHandle` routing inside `rebyte daemon`, serialized standalone
//! writes, single-open read-only freshness guards, and the per-checkout cache of the operation
//! log.

mod context;
mod freshness;
pub mod log_cache;
mod log_record;
mod migrate;
mod source_tree;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rebyte_storage::{Database, WriterHandle};

pub use log_cache::RefreshSummary;

use crate::Error;

pub use context::{DbContext, StorageOverrides};
pub use migrate::{ensure_export_db_migrated, ensure_rebyte_db_migrated, ensure_trace_db_migrated};

/// Installs the sole `rebyte.db` [`WriterHandle`] inside headless `rebyte daemon`.
pub fn install_writer(db_path: PathBuf, writer: WriterHandle) {
    DbContext::global().install_writer(db_path, writer);
}

/// Uninstalls the process-wide [`WriterHandle`] on graceful `rebyte daemon` shutdown.
pub fn clear_writer() {
    DbContext::global().clear_writer();
}

/// Returns the installed sole [`WriterHandle`] if `db_path` matches the daemon's `rebyte.db`.
pub fn writer_for(db_path: &Path) -> Option<WriterHandle> {
    DbContext::global().writer_for(db_path)
}

/// Installs CLI storage overrides once at process startup.
pub fn init_overrides(overrides: StorageOverrides) {
    DbContext::global().init_overrides(overrides);
}

/// Returns `true` when `--db <PATH>` was passed explicitly (isolated standalone mode).
pub fn is_standalone() -> bool {
    DbContext::global().is_standalone()
}

/// Returns `true` when read-only freshness imports must route over IPC to headless `rebyte daemon`.
pub fn ipc_freshness_enabled() -> bool {
    DbContext::global().ipc_freshness_enabled()
}

/// Active `rebyte.db` path for `root` (respecting `--db <PATH>` override).
pub fn db_path_for(root: &Path) -> PathBuf {
    DbContext::global().db_path_for(root)
}

/// Active `analysis.db` path for `root` (respecting `--export-db <PATH>` override).
pub fn export_db_path_for(root: &Path) -> PathBuf {
    DbContext::global().export_db_path_for(root)
}

/// Ensures legacy `ghidra.db` has been migrated to `analysis.db` (unless `--export-db` is set)
/// and returns the active analysis database path.
pub fn ensure_export_db_ready(root: &Path) -> Result<PathBuf, Error> {
    DbContext::global().ensure_export_db_ready(root)
}

/// Active worktree session name for `root` (active job context -> `--worktree` -> git worktree).
pub fn worktree_for(root: &Path) -> String {
    DbContext::global().worktree_for(root)
}

/// Current Unix timestamp in seconds.
pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Executes a write closure serially against `db_path`: routes through the sole installed
/// [`WriterHandle`] inside `rebyte daemon`, or serializes a direct WAL connection in standalone mode.
pub fn write_db_at<T, F>(db_path: &Path, f: F) -> Result<T, Error>
where
    T: Send + 'static,
    F: FnOnce(&mut Database) -> rebyte_storage::Result<T> + Send + 'static,
{
    DbContext::global().write_db_at(db_path, f)
}

/// Executes a write closure against the active repository's `rebyte.db` and returns its result.
pub fn write_db<T, F>(root: &Path, f: F) -> Result<T, Error>
where
    T: Send + 'static,
    F: FnOnce(&mut Database, &str) -> rebyte_storage::Result<T> + Send + 'static,
{
    DbContext::global().write_db(root, f)
}

/// Read-only freshness guard: refreshes `worktree`'s cached rows from the operation log when
/// they are stale.
pub fn ensure_fresh_at(
    checkout_root: &Path,
    db_path: &Path,
    worktree: &str,
) -> Result<RefreshSummary, Error> {
    DbContext::global().ensure_fresh_at(checkout_root, db_path, worktree)
}

/// Freshness guard for the active repository root and CLI overrides.
pub fn ensure_fresh(root: &Path) -> Result<RefreshSummary, Error> {
    DbContext::global().ensure_fresh(root)
}

/// Runs the freshness guard and returns a read-only connection to `db_path`, reusing the
/// initial read-only connection when clean.
pub fn open_ro_fresh_at(
    checkout_root: &Path,
    db_path: &Path,
    worktree: &str,
) -> Result<Database, Error> {
    DbContext::global().open_ro_fresh_at(checkout_root, db_path, worktree)
}

/// Runs the freshness guard, then opens `rebyte.db` strictly read-only.
pub fn open_ro_fresh(root: &Path) -> Result<(Database, String), Error> {
    DbContext::global().open_ro_fresh(root)
}

/// Opens read-only standalone access to the Ghidra export database with a clear setup hint if absent.
pub fn open_ghidra_ro(root: &Path) -> Result<Database, Error> {
    DbContext::global().open_ghidra_ro(root)
}

/// Records every edited (`dirty_export = 1`) class of the active worktree as operations.
pub fn record_dirty_units(root: &Path) -> Result<usize, Error> {
    DbContext::global().record_dirty_units(root)
}
