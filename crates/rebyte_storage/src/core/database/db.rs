//! Direct SQLite connection wrapper (`Database`) managing the split runtime databases
//! (`state.db` as `main`, `telemetry.db` as `telemetry`, `cache.db` as `cache`), optional
//! read-only `analysis.db` (`ghidra` schema), RAII savepoint-nested transactions, and scoped
//! per-table handles.

use std::cell::Cell;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, params};

use super::paths::{
    build_readonly_sqlite_uri, cache_db_path_for_state, plain_sqlite_path,
    telemetry_db_path_for_state,
};
use crate::core::schema;
use crate::error::{Error, Result, io_err};

const STMT_CACHE_CAPACITY: usize = 128;

const RW_PRAGMAS: &str = "\
PRAGMA busy_timeout = 5000;
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
PRAGMA temp_store = MEMORY;
PRAGMA cache_size = -32000;
";

const ATTACHED_RW_PRAGMAS: &str = "\
PRAGMA telemetry.journal_mode = WAL;
PRAGMA telemetry.synchronous = NORMAL;
PRAGMA cache.journal_mode = WAL;
PRAGMA cache.synchronous = NORMAL;
";

const RO_PRAGMAS: &str = "\
PRAGMA busy_timeout = 5000;
PRAGMA query_only = ON;
PRAGMA temp_store = MEMORY;
PRAGMA cache_size = -32000;
PRAGMA mmap_size = 268435456;
";

const GHIDRA_RO_PRAGMAS: &str = "\
PRAGMA busy_timeout = 5000;
PRAGMA temp_store = MEMORY;
PRAGMA cache_size = -32000;
PRAGMA mmap_size = 268435456;
";

/// Panic-safe RAII guard managing top-level `BEGIN IMMEDIATE` transactions and nested
/// `SAVEPOINT` scopes via `Database::tx_depth`.
struct TxGuard<D: Deref<Target = Database>> {
    db: D,
    depth: u32,
    committed: bool,
}

impl<D: Deref<Target = Database>> TxGuard<D> {
    fn begin(db: D) -> Result<Self> {
        let depth = db.tx_depth.get();
        let next_depth = depth
            .checked_add(1)
            .ok_or_else(|| Error::InvalidArgument("transaction nesting depth overflow".into()))?;
        if depth == 0 {
            db.conn.execute_batch("BEGIN IMMEDIATE;")?;
        } else {
            db.conn
                .execute_batch(&format!("SAVEPOINT rebyte_sp_{depth};"))?;
        }
        db.tx_depth.set(next_depth);
        Ok(Self {
            db,
            depth,
            committed: false,
        })
    }

    fn db(&self) -> &Database {
        &self.db
    }

    fn commit(mut self) -> Result<()> {
        let depth = self.depth;
        if depth == 0 {
            self.db.conn.execute_batch("COMMIT;")?;
        } else {
            self.db
                .conn
                .execute_batch(&format!("RELEASE SAVEPOINT rebyte_sp_{depth};"))?;
        }
        self.committed = true;
        self.db.tx_depth.set(depth);
        Ok(())
    }
}

impl<D: DerefMut<Target = Database>> TxGuard<D> {
    fn db_mut(&mut self) -> &mut Database {
        &mut self.db
    }
}

impl<D: Deref<Target = Database>> Drop for TxGuard<D> {
    fn drop(&mut self) {
        if !self.committed {
            let depth = self.depth;
            if depth == 0 {
                let _ = self.db.conn.execute_batch("ROLLBACK;");
            } else {
                let _ = self.db.conn.execute_batch(&format!(
                    "ROLLBACK TO SAVEPOINT rebyte_sp_{depth}; RELEASE SAVEPOINT rebyte_sp_{depth};"
                ));
            }
            self.db.tx_depth.set(depth);
        }
    }
}

/// Direct handle to `<main>/.rebyte/db/state.db` with `telemetry.db` (`telemetry`), `cache.db`
/// (`cache`), and optional read-only `analysis.db` (`ghidra`) attached.
pub struct Database {
    pub(crate) conn: Connection,
    pub(crate) path: Option<PathBuf>,
    read_only: bool,
    tx_depth: Cell<u32>,
}

impl Database {
    /// Opens or creates `state.db` plus its sibling `telemetry.db` and `cache.db` in WAL
    /// read-write mode (`busy_timeout = 5000`, `foreign_keys = ON`) and initializes/verifies
    /// all three schemas.
    pub fn open_rw(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| io_err(parent, e))?;
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_URI;
        let mut conn = Connection::open_with_flags(path, flags)?;
        conn.set_prepared_statement_cache_capacity(STMT_CACHE_CAPACITY);
        conn.execute_batch(RW_PRAGMAS)?;
        let telemetry_path = telemetry_db_path_for_state(path);
        let cache_path = cache_db_path_for_state(path);
        conn.execute(
            "ATTACH DATABASE ?1 AS telemetry",
            params![plain_sqlite_path(&telemetry_path)],
        )?;
        conn.execute(
            "ATTACH DATABASE ?1 AS cache",
            params![plain_sqlite_path(&cache_path)],
        )?;
        conn.execute_batch(ATTACHED_RW_PRAGMAS)?;
        schema::ensure_schema(&mut conn, Some(path))?;
        Ok(Self {
            conn,
            path: Some(path.to_path_buf()),
            read_only: false,
            tx_depth: Cell::new(0),
        })
    }

    /// Opens an existing `state.db` and its sibling `telemetry.db` and `cache.db` strictly
    /// read-only (`SQLITE_OPEN_READ_ONLY` + `PRAGMA query_only = ON`).
    ///
    /// Returns [`Error::Io`] (`NotFound`) when any required sibling file is absent so callers
    /// (such as freshness guards after a `cache.db` wipe) can rebuild cleanly via [`Self::open_rw`].
    pub fn open_ro(path: &Path) -> Result<Self> {
        let telemetry_path = telemetry_db_path_for_state(path);
        let cache_path = cache_db_path_for_state(path);
        for sibling in [&telemetry_path, &cache_path] {
            if !sibling.is_file() {
                return Err(Error::Io {
                    path: sibling.to_path_buf(),
                    source: std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "split database sibling does not exist",
                    ),
                });
            }
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_URI;
        let conn = Connection::open_with_flags(path, flags)?;
        conn.set_prepared_statement_cache_capacity(STMT_CACHE_CAPACITY);
        conn.execute_batch(RO_PRAGMAS)?;
        conn.execute(
            "ATTACH DATABASE ?1 AS telemetry",
            params![build_readonly_sqlite_uri(&telemetry_path)?],
        )?;
        conn.execute(
            "ATTACH DATABASE ?1 AS cache",
            params![build_readonly_sqlite_uri(&cache_path)?],
        )?;
        Ok(Self {
            conn,
            path: Some(path.to_path_buf()),
            read_only: true,
            tx_depth: Cell::new(0),
        })
    }

    /// Opens an in-memory split database (`main`, `telemetry`, `cache` all `:memory:`) with full
    /// schemas initialized (for tests and ephemeral tools).
    pub fn open_in_memory() -> Result<Self> {
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_URI;
        let mut conn = Connection::open_with_flags(":memory:", flags)?;
        conn.set_prepared_statement_cache_capacity(STMT_CACHE_CAPACITY);
        conn.execute_batch(RW_PRAGMAS)?;
        conn.execute_batch(
            "ATTACH DATABASE ':memory:' AS telemetry;
             ATTACH DATABASE ':memory:' AS cache;",
        )?;
        schema::ensure_schema(&mut conn, None)?;
        Ok(Self {
            conn,
            path: None,
            read_only: false,
            tx_depth: Cell::new(0),
        })
    }

    /// Opens an isolated read-only in-memory handle with `<ghidra_db_path>` attached strictly
    /// read-only as schema `ghidra`, without initializing the runtime state schemas.
    pub fn open_ghidra_ro(ghidra_db_path: &Path) -> Result<Self> {
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_URI;
        let conn = Connection::open_with_flags(":memory:", flags)?;
        conn.set_prepared_statement_cache_capacity(STMT_CACHE_CAPACITY);
        conn.execute_batch(GHIDRA_RO_PRAGMAS)?;
        let mut db = Self {
            conn,
            path: None,
            read_only: false,
            tx_depth: Cell::new(0),
        };
        db.attach_ghidra(ghidra_db_path)?;
        db.conn.execute_batch("PRAGMA query_only = ON;")?;
        db.read_only = true;
        Ok(db)
    }

    /// Returns the filesystem path of `state.db`, if file-backed.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Returns `true` if opened read-only via [`Self::open_ro`] or [`Self::open_ghidra_ro`].
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Attaches the read-only analysis database (`analysis.db` or legacy `ghidra.db`) strictly
    /// read-only as schema `ghidra`: `ATTACH DATABASE 'file:<path>?mode=ro' AS ghidra;`.
    pub fn attach_ghidra(&self, ghidra_db_path: &Path) -> Result<()> {
        if !ghidra_db_path.is_file() {
            return Err(Error::Io {
                path: ghidra_db_path.to_path_buf(),
                source: std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "analysis.db does not exist",
                ),
            });
        }
        let uri = build_readonly_sqlite_uri(ghidra_db_path)?;
        self.conn
            .execute("ATTACH DATABASE ?1 AS ghidra", params![uri])?;
        Ok(())
    }

    /// Detaches the `ghidra` schema if attached.
    pub fn detach_ghidra(&self) -> Result<()> {
        self.conn.execute("DETACH DATABASE ghidra", [])?;
        Ok(())
    }

    /// Returns `true` when `schema_name` is attached to this connection.
    pub(crate) fn has_schema(&self, schema_name: &str) -> Result<bool> {
        let found: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM pragma_database_list WHERE name = ?1",
            params![schema_name],
            |r| r.get(0),
        )?;
        Ok(found > 0)
    }

    /// Returns a composite `PRAGMA data_version` across `main`, `telemetry`, and `cache` so
    /// read-only watchers notice writes committed to any of the split database files.
    pub fn data_version(&self) -> Result<i64> {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |v: i64| {
            h ^= v as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        let main_v: i64 = self
            .conn
            .query_row("PRAGMA main.data_version;", [], |r| r.get(0))?;
        mix(main_v);
        if self.has_schema("telemetry")? {
            let telem_v: i64 = self
                .conn
                .query_row("PRAGMA telemetry.data_version;", [], |r| r.get(0))?;
            mix(telem_v);
        }
        if self.has_schema("cache")? {
            let cache_v: i64 = self
                .conn
                .query_row("PRAGMA cache.data_version;", [], |r| r.get(0))?;
            mix(cache_v);
        }
        Ok(h as i64)
    }

    /// Runs `PRAGMA optimize` to refresh query-planner statistics for long-lived connections.
    pub fn optimize(&self) -> Result<()> {
        self.conn.execute_batch("PRAGMA optimize;")?;
        Ok(())
    }

    /// Attempts `PRAGMA wal_checkpoint(TRUNCATE)` on `main`, `telemetry`, and `cache` and returns
    /// `Ok(true)` when every attached schema reports `busy == 0`.
    pub fn try_checkpoint_truncate(&self) -> Result<bool> {
        let mut clean = true;
        let busy_main: i64 =
            self.conn
                .query_row("PRAGMA main.wal_checkpoint(TRUNCATE)", [], |r| r.get(0))?;
        clean &= busy_main == 0;
        if self.has_schema("telemetry")? {
            let busy_telem: i64 =
                self.conn
                    .query_row("PRAGMA telemetry.wal_checkpoint(TRUNCATE)", [], |r| {
                        r.get(0)
                    })?;
            clean &= busy_telem == 0;
        }
        if self.has_schema("cache")? {
            let busy_cache: i64 =
                self.conn
                    .query_row("PRAGMA cache.wal_checkpoint(TRUNCATE)", [], |r| r.get(0))?;
            clean &= busy_cache == 0;
        }
        Ok(clean)
    }

    /// Runs `PRAGMA wal_checkpoint(TRUNCATE)` across all split schemas (used on graceful shutdown).
    pub fn checkpoint_truncate(&self) -> Result<()> {
        let _ = self.try_checkpoint_truncate()?;
        Ok(())
    }

    /// Runs a fallible closure inside a panic-safe `IMMEDIATE` transaction (or nested `SAVEPOINT`
    /// when already inside a transaction on this connection).
    pub fn with_transaction<T, F>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&Self) -> Result<T>,
    {
        let guard = TxGuard::begin(self)?;
        let value = f(guard.db())?;
        guard.commit()?;
        Ok(value)
    }

    /// Runs a fallible closure requiring `&mut Self` inside a panic-safe `IMMEDIATE` transaction
    /// (or nested `SAVEPOINT` when already inside a transaction on this connection).
    pub fn with_transaction_mut<T, F>(&mut self, f: F) -> Result<T>
    where
        F: FnOnce(&mut Self) -> Result<T>,
    {
        let mut guard = TxGuard::begin(self)?;
        let value = f(guard.db_mut())?;
        guard.commit()?;
        Ok(value)
    }

    /// Returns a scoped handle for `meta` key/value operations (`state.db`).
    pub fn meta(&self) -> crate::core::Meta<'_> {
        crate::core::Meta::new(self)
    }

    /// Returns a scoped handle for registered `worktrees` operations (`state.db` + `cache.db`).
    pub fn worktrees(&self) -> crate::core::Worktrees<'_> {
        crate::core::Worktrees::new(self)
    }

    /// Returns a scoped handle for log cache stamps and remembered source hashes (`cache.db`).
    pub fn cache_state(&self) -> crate::core::CacheState<'_> {
        crate::core::CacheState::new(self)
    }

    /// Returns a scoped handle for `units` and `functions` operations (`cache.db`).
    pub fn units(&self) -> crate::components::Units<'_> {
        crate::components::Units::new(self)
    }

    /// Returns a scoped handle for verification `verdicts` cache operations (`cache.db`).
    pub fn verdicts(&self) -> crate::components::Verdicts<'_> {
        crate::components::Verdicts::new(self)
    }

    /// Returns a scoped handle for permanent LLM `calls` ledger operations (`telemetry.db`).
    pub fn calls(&self) -> crate::components::Calls<'_> {
        crate::components::Calls::new(self)
    }

    /// Returns a scoped handle for call texts stored in `telemetry.db`.
    pub fn traces(&self) -> crate::components::Traces<'_> {
        crate::components::Traces::new(self)
    }

    /// Returns a scoped handle for `claims` operations (`cache.db`).
    pub fn claims(&self) -> crate::components::Claims<'_> {
        crate::components::Claims::new(self)
    }

    /// Returns a scoped handle for signed `waivers` operations (`cache.db`).
    pub fn waivers(&self) -> crate::components::Waivers<'_> {
        crate::components::Waivers::new(self)
    }

    /// Returns a scoped handle for permanent `jobs` ledger operations (`telemetry.db`).
    pub fn jobs(&self) -> crate::components::Jobs<'_> {
        crate::components::Jobs::new(self)
    }

    /// Returns a scoped handle for semantic `embeddings` operations (`cache.db`).
    pub fn embeddings(&self) -> crate::components::Embeddings<'_> {
        crate::components::Embeddings::new(self)
    }

    /// Returns a scoped handle for extracted `corpus_features` cache operations (`cache.db`).
    pub fn corpus_features(&self) -> crate::components::CorpusFeatures<'_> {
        crate::components::CorpusFeatures::new(self)
    }

    /// Returns a scoped handle for `skipped_addrs` cache operations (`cache.db`).
    pub fn skipped_addrs(&self) -> crate::components::SkippedAddrs<'_> {
        crate::components::SkippedAddrs::new(self)
    }

    /// Returns a scoped handle for `undname` demangled-symbol cache operations (`cache.db`).
    pub fn undname(&self) -> crate::components::Undname<'_> {
        crate::components::Undname::new(self)
    }

    /// Returns a scoped handle for `gemini_quota` exhaustion cache operations (`cache.db`).
    pub fn gemini_quota(&self) -> crate::components::GeminiQuota<'_> {
        crate::components::GeminiQuota::new(self)
    }

    /// Returns a scoped handle for strictly ephemeral `work_queue` scheduling rows (`cache.db`).
    pub fn work_queue(&self) -> crate::components::WorkQueue<'_> {
        crate::components::WorkQueue::new(self)
    }

    /// Returns a scoped handle for verified `canonical_signatures` (`cache.db`).
    pub fn canonical_signatures(&self) -> crate::components::CanonicalSignatures<'_> {
        crate::components::CanonicalSignatures::new(self)
    }

    /// Returns a scoped handle for the `c2_*` compiler-trace cache tables (`cache.db`).
    pub fn c2_cache(&self) -> crate::components::C2Cache<'_> {
        crate::components::C2Cache::new(self)
    }

    /// Returns a scoped handle for `kuna_cache` PE64 decompilation rows (`cache.db`).
    pub fn kuna_cache(&self) -> crate::components::KunaCache<'_> {
        crate::components::KunaCache::new(self)
    }

    /// Returns a scoped handle for strictly ephemeral mined `compiler_insights` (`cache.db`).
    pub fn compiler_insights(&self) -> crate::components::CompilerInsights<'_> {
        crate::components::CompilerInsights::new(self)
    }

    /// Returns a scoped handle for portable cross-OS `.obj` / verdict cache entries (`cache.db`).
    pub fn obj_cache(&self) -> crate::components::ObjCacheIndex<'_> {
        crate::components::ObjCacheIndex::new(self)
    }

    /// Returns a scoped handle for the signed operation log and derived `log_*` state (`state.db`).
    pub fn oplog(&self) -> crate::oplog::OpLog<'_> {
        crate::oplog::OpLog::new(self)
    }

    /// Returns a scoped handle for read-only queries against attached `ghidra.*` tables (`analysis.db`).
    pub fn ghidra(&self) -> crate::ghidra_db::Ghidra<'_> {
        crate::ghidra_db::Ghidra::new(self)
    }
}
