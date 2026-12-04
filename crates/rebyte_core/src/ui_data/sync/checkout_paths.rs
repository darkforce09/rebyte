//! Repository and `.rebyte/` checkout paths for UI data, resolved through `workspace`.

use std::path::{Path, PathBuf};

use crate::{db_access, workspace};

/// Resolved checkout, database, and `.rebyte/` paths for a UI or watch session.
#[derive(Clone, Debug)]
pub struct CheckoutPaths {
    /// The checkout given with `--repo` (machine-local state lives here).
    pub repo: PathBuf,
    /// Shared `<main>/.rebyte/` directory.
    pub rebyte_dir: PathBuf,
    /// Active `rebyte.db` SQLite database path.
    pub rebyte_db: PathBuf,
    /// Checkout of the selected worktree session (header checks and cache refreshes run here).
    pub checkout_root: PathBuf,
    /// Worktree session name (`"main"` or `.worktrees/<name>`).
    pub checkout_name: String,
    /// Per-function trial workspace folder (`<main>/.rebyte/trials/`).
    pub trials: PathBuf,
}

/// Resolves checkout paths for `repo` using its checkout and worktree session.
pub fn resolve(repo: &Path) -> CheckoutPaths {
    resolve_for_worktree(repo, None)
}

/// Resolves UI-data checkout paths for `repo`, optionally pinned to an explicit `worktree` session.
pub fn resolve_for_worktree(repo: &Path, worktree_override: Option<&str>) -> CheckoutPaths {
    let repo = repo.to_path_buf();
    let main = workspace::main_checkout(&repo);
    let rebyte_dir = workspace::rebyte_dir_for(&repo);
    let rebyte_db = db_access::db_path_for(&repo);

    let (checkout_root, checkout_name) = if let Some(wt) = worktree_override {
        let resolved_checkout =
            workspace::resolve_worktree_checkout(&main, wt).unwrap_or_else(|_| repo.clone());
        (resolved_checkout, wt.to_string())
    } else {
        (repo.clone(), db_access::worktree_for(&repo))
    };

    let trials = workspace::trials_for(&repo);
    CheckoutPaths {
        rebyte_db,
        trials,
        rebyte_dir,
        repo,
        checkout_root,
        checkout_name,
    }
}
