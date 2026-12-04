//! Scoped handle for the disposable compiler-trace tables: `cache.c2_symbols` (public `c2.pdb`
//! symbols per toolchain), `cache.c2_traces` (raw trace logs by trace key) and `cache.c2_reports`
//! (rendered reports and their serialized models by trace key and probe kind).

use rusqlite::{OptionalExtension, params};

use crate::core::database::Database;
use crate::error::Result;

/// One public symbol of a back-end build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2SymbolRecord {
    /// RVA inside `c2.dll`.
    pub rva: u32,
    /// Size from the section contribution starting at the symbol (0 when unknown).
    pub size: u32,
    /// `func`, `code` or `data`.
    pub kind: String,
    /// Contributing object module.
    pub module: String,
    /// Decorated name.
    pub mangled: String,
}

/// One cached traced compile.
#[derive(Debug, Clone, PartialEq)]
pub struct C2TraceRecord {
    /// Hash of source (with headers), flags, toolchain, function filter and probe kind.
    pub trace_key: String,
    /// Toolchain id the trace ran on.
    pub toolchain: String,
    /// Source path as given.
    pub source: String,
    /// Hash of the source and the headers it includes.
    pub source_hash: String,
    /// Compiler flags.
    pub flags: String,
    /// Function-name filter.
    pub function: String,
    /// Probe or probe set name.
    pub probe_kind: String,
    /// Config the proxy read.
    pub config: String,
    /// Raw trace log.
    pub log: Vec<u8>,
    /// Traced object file.
    pub obj: Vec<u8>,
    /// SHA-256 of the traced object.
    pub obj_sha256: String,
    /// Compile wall time.
    pub seconds: f64,
    /// Unix time of the trace.
    pub updated_at: i64,
}

/// One cached report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2ReportRecord {
    /// Trace key the report was decoded from.
    pub trace_key: String,
    /// Report kind (`sched`, `regs`, …).
    pub probe_kind: String,
    /// Rendered text.
    pub rendered: String,
    /// Serialized report model.
    pub model_json: String,
    /// Unix time of the report.
    pub updated_at: i64,
}

/// Scoped handle for the compiler-trace cache tables.
#[derive(Clone, Copy)]
pub struct C2Cache<'a> {
    db: &'a Database,
}

impl<'a> C2Cache<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Number of symbols stored for `toolchain`.
    pub fn symbol_count(&self, toolchain: &str) -> Result<usize> {
        let n: i64 = self.db.conn.query_row(
            "SELECT COUNT(*) FROM cache.c2_symbols WHERE toolchain = ?1",
            params![toolchain],
            |r| r.get(0),
        )?;
        Ok(n.max(0) as usize)
    }

    /// All symbols of `toolchain`, by RVA.
    pub fn symbols(&self, toolchain: &str) -> Result<Vec<C2SymbolRecord>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT rva, size, kind, module, mangled FROM cache.c2_symbols
             WHERE toolchain = ?1 ORDER BY rva, mangled",
        )?;
        let rows = stmt
            .query_map(params![toolchain], |r| {
                Ok(C2SymbolRecord {
                    rva: r.get::<_, i64>(0)?.clamp(0, i64::from(u32::MAX)) as u32,
                    size: r.get::<_, i64>(1)?.clamp(0, i64::from(u32::MAX)) as u32,
                    kind: r.get(2)?,
                    module: r.get(3)?,
                    mangled: r.get(4)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Replaces every symbol of `toolchain` with `rows`, atomically.
    pub fn replace_symbols(&self, toolchain: &str, rows: &[C2SymbolRecord]) -> Result<usize> {
        self.db.with_transaction(|db| {
            db.conn.execute(
                "DELETE FROM cache.c2_symbols WHERE toolchain = ?1",
                params![toolchain],
            )?;
            let mut stmt = db.conn.prepare_cached(
                "INSERT OR REPLACE INTO cache.c2_symbols (toolchain, rva, size, kind, module, mangled)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for row in rows {
                stmt.execute(params![
                    toolchain,
                    i64::from(row.rva),
                    i64::from(row.size),
                    row.kind,
                    row.module,
                    row.mangled,
                ])?;
            }
            Ok(rows.len())
        })
    }

    /// The cached trace for `trace_key`.
    pub fn trace(&self, trace_key: &str) -> Result<Option<C2TraceRecord>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT trace_key, toolchain, source, source_hash, flags, function, probe_kind,
                    config, log, obj, obj_sha256, seconds, updated_at
             FROM cache.c2_traces WHERE trace_key = ?1",
        )?;
        Ok(stmt
            .query_row(params![trace_key], |r| {
                Ok(C2TraceRecord {
                    trace_key: r.get(0)?,
                    toolchain: r.get(1)?,
                    source: r.get(2)?,
                    source_hash: r.get(3)?,
                    flags: r.get(4)?,
                    function: r.get(5)?,
                    probe_kind: r.get(6)?,
                    config: r.get(7)?,
                    log: r.get(8)?,
                    obj: r.get(9)?,
                    obj_sha256: r.get(10)?,
                    seconds: r.get(11)?,
                    updated_at: r.get(12)?,
                })
            })
            .optional()?)
    }

    /// Stores or replaces one trace.
    pub fn put_trace(&self, row: &C2TraceRecord) -> Result<()> {
        self.db.conn.execute(
            "INSERT OR REPLACE INTO cache.c2_traces (
                trace_key, toolchain, source, source_hash, flags, function, probe_kind,
                config, log, obj, obj_sha256, seconds, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                row.trace_key,
                row.toolchain,
                row.source,
                row.source_hash,
                row.flags,
                row.function,
                row.probe_kind,
                row.config,
                row.log,
                row.obj,
                row.obj_sha256,
                row.seconds,
                row.updated_at,
            ],
        )?;
        Ok(())
    }

    /// The cached report of `probe_kind` for `trace_key`.
    pub fn report(&self, trace_key: &str, probe_kind: &str) -> Result<Option<C2ReportRecord>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT trace_key, probe_kind, rendered, model_json, updated_at
             FROM cache.c2_reports WHERE trace_key = ?1 AND probe_kind = ?2",
        )?;
        Ok(stmt
            .query_row(params![trace_key, probe_kind], |r| {
                Ok(C2ReportRecord {
                    trace_key: r.get(0)?,
                    probe_kind: r.get(1)?,
                    rendered: r.get(2)?,
                    model_json: r.get(3)?,
                    updated_at: r.get(4)?,
                })
            })
            .optional()?)
    }

    /// Stores or replaces one report.
    pub fn put_report(&self, row: &C2ReportRecord) -> Result<()> {
        self.db.conn.execute(
            "INSERT OR REPLACE INTO cache.c2_reports (
                trace_key, probe_kind, rendered, model_json, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                row.trace_key,
                row.probe_kind,
                row.rendered,
                row.model_json,
                row.updated_at,
            ],
        )?;
        Ok(())
    }

    /// Number of cached traces.
    pub fn trace_count(&self) -> Result<usize> {
        let n: i64 = self
            .db
            .conn
            .query_row("SELECT COUNT(*) FROM cache.c2_traces", [], |r| r.get(0))?;
        Ok(n.max(0) as usize)
    }
}
