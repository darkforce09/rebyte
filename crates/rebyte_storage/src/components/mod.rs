//! Scoped per-table SQLite component handles and their colocated row types.

pub(crate) mod caches;
pub(crate) mod history;
pub(crate) mod ledgers;
pub(crate) mod units;

pub use caches::{
    C2Cache, C2ReportRecord, C2SymbolRecord, C2TraceRecord, CanonicalSignatureRecord,
    CanonicalSignatures, CompilerInsightRecord, CompilerInsights, CorpusFeatureRecord,
    CorpusFeatures, EmbeddingRecord, Embeddings, GeminiQuota, GeminiQuotaRecord, GraphLevelSummary,
    KunaCache, KunaCacheRecord, MIN_PROMOTABLE_RUNS, ObjCacheEntry, ObjCacheIndex, ObjCacheStats,
    SkippedAddrRecord, SkippedAddrs, StaleReviewRow, Undname, VerdictRecord, Verdicts, WorkQueue,
    WorkQueueRow, cosine_similarity,
};
pub use history::{
    ActiveJobCounts, CallFilter, CallRecord, CallStage, Calls, JobRecord, JobState, Jobs, NewJob,
    TraceCounts, TraceKind, TraceText, Traces, sha256_hex,
};
pub use ledgers::{ClaimRecord, Claims, WaiverRecord, Waivers};
pub use units::{
    FunctionRow, FunctionState, StateSummaryRow, UiFunctionRow, UiUnitIndex, UiUnitMeta, UnitDoc,
    UnitRecord, Units,
};
