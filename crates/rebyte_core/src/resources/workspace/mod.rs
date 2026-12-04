//! Repository root discovery, cached [`Workspace`] metadata, worktree checkout paths,
//! `.rebyte/` paths, tracked `/engine/` paths, pins, file helpers, and contributor owner lookup.

mod checkouts;
mod files;
mod machine_paths;
mod owner;
mod pins;
mod root;
mod tracked_paths;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::Error;

/// Tracked marker file placed at the root of every checkout and linked worktree.
pub const ROOT_MARKER: &str = ".repository_root";

pub use checkouts::{
    is_valid_worktree_segment, main_checkout, resolve_worktree_checkout, worktree_name_for,
};
pub use files::{hex_bytes, plain_form, read_text, resolve_path, sha256_file, unix_lines, which};
pub use machine_paths::{
    LEGACY_WORKSTATION_DIR, REBYTE_DIR, analysis_db_path_for, bin_dir_for, cache,
    cache_db_path_beside, cache_db_path_for, cache_for, call_cwd_dir, call_cwd_dir_for,
    compile_tmp_dir, compile_tmp_dir_for, config_dir_for, config_dir_in, config_path,
    config_path_for, config_path_in, db_dir_for, db_dir_in, executable, executable_for,
    export_db_path, export_db_path_for, ghidra_dir_for, http_tmp_dir, http_tmp_dir_for,
    jdk_dir_for, job_log_path_for, kuna_bin_for, kuna_cache_dir_for, kuna_commit_path_for,
    kuna_dir_for, kuna_specs_dir_for, legacy_workstation_for, logs_dir, logs_dir_for, msvc_dir,
    msvc_dir_for, msvc_download_cache_dir_for, msvc_wine_dir_for, obj_cache_dir, obj_cache_dir_for,
    pch_cache_dir, pch_cache_dir_for, peer_config_path_for, peer_key_path_for, peer_obj_cache_dir,
    peer_obj_cache_dir_for, peer_status_path_for, rebyte_db_path, rebyte_db_path_for, rebyte_dir,
    rebyte_dir_for, run_dir, run_dir_for, selftest_tmp_dir, state_db_path_for,
    telemetry_db_path_beside, telemetry_db_path_for, tmp, tmp_for, tools_dir, tools_dir_for,
    trace_db_path_beside, trace_db_path_for, trial_stem_folder, trials, trials_for, unit_trials_in,
    wine_default_prefix_for, wine_default_prefix_in, wine_dir_for, wine_shards_dir_for,
};
pub use owner::{owner, owner_for, owner_in};
pub use pins::pins_for;
pub use root::{find_root, root};
pub use tracked_paths::{
    documentation_dir, engine_dir, engine_include_dir, engine_shared_header, engine_src_dir,
    resolve_engine_path,
};

#[derive(Debug)]
struct WorkspaceInner {
    checkout_root: PathBuf,
    main_checkout: PathBuf,
    worktree: String,
    rebyte_dir: PathBuf,
    engine_src: PathBuf,
    engine_include: PathBuf,
}

/// Cheaply cloneable, pre-canonicalized handle to a checkout's repository and `.rebyte/` paths.
#[derive(Clone, Debug)]
pub struct Workspace {
    inner: Arc<WorkspaceInner>,
}

impl Workspace {
    /// Discovers the active repository root (respecting any active job context) and caches its paths.
    pub fn discover() -> Result<Self, Error> {
        Ok(Self::for_root(root()?))
    }

    /// Builds a cached [`Workspace`] for an explicit checkout root directory.
    pub fn for_root(root: impl Into<PathBuf>) -> Self {
        let checkout_root = resolve_path(&root.into());
        let main = resolve_path(&main_checkout(&checkout_root));
        let worktree = worktree_name_for(&checkout_root);
        let rebyte_dir = main.join(REBYTE_DIR);
        let engine = checkout_root.join("engine");
        Self {
            inner: Arc::new(WorkspaceInner {
                engine_src: engine.join("src"),
                engine_include: engine.join("include"),
                checkout_root,
                main_checkout: main,
                worktree,
                rebyte_dir,
            }),
        }
    }

    /// Returns the canonical checkout root directory.
    pub fn root(&self) -> &Path {
        &self.inner.checkout_root
    }

    /// Returns the canonical main checkout root directory (shared by linked worktrees).
    pub fn main_checkout(&self) -> &Path {
        &self.inner.main_checkout
    }

    /// Returns the canonical worktree session name (`"main"` or linked worktree name).
    pub fn worktree(&self) -> &str {
        &self.inner.worktree
    }

    /// Returns the shared `.rebyte/` directory under the main checkout.
    pub fn rebyte_dir(&self) -> &Path {
        &self.inner.rebyte_dir
    }

    /// Returns `<checkout_root>/engine/src`.
    pub fn engine_src(&self) -> &Path {
        &self.inner.engine_src
    }

    /// Returns `<checkout_root>/engine/include`.
    pub fn engine_include(&self) -> &Path {
        &self.inner.engine_include
    }

    /// Returns the contributor owner (`REBYTE_OWNER`, or `<main>/.rebyte/config/config.json`).
    pub fn owner(&self) -> String {
        owner::owner_for_rebyte_dir(&self.inner.rebyte_dir)
    }
}
