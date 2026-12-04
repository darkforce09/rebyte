//! Persistent read-only SQLite synchronization (`IndexSync`) gated by `PRAGMA data_version`
//! and `meta.units_revision`, rebuilding `UnitIndex` and `CallIndex` independently.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::checkout_paths;
use crate::ui_data::index::{CallIndex, CallRow, UiIndex, UnitIndex};
use crate::{Error, db_access, workspace};

/// Summary of changes observed during one [`IndexSync`] refresh.
#[derive(Clone, Debug)]
pub struct SyncReport {
    pub changed_units: usize,
    pub new_calls: usize,
    pub total_unit_files: usize,
    pub at_unix: i64,
}

/// Persistent read-only index refresher backed by `rebyte.db`.
///
/// Reuses a single read-only SQLite connection across refreshes, short-circuiting immediately via
/// `PRAGMA data_version` when no writer committed, and versioning `Arc<UnitIndex>` independently
/// from `Arc<CallIndex>` via `meta.units_revision` and `calls.max_id()`.
pub struct IndexSync {
    ro_db: Option<(PathBuf, rebyte_storage::Database)>,
    last_data_version: Option<i64>,
    last_units_revision: Option<u64>,
    last_worktree: String,
    last_call_id: i64,
    calls_buf: Vec<CallRow>,
    units_index: Option<Arc<UnitIndex>>,
    calls_index: Option<Arc<CallIndex>>,
    total_unit_files: usize,
}

impl IndexSync {
    /// Creates an empty [`IndexSync`] ready for its first refresh.
    pub fn new() -> Self {
        Self {
            ro_db: None,
            last_data_version: None,
            last_units_revision: None,
            last_worktree: String::new(),
            last_call_id: 0,
            calls_buf: Vec::new(),
            units_index: None,
            calls_index: None,
            total_unit_files: 0,
        }
    }

    /// Brings the index up to date for the default checkout worktree.
    pub fn sync_once(&mut self, repo: &Path) -> Result<(SyncReport, UiIndex), Error> {
        self.sync_with_worktree(repo, None, true)
    }

    /// Brings the index up to date for the default checkout worktree, optionally skipping disk
    /// Log-cache freshness checks after initial load.
    pub fn sync_with(
        &mut self,
        repo: &Path,
        scan_units: bool,
    ) -> Result<(SyncReport, UiIndex), Error> {
        self.sync_with_worktree(repo, None, scan_units)
    }

    /// Brings the index up to date for an optional explicit `worktree_override`.
    pub fn sync_with_worktree(
        &mut self,
        repo: &Path,
        worktree_override: Option<&str>,
        scan_units: bool,
    ) -> Result<(SyncReport, UiIndex), Error> {
        let layout = checkout_paths::resolve_for_worktree(repo, worktree_override);
        if !db_access::is_standalone() {
            db_access::ensure_rebyte_db_migrated(&layout.checkout_root)?;
        }
        if scan_units || self.units_index.is_none() {
            db_access::ensure_fresh_at(
                &layout.checkout_root,
                &layout.rebyte_db,
                &layout.checkout_name,
            )?;
        }

        if !layout.rebyte_db.is_file() {
            return Ok(self.empty_snapshot(&layout.checkout_name));
        }

        let path_changed = self
            .ro_db
            .as_ref()
            .is_none_or(|(cached_path, _)| *cached_path != layout.rebyte_db);
        if path_changed {
            let db = rebyte_storage::Database::open_ro(&layout.rebyte_db)?;
            if self.ro_db.is_some() {
                self.last_data_version = None;
                self.last_units_revision = None;
                self.last_worktree.clear();
                self.last_call_id = 0;
                self.calls_buf.clear();
                self.units_index = None;
                self.calls_index = None;
                self.total_unit_files = 0;
            }
            self.ro_db = Some((layout.rebyte_db.clone(), db));
        }

        let Some((_, db)) = self.ro_db.as_ref() else {
            return Err(Error::Message(format!(
                "read-only database handle unavailable for {}",
                layout.rebyte_db.display()
            )));
        };

        let data_version = db.data_version()?;
        if self.last_data_version == Some(data_version)
            && self.last_worktree == layout.checkout_name
            && let (Some(units), Some(calls)) = (&self.units_index, &self.calls_index)
        {
            return Ok((
                SyncReport {
                    changed_units: 0,
                    new_calls: 0,
                    total_unit_files: self.total_unit_files,
                    at_unix: db_access::unix_now(),
                },
                UiIndex {
                    units: Arc::clone(units),
                    calls: Arc::clone(calls),
                },
            ));
        }

        // Units/functions/skipped_addrs all bump `meta.units_revision` on every mutation.
        let units_rev = db.meta().units_revision()?;
        let need_units = self.units_index.is_none()
            || self.last_worktree != layout.checkout_name
            || self.last_units_revision != Some(units_rev);
        let loaded_units = if need_units {
            let ui_rows = db.units().load_ui_index_rows(&layout.checkout_name)?;
            let claims = db.claims().list(&layout.checkout_name)?;
            let include_root = workspace::engine_include_dir(&layout.checkout_root);
            Some(Arc::new(UnitIndex::from_storage_with_claims(
                &ui_rows,
                &include_root,
                claims,
            )))
        } else {
            None
        };

        let max_id = db.calls().max_id()?;
        let (calls_reset, fetched_calls) = if max_id < self.last_call_id {
            (true, Some(db.calls().list_after_id(0)?))
        } else if max_id > self.last_call_id || self.calls_index.is_none() {
            (false, Some(db.calls().list_after_id(self.last_call_id)?))
        } else {
            (false, None)
        };

        let (units, changed_units) = if let Some(next_units) = loaded_units {
            let changed = match self.units_index.as_ref() {
                Some(prev) if self.last_worktree == layout.checkout_name => {
                    next_units.diff_file_count(prev)
                }
                _ => next_units.unit_file_count() as usize,
            };
            self.total_unit_files = next_units.unit_file_count() as usize;
            self.units_index = Some(Arc::clone(&next_units));
            self.last_units_revision = Some(units_rev);
            self.last_worktree = layout.checkout_name.clone();
            (next_units, changed)
        } else if let Some(existing) = self.units_index.as_ref() {
            (Arc::clone(existing), 0)
        } else {
            let empty = Arc::new(UnitIndex::default());
            self.units_index = Some(Arc::clone(&empty));
            (empty, 0)
        };

        let (calls, new_calls) = if let Some(records) = fetched_calls {
            if calls_reset {
                self.calls_buf.clear();
                self.last_call_id = 0;
            }
            let count = records.len();
            if let Some(last_id) = records.last().and_then(|r| r.id) {
                self.last_call_id = last_id;
            }
            self.calls_buf
                .extend(records.into_iter().map(CallRow::from));
            let rebuilt = match self.calls_index.as_ref() {
                Some(existing) if count == 0 && !calls_reset => Arc::clone(existing),
                _ => {
                    let next = Arc::new(CallIndex::from_calls(self.calls_buf.clone()));
                    self.calls_index = Some(Arc::clone(&next));
                    next
                }
            };
            (rebuilt, count)
        } else if let Some(existing) = self.calls_index.as_ref() {
            (Arc::clone(existing), 0)
        } else {
            let empty = Arc::new(CallIndex::default());
            self.calls_index = Some(Arc::clone(&empty));
            (empty, 0)
        };

        self.last_data_version = Some(data_version);

        Ok((
            SyncReport {
                changed_units,
                new_calls,
                total_unit_files: self.total_unit_files,
                at_unix: db_access::unix_now(),
            },
            UiIndex { units, calls },
        ))
    }

    fn empty_snapshot(&mut self, worktree: &str) -> (SyncReport, UiIndex) {
        let changed_units = self
            .units_index
            .as_ref()
            .map_or(0, |u| u.unit_file_count() as usize);
        let had_calls = !self.calls_buf.is_empty();
        self.ro_db = None;
        self.last_data_version = None;
        self.last_units_revision = None;
        self.last_worktree = worktree.to_string();
        self.last_call_id = 0;
        self.calls_buf.clear();
        self.total_unit_files = 0;
        let units = match self.units_index.as_ref() {
            Some(existing) if changed_units == 0 => Arc::clone(existing),
            _ => {
                let empty = Arc::new(UnitIndex::default());
                self.units_index = Some(Arc::clone(&empty));
                empty
            }
        };
        let calls = match self.calls_index.as_ref() {
            Some(existing) if !had_calls => Arc::clone(existing),
            _ => {
                let empty = Arc::new(CallIndex::default());
                self.calls_index = Some(Arc::clone(&empty));
                empty
            }
        };
        (
            SyncReport {
                changed_units,
                new_calls: 0,
                total_unit_files: 0,
                at_unix: db_access::unix_now(),
            },
            UiIndex { units, calls },
        )
    }
}

impl Default for IndexSync {
    fn default() -> Self {
        Self::new()
    }
}
