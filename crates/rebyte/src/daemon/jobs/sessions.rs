//! Worktree session registration and read-only listing in `rebyte.db`.

use std::path::PathBuf;

use rebyte_core::db_access as store;
use rebyte_core::workspace::resolve_worktree_checkout;
use rebyte_storage::WorktreeRecord;

use super::JobManager;
use super::git_head::read_git_head_summary;
use crate::Error;

impl JobManager {
    /// Registers a worktree session in `rebyte.db` after validating checkout resolution.
    pub fn register_session(&self, worktree: &str) -> Result<PathBuf, Error> {
        let checkout = resolve_worktree_checkout(&self.main_checkout, worktree)?;
        let wt = worktree.to_string();
        let checkout_str = checkout.to_string_lossy().into_owned();
        let (branch, git_head) = read_git_head_summary(&checkout);
        let now = store::unix_now();
        self.writer.write(move |db| {
            db.worktrees().upsert(&WorktreeRecord {
                worktree: wt,
                checkout_path: checkout_str,
                branch,
                git_head,
                registered_at: now,
                last_seen_at: now,
            })
        })?;
        Ok(checkout)
    }

    /// Lists known session worktree names from `rebyte.db` via the read-only connection.
    pub fn list_sessions(&self) -> Vec<String> {
        self.read_db(|db| db.worktrees().list())
            .map(|rows| rows.into_iter().map(|r| r.worktree).collect())
            .unwrap_or_else(|_| vec!["main".to_string()])
    }
}
