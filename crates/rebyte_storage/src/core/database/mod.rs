//! SQLite connection wrapper, split-DB paths/migration, metadata accessors, worktree registry,
//! and single-writer thread.

mod analysis_migration;
mod cache_state;
pub(crate) mod db;
pub(crate) mod meta;
mod migration;
mod paths;
mod trace_attach;
pub(crate) mod worktrees;
pub(crate) mod writer;

pub use analysis_migration::migrate_ghidra_to_analysis;
pub use cache_state::{CacheState, CachedSourceHash, FileStat};
pub use db::Database;
pub use meta::{DEFAULT_APP_IDLE_TIMEOUT_SECS, Meta};
pub use migration::{SplitMigrationReport, migrate_legacy_to_split};
pub use paths::{cache_db_path_for_state, snapshot_sqlite_file, telemetry_db_path_for_state};
pub use worktrees::{WorktreeRecord, Worktrees};
pub use writer::WriterHandle;
