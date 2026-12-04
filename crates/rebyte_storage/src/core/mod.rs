//! Core SQLite database engine, schema management and hex helpers.

pub(crate) mod database;
pub(crate) mod hex;
pub(crate) mod schema;

pub use database::{
    CacheState, CachedSourceHash, DEFAULT_APP_IDLE_TIMEOUT_SECS, Database, FileStat, Meta,
    SplitMigrationReport, WorktreeRecord, Worktrees, WriterHandle, cache_db_path_for_state,
    migrate_ghidra_to_analysis, migrate_legacy_to_split, snapshot_sqlite_file,
    telemetry_db_path_for_state,
};
pub use hex::{format_hex_addr, parse_hex_u64};
