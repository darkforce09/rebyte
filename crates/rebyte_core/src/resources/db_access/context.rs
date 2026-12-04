//! Scoped and process-wide [`DbContext`] state: CLI overrides, sole [`WriterHandle`] routing,
//! serialized standalone writes, and recording of edited classes.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use rebyte_storage::{Database, WriterHandle};

use super::freshness::is_non_empty_file;
use super::migrate;
use crate::{Error, job_context, workspace};

/// CLI global overrides (`--db`, `--export-db`, `--worktree`) applied once at process startup.
#[derive(Debug, Clone, Default)]
pub struct StorageOverrides {
    pub db_path: Option<PathBuf>,
    pub export_db_path: Option<PathBuf>,
    pub worktree: Option<String>,
    /// When `true` (set by the `rebyte` CLI whenever `--db` is not passed), read-only freshness
    /// refreshes route through headless `rebyte daemon` via IPC `cache_refresh` instead of opening
    /// `rebyte.db` read-write in-process.
    pub use_ipc_freshness: bool,
}

struct InstalledWriter {
    raw_path: PathBuf,
    canonical_path: PathBuf,
    handle: WriterHandle,
}

struct DbContextInner {
    overrides: RwLock<Option<StorageOverrides>>,
    installed_writer: RwLock<Option<InstalledWriter>>,
    standalone_locks: Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>,
}

/// Cloneable database access handle holding storage overrides, optional sole [`WriterHandle`],
/// and per-database standalone write locks.
#[derive(Clone)]
pub struct DbContext {
    inner: Arc<DbContextInner>,
}

static GLOBAL: OnceLock<DbContext> = OnceLock::new();

impl DbContext {
    /// Returns the process-wide shared [`DbContext`].
    pub fn global() -> Self {
        GLOBAL
            .get_or_init(|| Self {
                inner: Arc::new(DbContextInner {
                    overrides: RwLock::new(None),
                    installed_writer: RwLock::new(None),
                    standalone_locks: Mutex::new(HashMap::new()),
                }),
            })
            .clone()
    }

    /// Creates an isolated [`DbContext`] with explicit [`StorageOverrides`] for ECS injection or tests.
    pub fn new(overrides: StorageOverrides) -> Self {
        Self {
            inner: Arc::new(DbContextInner {
                overrides: RwLock::new(Some(overrides)),
                installed_writer: RwLock::new(None),
                standalone_locks: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// Installs the sole `rebyte.db` [`WriterHandle`] inside headless `rebyte daemon`.
    pub fn install_writer(&self, db_path: PathBuf, writer: WriterHandle) {
        let canonical_path = workspace::resolve_path(&db_path);
        let mut guard = self
            .inner
            .installed_writer
            .write()
            .unwrap_or_else(|err| err.into_inner());
        *guard = Some(InstalledWriter {
            raw_path: db_path,
            canonical_path,
            handle: writer,
        });
    }

    /// Uninstalls the [`WriterHandle`] on graceful `rebyte daemon` shutdown.
    pub fn clear_writer(&self) {
        let mut guard = self
            .inner
            .installed_writer
            .write()
            .unwrap_or_else(|err| err.into_inner());
        *guard = None;
    }

    /// Returns the installed sole [`WriterHandle`] if `db_path` matches the daemon's `rebyte.db`.
    pub fn writer_for(&self, db_path: &Path) -> Option<WriterHandle> {
        {
            let guard = self
                .inner
                .installed_writer
                .read()
                .unwrap_or_else(|err| err.into_inner());
            let installed = guard.as_ref()?;
            if db_path == installed.raw_path.as_path()
                || db_path == installed.canonical_path.as_path()
            {
                return Some(installed.handle.clone());
            }
        }
        // Canonicalize outside the RwLock read guard in case `db_path` is a symlink or relative path.
        let target = workspace::resolve_path(db_path);
        let guard = self
            .inner
            .installed_writer
            .read()
            .unwrap_or_else(|err| err.into_inner());
        let installed = guard.as_ref()?;
        if target == installed.canonical_path {
            Some(installed.handle.clone())
        } else {
            None
        }
    }

    /// Installs CLI storage overrides once (no-op if already initialized).
    pub fn init_overrides(&self, overrides: StorageOverrides) {
        let mut guard = self
            .inner
            .overrides
            .write()
            .unwrap_or_else(|err| err.into_inner());
        if guard.is_none() {
            *guard = Some(overrides);
        }
    }

    /// Returns `true` when `--db <PATH>` was passed explicitly (isolated standalone mode).
    pub fn is_standalone(&self) -> bool {
        self.inner
            .overrides
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .as_ref()
            .is_some_and(|o| o.db_path.is_some())
    }

    pub(super) fn has_export_db_override(&self) -> bool {
        self.inner
            .overrides
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .as_ref()
            .is_some_and(|o| o.export_db_path.is_some())
    }

    /// Returns `true` when read-only freshness imports must route over IPC to headless `rebyte daemon`.
    pub fn ipc_freshness_enabled(&self) -> bool {
        self.inner
            .overrides
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .as_ref()
            .is_some_and(|o| o.use_ipc_freshness && o.db_path.is_none())
    }

    /// Active `rebyte.db` path for `root` (respecting `--db <PATH>` override).
    pub fn db_path_for(&self, root: &Path) -> PathBuf {
        let override_path = self
            .inner
            .overrides
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .as_ref()
            .and_then(|o| o.db_path.clone());
        override_path.unwrap_or_else(|| workspace::rebyte_db_path_for(root))
    }

    /// Active `analysis.db` path for `root` (respecting `--export-db <PATH>` override).
    pub fn export_db_path_for(&self, root: &Path) -> PathBuf {
        let override_path = self
            .inner
            .overrides
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .as_ref()
            .and_then(|o| o.export_db_path.clone());
        match override_path {
            Some(path) => path,
            None => {
                let _ = migrate::ensure_export_db_migrated(root);
                workspace::export_db_path_for(root)
            }
        }
    }

    /// Migrates legacy `ghidra.db` into `analysis.db` when `--export-db` is not overridden.
    pub fn ensure_export_db_ready(&self, root: &Path) -> Result<PathBuf, Error> {
        if !self.has_export_db_override() {
            migrate::ensure_export_db_migrated(root)?;
        }
        Ok(self.export_db_path_for(root))
    }

    /// Active worktree session name for `root` (active job context -> `--worktree` -> git worktree).
    pub fn worktree_for(&self, root: &Path) -> String {
        if let Some(Some(wt)) = job_context::with_current_job(|job| {
            let job_root = job.checkout_root();
            if root == job_root
                || workspace::resolve_path(root) == workspace::resolve_path(job_root)
            {
                Some(job.worktree().to_string())
            } else {
                None
            }
        }) {
            return wt;
        }
        let override_wt = self
            .inner
            .overrides
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .as_ref()
            .and_then(|o| o.worktree.clone());
        override_wt.unwrap_or_else(|| workspace::worktree_name_for(root))
    }

    pub(super) fn standalone_lock_for(&self, db_path: &Path) -> Arc<Mutex<()>> {
        let key = canonical_lock_key(db_path);
        let mut map = self
            .inner
            .standalone_locks
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        Arc::clone(map.entry(key).or_insert_with(|| Arc::new(Mutex::new(()))))
    }

    /// Executes a write closure serially against `db_path` (with sibling `telemetry.db` and
    /// `cache.db` attached): routes through the sole installed [`WriterHandle`] inside
    /// `rebyte daemon`, or acquires the per-path standalone mutex in standalone/test mode.
    pub fn write_db_at<T, F>(&self, db_path: &Path, f: F) -> Result<T, Error>
    where
        T: Send + 'static,
        F: FnOnce(&mut Database) -> rebyte_storage::Result<T> + Send + 'static,
    {
        if let Some(writer) = self.writer_for(db_path) {
            return Ok(writer.write(f)?);
        }
        let lock = self.standalone_lock_for(db_path);
        let _guard = lock.lock().unwrap_or_else(|err| err.into_inner());
        let mut db = Database::open_rw(db_path)?;
        Ok(f(&mut db)?)
    }

    /// Executes a write closure against the active repository's `state.db` and returns its result.
    pub fn write_db<T, F>(&self, root: &Path, f: F) -> Result<T, Error>
    where
        T: Send + 'static,
        F: FnOnce(&mut Database, &str) -> rebyte_storage::Result<T> + Send + 'static,
    {
        if !self.is_standalone() {
            migrate::ensure_rebyte_db_migrated(root)?;
        }
        let db_path = self.db_path_for(root);
        let worktree = self.worktree_for(root);
        self.write_db_at(&db_path, move |db| f(db, &worktree))
    }

    /// Opens read-only standalone access to the analysis database with a clear setup hint if absent.
    pub fn open_ghidra_ro(&self, root: &Path) -> Result<Database, Error> {
        let path = self.ensure_export_db_ready(root)?;
        if !is_non_empty_file(&path) {
            return Err(Error::Message(format!(
                "missing analysis database at {}: run `rebyte setup` to build it",
                path.display()
            )));
        }
        Ok(Database::open_ghidra_ro(&path)?)
    }

    /// Records every edited (`dirty_export = 1`) class of the active worktree as operations.
    pub fn record_dirty_units(&self, root: &Path) -> Result<usize, Error> {
        let root_owned = root.to_path_buf();
        self.write_db(root, move |db, worktree| {
            super::log_cache::record_dirty_units(db, worktree, &root_owned)
        })
    }
}

/// Computes a stable canonical key even before `path` (or `.workstation/`) exists on disk,
/// ensuring concurrent cold-start callers contend on the exact same standalone mutex.
pub(super) fn canonical_lock_key(path: &Path) -> PathBuf {
    if path.exists() {
        return workspace::resolve_path(path);
    }
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(path)
    } else {
        path.to_path_buf()
    };
    let mut tail: Vec<OsString> = Vec::new();
    let mut cursor = abs.as_path();
    while !cursor.exists() {
        match (cursor.file_name(), cursor.parent()) {
            (Some(name), Some(parent)) => {
                tail.push(name.to_os_string());
                cursor = parent;
            }
            _ => return abs,
        }
    }
    let mut resolved = workspace::resolve_path(cursor);
    for part in tail.into_iter().rev() {
        resolved.push(part);
    }
    resolved
}
