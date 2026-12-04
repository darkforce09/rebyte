//! Single-open read-only freshness guards for [`DbContext`]: a checkout's cached rows are
//! refreshed from the operation log whenever the log or the checkout's sources changed.

use std::path::Path;

use rebyte_storage::{Database, WorktreeRecord};

use super::context::{DbContext, canonical_lock_key};
use super::log_cache::{self, RefreshSummary};
use super::{migrate, unix_now};
use crate::{Error, workspace};

enum QuickRoCheck {
    Clean(Database),
    NeedsImport,
}

pub(super) fn is_non_empty_file(path: &Path) -> bool {
    path.is_file() && std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) > 0
}

fn try_ro_fresh(
    checkout_root: &Path,
    db_path: &Path,
    worktree: &str,
) -> Result<QuickRoCheck, Error> {
    if !is_non_empty_file(db_path) {
        return Ok(QuickRoCheck::NeedsImport);
    }
    let Ok(ro) = Database::open_ro(db_path) else {
        return Ok(QuickRoCheck::NeedsImport);
    };
    match log_cache::is_current(&ro, worktree, checkout_root) {
        Ok(true) => Ok(QuickRoCheck::Clean(ro)),
        // Stale cache, or a schema not created yet: refresh through a writer.
        Ok(false) | Err(rebyte_storage::Error::Sql { .. }) => Ok(QuickRoCheck::NeedsImport),
        Err(err) => Err(err.into()),
    }
}

fn run_worktree_refresh(
    rw: &mut Database,
    checkout_root: &Path,
    worktree: &str,
) -> rebyte_storage::Result<RefreshSummary> {
    let now = unix_now();
    rw.worktrees().upsert(&WorktreeRecord {
        worktree: worktree.to_string(),
        checkout_path: workspace::resolve_path(checkout_root)
            .to_string_lossy()
            .into_owned(),
        branch: String::new(),
        git_head: String::new(),
        registered_at: now,
        last_seen_at: now,
    })?;
    log_cache::refresh(rw, worktree, checkout_root)
}

impl DbContext {
    /// Read-only freshness guard: refreshes `worktree`'s cached rows from the operation log when
    /// they are stale, via the installed writer, daemon IPC, or a serialized standalone writer.
    pub fn ensure_fresh_at(
        &self,
        checkout_root: &Path,
        db_path: &Path,
        worktree: &str,
    ) -> Result<RefreshSummary, Error> {
        if let QuickRoCheck::Clean(_ro) = try_ro_fresh(checkout_root, db_path, worktree)? {
            return Ok(RefreshSummary::default());
        }

        if let Some(writer) = self.writer_for(db_path) {
            let root_owned = checkout_root.to_path_buf();
            let wt_owned = worktree.to_string();
            return Ok(writer.write(move |rw| run_worktree_refresh(rw, &root_owned, &wt_owned))?);
        }

        if self.ipc_freshness_enabled() {
            let default_db = workspace::rebyte_db_path_for(checkout_root);
            if canonical_lock_key(db_path) == canonical_lock_key(&default_db) {
                crate::daemon_ipc::client::cache_refresh_blocking(checkout_root, worktree)?;
                return Ok(RefreshSummary::default());
            }
        }

        let lock = self.standalone_lock_for(db_path);
        let _guard = lock.lock().unwrap_or_else(|err| err.into_inner());
        if let QuickRoCheck::Clean(_ro) = try_ro_fresh(checkout_root, db_path, worktree)? {
            return Ok(RefreshSummary::default());
        }
        let mut rw = Database::open_rw(db_path)?;
        Ok(run_worktree_refresh(&mut rw, checkout_root, worktree)?)
    }

    /// Freshness guard for the active repository root and configured overrides.
    pub fn ensure_fresh(&self, root: &Path) -> Result<RefreshSummary, Error> {
        if !self.is_standalone() {
            migrate::ensure_rebyte_db_migrated(root)?;
            migrate::ensure_trace_db_migrated(root)?;
        }
        let db_path = self.db_path_for(root);
        let worktree = self.worktree_for(root);
        self.ensure_fresh_at(root, &db_path, &worktree)
    }

    /// Runs the freshness guard and returns a read-only connection to `db_path`, reusing the
    /// initial read-only connection when clean (1 SQLite open instead of 2).
    pub fn open_ro_fresh_at(
        &self,
        checkout_root: &Path,
        db_path: &Path,
        worktree: &str,
    ) -> Result<Database, Error> {
        if let QuickRoCheck::Clean(ro) = try_ro_fresh(checkout_root, db_path, worktree)? {
            return Ok(ro);
        }

        if let Some(writer) = self.writer_for(db_path) {
            let root_owned = checkout_root.to_path_buf();
            let wt_owned = worktree.to_string();
            writer.write(move |rw| run_worktree_refresh(rw, &root_owned, &wt_owned))?;
            return Ok(Database::open_ro(db_path)?);
        }

        if self.ipc_freshness_enabled() {
            let default_db = workspace::rebyte_db_path_for(checkout_root);
            if canonical_lock_key(db_path) == canonical_lock_key(&default_db) {
                crate::daemon_ipc::client::cache_refresh_blocking(checkout_root, worktree)?;
                return Ok(Database::open_ro(db_path)?);
            }
        }

        let lock = self.standalone_lock_for(db_path);
        let guard = lock.lock().unwrap_or_else(|err| err.into_inner());
        if let QuickRoCheck::Clean(ro) = try_ro_fresh(checkout_root, db_path, worktree)? {
            drop(guard);
            return Ok(ro);
        }
        {
            let mut rw = Database::open_rw(db_path)?;
            run_worktree_refresh(&mut rw, checkout_root, worktree)?;
        }
        drop(guard);
        Ok(Database::open_ro(db_path)?)
    }

    /// Runs the freshness guard and opens `rebyte.db` strictly read-only alongside its worktree name.
    pub fn open_ro_fresh(&self, root: &Path) -> Result<(Database, String), Error> {
        if !self.is_standalone() {
            migrate::ensure_rebyte_db_migrated(root)?;
            migrate::ensure_trace_db_migrated(root)?;
        }
        let db_path = self.db_path_for(root);
        let worktree = self.worktree_for(root);
        let db = self.open_ro_fresh_at(root, &db_path, &worktree)?;
        Ok((db, worktree))
    }
}
