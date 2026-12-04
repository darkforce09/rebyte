//! Shared workstation cache tables (`verdicts`, `embeddings`, `corpus_features`, `skipped_addrs`, `undname`, `gemini_quota`, `compiler_insights`, the `c2_*` compiler-trace tables).

pub(crate) mod c2_cache;
pub(crate) mod canonical_signatures;
pub(crate) mod compiler_insights;
pub(crate) mod corpus_features;
pub(crate) mod embeddings;
pub(crate) mod gemini_quota;
pub(crate) mod kuna_cache;
pub(crate) mod obj_cache_index;
pub(crate) mod skipped_addrs;
pub(crate) mod undname;
pub(crate) mod verdicts;
pub(crate) mod work_queue;

pub use c2_cache::{C2Cache, C2ReportRecord, C2SymbolRecord, C2TraceRecord};
pub use canonical_signatures::{CanonicalSignatureRecord, CanonicalSignatures};
pub use compiler_insights::{CompilerInsightRecord, CompilerInsights};
pub use corpus_features::{CorpusFeatureRecord, CorpusFeatures};
pub use embeddings::{EmbeddingRecord, Embeddings, cosine_similarity};
pub use gemini_quota::{GeminiQuota, GeminiQuotaRecord};
pub use kuna_cache::{KunaCache, KunaCacheRecord};
pub use obj_cache_index::{ObjCacheEntry, ObjCacheIndex, ObjCacheStats};
pub use skipped_addrs::{SkippedAddrRecord, SkippedAddrs};
pub use undname::Undname;
pub use verdicts::{MIN_PROMOTABLE_RUNS, StaleReviewRow, VerdictRecord, Verdicts};
pub use work_queue::{GraphLevelSummary, WorkQueue, WorkQueueRow};
