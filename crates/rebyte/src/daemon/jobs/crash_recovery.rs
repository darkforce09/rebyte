//! Startup crash reconciliation and recording of classes edited before a crash.

use rebyte_core::db_access::log_cache;
use rebyte_core::workspace::resolve_worktree_checkout;

use super::JobManager;
use crate::Error;

impl JobManager {
    /// Runs startup crash reconciliation before accepting IPC clients:
    /// 1. Transitions every `running` job from a dead previous `app_pid` to `paused` with
    ///    `"interrupted by app crash (pid <old>)"` (never auto-requeued).
    /// 2. Records every `dirty_export = 1` class of every worktree as operations, so no
    ///    verdict reached before the crash is lost.
    pub fn reconcile_on_startup(&self) -> Result<(Vec<i64>, usize), Error> {
        let pid = self.app_pid as i64;
        let crashed_ids = self
            .writer
            .write(move |db| db.jobs().reconcile_crashed(pid))?;
        let dirty_worktrees = self
            .writer
            .write(|db| db.units().list_worktrees_with_dirty())?;
        let mut flushed_units = 0usize;
        for wt in dirty_worktrees {
            let checkout = match resolve_worktree_checkout(&self.main_checkout, &wt) {
                Ok(path) => path,
                Err(err) => {
                    eprintln!("rebyte daemon: startup flush skipped worktree `{wt}`: {err}");
                    continue;
                }
            };
            let wt_owned = wt.clone();
            match self
                .writer
                .write(move |db| log_cache::record_dirty_units(db, &wt_owned, &checkout))
            {
                Ok(appended) => {
                    flushed_units += appended;
                }
                Err(err) => {
                    eprintln!("rebyte daemon: startup flush failed for worktree `{wt}`: {err}");
                }
            }
        }
        Ok((crashed_ids, flushed_units))
    }
}
