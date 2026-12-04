//! Lightweight [`CoreContext`] bundling a cached [`Workspace`] and [`DbContext`] for ECS systems.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rebyte_storage::Database;

use crate::db_access::RefreshSummary;

use crate::Error;
use crate::resources::config::{self, EnvConfig};
use crate::resources::db_access::DbContext;
use crate::resources::project::{self, ProjectConfig};
use crate::resources::workspace::Workspace;

/// Lightweight runtime resource bundle pairing cached [`Workspace`], [`DbContext`], [`ProjectConfig`], and [`EnvConfig`].
#[derive(Clone)]
pub struct CoreContext {
    workspace: Workspace,
    db: DbContext,
    project: Arc<ProjectConfig>,
    env: Arc<EnvConfig>,
}

impl CoreContext {
    /// Discovers the active [`Workspace`] and binds it to the process-wide [`DbContext`].
    pub fn discover() -> Result<Self, Error> {
        let workspace = Workspace::discover()?;
        let project = project::load_for(workspace.root())?;
        Ok(Self {
            workspace,
            db: DbContext::global(),
            project,
            env: Arc::new(config::env()),
        })
    }

    /// Constructs a [`CoreContext`] for an explicit checkout root with the process-wide [`DbContext`].
    pub fn for_root(root: impl Into<PathBuf>) -> Self {
        let workspace = Workspace::for_root(root);
        let project = project::load_for_or_default(workspace.root());
        Self {
            workspace,
            db: DbContext::global(),
            project,
            env: Arc::new(config::env()),
        }
    }

    /// Constructs a [`CoreContext`] from an explicit [`Workspace`] and [`DbContext`].
    pub fn with(workspace: Workspace, db: DbContext) -> Self {
        let project = project::load_for_or_default(workspace.root());
        Self {
            workspace,
            db,
            project,
            env: Arc::new(config::env()),
        }
    }

    /// Returns the cached [`Workspace`] handle.
    pub fn workspace(&self) -> &Workspace {
        &self.workspace
    }

    /// Returns the bound [`DbContext`] handle.
    pub fn db(&self) -> &DbContext {
        &self.db
    }

    /// Returns the loaded [`ProjectConfig`] manifest for this checkout.
    pub fn project(&self) -> &ProjectConfig {
        &self.project
    }

    /// Returns the captured process [`EnvConfig`] snapshot.
    pub fn env(&self) -> &EnvConfig {
        &self.env
    }

    /// Returns the canonical checkout root directory.
    pub fn root(&self) -> &Path {
        self.workspace.root()
    }

    /// Returns the active worktree session name (respecting job context and DB overrides).
    pub fn worktree(&self) -> String {
        self.db.worktree_for(self.workspace.root())
    }

    /// Returns the active `rebyte.db` path (respecting `--db <PATH>` overrides).
    pub fn db_path(&self) -> PathBuf {
        self.db.db_path_for(self.workspace.root())
    }

    /// Runs the freshness guard and returns a read-only `rebyte.db` connection.
    pub fn open_ro_fresh(&self) -> Result<Database, Error> {
        let db_path = self.db_path();
        let worktree = self.worktree();
        self.db
            .open_ro_fresh_at(self.workspace.root(), &db_path, &worktree)
    }

    /// Runs the read-only freshness guard for this checkout and returns any import summary.
    pub fn ensure_fresh(&self) -> Result<RefreshSummary, Error> {
        self.db.ensure_fresh(self.workspace.root())
    }

    /// Executes a serialized write closure against this checkout's `rebyte.db` and active worktree.
    pub fn write_db<T, F>(&self, f: F) -> Result<T, Error>
    where
        T: Send + 'static,
        F: FnOnce(&mut Database, &str) -> rebyte_storage::Result<T> + Send + 'static,
    {
        self.db.write_db(self.workspace.root(), f)
    }

    /// Opens read-only standalone access to this checkout's Ghidra export database.
    pub fn open_ghidra_ro(&self) -> Result<Database, Error> {
        self.db.open_ghidra_ro(self.workspace.root())
    }
}
