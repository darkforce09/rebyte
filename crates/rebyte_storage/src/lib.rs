#![forbid(unsafe_code)]
//! Standardized 4-DB SQLite runtime storage (`state.db`, `telemetry.db`, `cache.db`, and
//! read-only `analysis.db`), single-writer thread handle, scoped component table handles,
//! and the signed operation log that holds the shared project data.
//!
//! This crate is the **sole** owner of `rusqlite` in the `a3-cpp` workspace; no `rusqlite`
//! types are exposed in its public API.

mod components;
mod core;
mod error;
mod ghidra_db;
mod oplog;

#[cfg(test)]
mod tests;

pub use components::{
    ActiveJobCounts, C2Cache, C2ReportRecord, C2SymbolRecord, C2TraceRecord, CallFilter,
    CallRecord, CallStage, Calls, CanonicalSignatureRecord, CanonicalSignatures, ClaimRecord,
    Claims, CompilerInsightRecord, CompilerInsights, CorpusFeatureRecord, CorpusFeatures,
    EmbeddingRecord, Embeddings, FunctionRow, FunctionState, GeminiQuota, GeminiQuotaRecord,
    GraphLevelSummary, JobRecord, JobState, Jobs, KunaCache, KunaCacheRecord, MIN_PROMOTABLE_RUNS,
    NewJob, ObjCacheEntry, ObjCacheIndex, ObjCacheStats, SkippedAddrRecord, SkippedAddrs,
    StaleReviewRow, StateSummaryRow, TraceCounts, TraceKind, TraceText, Traces, UiFunctionRow,
    UiUnitIndex, UiUnitMeta, Undname, UnitDoc, UnitRecord, Units, VerdictRecord, Verdicts,
    WaiverRecord, Waivers, WorkQueue, WorkQueueRow, cosine_similarity, sha256_hex,
};
pub use core::{
    CacheState, CachedSourceHash, DEFAULT_APP_IDLE_TIMEOUT_SECS, Database, FileStat, Meta,
    SplitMigrationReport, WorktreeRecord, Worktrees, WriterHandle, cache_db_path_for_state,
    format_hex_addr, migrate_ghidra_to_analysis, migrate_legacy_to_split, parse_hex_u64,
    snapshot_sqlite_file, telemetry_db_path_for_state,
};
pub use error::{Error, Result};
pub use ghidra_db::{
    Ghidra, GhidraBuildStats, GhidraExtractedField, GhidraFunctionMeta, GhidraFunctionMetrics,
    GhidraFunctionRow, GhidraRttiClass, GhidraRttiLambda, GhidraRttiTreeLine, GhidraSqfCommand,
    GhidraStringRef, GhidraVtable, GhidraVtableSlot, build_ghidra_db, ghidra_db_matches_pin,
};
pub use oplog::{
    Hlc, LogClaim, LogClass, LogFunction, LogVerdict, LogWaiver, Op, OpBody, OpLog, PeerId,
    PeerKey, PeerRecord, PlantedBug, RejectedOp, RemoteSummary, Role, VersionVector,
};
