# Symbols — `rebyte_storage`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 12 | `struct` | `C2SymbolRecord` | `pub` | One public symbol of a back-end build. |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 27 | `struct` | `C2TraceRecord` | `pub` | One cached traced compile. |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 58 | `struct` | `C2ReportRecord` | `pub` | One cached report. |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 73 | `struct` | `C2Cache` | `pub` | Scoped handle for the compiler-trace cache tables. |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 78 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 83 | `fn` | `symbol_count` | `pub` | Number of symbols stored for `toolchain`. |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 93 | `fn` | `symbols` | `pub` | All symbols of `toolchain`, by RVA. |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 113 | `fn` | `replace_symbols` | `pub` | Replaces every symbol of `toolchain` with `rows`, atomically. |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 138 | `fn` | `trace` | `pub` | The cached trace for `trace_key`. |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 166 | `fn` | `put_trace` | `pub` | Stores or replaces one trace. |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 192 | `fn` | `report` | `pub` | The cached report of `probe_kind` for `trace_key`. |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 211 | `fn` | `put_report` | `pub` | Stores or replaces one report. |
| `crates/rebyte_storage/src/components/caches/c2_cache.rs` | 228 | `fn` | `trace_count` | `pub` | Number of cached traces. |
| `crates/rebyte_storage/src/components/caches/canonical_signatures.rs` | 11 | `struct` | `CanonicalSignatureRecord` | `pub` | One verified canonical C++ function signature stored in `cache.canonical_signatures`. |
| `crates/rebyte_storage/src/components/caches/canonical_signatures.rs` | 27 | `struct` | `CanonicalSignatures` | `pub` | Scoped handle for `cache.canonical_signatures` operations. |
| `crates/rebyte_storage/src/components/caches/canonical_signatures.rs` | 32 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/caches/canonical_signatures.rs` | 37 | `fn` | `replace_all` | `pub` | Replaces the entire canonical signature table atomically inside a transaction. |
| `crates/rebyte_storage/src/components/caches/canonical_signatures.rs` | 67 | `fn` | `upsert` | `pub` | Inserts or updates one verified canonical signature row. |
| `crates/rebyte_storage/src/components/caches/canonical_signatures.rs` | 102 | `fn` | `get` | `pub` | Looks up the canonical verified signature for one function address. |
| `crates/rebyte_storage/src/components/caches/canonical_signatures.rs` | 120 | `fn` | `get_batch` | `pub` | Batch-loads canonical verified signatures for `addresses`. |
| `crates/rebyte_storage/src/components/caches/canonical_signatures.rs` | 131 | `fn` | `all` | `pub` | Loads every canonical verified signature ordered by `address ASC`. |
| `crates/rebyte_storage/src/components/caches/canonical_signatures.rs` | 147 | `fn` | `count` | `pub` | Counts stored canonical verified signatures. |
| `crates/rebyte_storage/src/components/caches/canonical_signatures.rs` | 158 | `fn` | `row_to_record` | `private` |  |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 13 | `struct` | `CompilerInsightRecord` | `pub` | One mined MSVC 14.43 failure/recovery cookbook entry stored in `cache.compiler_insights`. |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 36 | `struct` | `CompilerInsights` | `pub` | Scoped handle for strictly ephemeral `cache.compiler_insights` operations. |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 41 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 46 | `fn` | `upsert` | `pub` | Inserts or updates one mined insight keyed by `pattern_key`, returning its row ID. |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 82 | `fn` | `replace_all` | `pub` | Atomically replaces all cached compiler insights with `records`. |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 94 | `fn` | `get` | `pub` | Looks up one cached compiler insight by its unique `pattern_key`. |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 107 | `fn` | `list` | `pub` | Lists cached compiler insights ranked by `support_count DESC, confidence DESC, pattern_key ASC`. |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 123 | `fn` | `list_for_divergence` | `pub` | Lists cached compiler insights matching `divergence_kind`, ranked by support and confidence. |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 141 | `fn` | `delete` | `pub` | Deletes one insight by `pattern_key`, returning `true` if a row existed. |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 150 | `fn` | `clear` | `pub` | Removes all rows from `cache.compiler_insights`, returning the number of rows deleted. |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 159 | `fn` | `count` | `pub` | Returns the total number of rows currently stored in `cache.compiler_insights`. |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 170 | `fn` | `encode_addrs_json` | `private` |  |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 175 | `fn` | `decode_addrs_json` | `private` |  |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 203 | `fn` | `row_to_record` | `private` |  |
| `crates/rebyte_storage/src/components/caches/compiler_insights.rs` | 228 | `fn` | `collect_rows` | `private` |  |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 13 | `struct` | `CorpusFeatureRecord` | `pub` | Verified C++ structural feature entry (`corpus_features`). |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 81 | `struct` | `CorpusFeatures` | `pub` | Scoped handle for verified C++ structural feature entries in `corpus_features`. |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 86 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 91 | `fn` | `upsert` | `pub` | Inserts or updates one verified C++ structural feature row in `corpus_features`. |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 97 | `fn` | `upsert_batch` | `pub` | Upserts a batch of `corpus_features` rows in one transaction using a single cached statement. |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 111 | `fn` | `get` | `pub` | Fetches one `corpus_features` row by `address`. |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 119 | `fn` | `load_all` | `pub` | Loads every verified function feature row from `corpus_features`, ordered by `address ASC`. |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 130 | `fn` | `load_hashes` | `pub` | Loads `address -> source_sha256` hashes without reading `cpp_code` or JSON columns. |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 147 | `fn` | `delete` | `pub` | Deletes one entry from `cache.corpus_features` by `address`. |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 157 | `fn` | `encode_u64_json` | `private` |  |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 170 | `fn` | `decode_u64_json` | `private` |  |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 181 | `fn` | `exec_upsert` | `private` |  |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 207 | `fn` | `col_str` | `private` |  |
| `crates/rebyte_storage/src/components/caches/corpus_features.rs` | 217 | `fn` | `row_to_corpus` | `private` |  |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 14 | `struct` | `EmbeddingRecord` | `pub` | Semantic embedding cache row (`embeddings`, single allowed BLOB column). |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 38 | `fn` | `encode_f32_le_into` | `private` | Packs an `f32` embedding slice into `out` as little-endian IEEE-754 bytes (`dim * 4` bytes). |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 47 | `fn` | `encode_f32_le` | `pub(crate)` | Packs an `f32` embedding slice into little-endian IEEE-754 bytes (`dim * 4` bytes). |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 54 | `fn` | `decode_f32_le` | `pub(crate)` | Unpacks little-endian IEEE-754 `f32` bytes and validates exact `expected_dim * 4` byte length. |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 77 | `fn` | `cosine_similarity` | `pub` | Computes exact cosine similarity between two equal-length vectors (returns `0.0` if |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 99 | `fn` | `validate_embedding` | `private` |  |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 110 | `fn` | `col_blob` | `private` |  |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 122 | `struct` | `Embeddings` | `pub` | Scoped handle for the shared `embeddings` vector cache and its `meta` settings. |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 127 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 132 | `fn` | `upsert` | `pub` | Inserts or updates one packed `f32` embedding row in `embeddings`. |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 149 | `fn` | `upsert_batch` | `pub` | Upserts a batch of embedding records inside a single transaction using one cached |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 173 | `fn` | `get` | `pub` | Fetches one stored embedding row by `(model, address)`. |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 196 | `fn` | `load_all` | `pub` | Loads every stored embedding vector for `model`, ordered by `address ASC`. |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 220 | `fn` | `load_for_model_dim` | `pub` | Loads stored embedding vectors matching both `model` and `dim`, ordered by `address ASC`, |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 243 | `fn` | `load_hashes_for_model_dim` | `pub` | Loads `address -> text_sha256` hashes for `(model, dim)` without reading `vector_blob`. |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 261 | `fn` | `count` | `pub` | Counts stored embeddings, optionally filtered by `model` and/or `dim`. |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 298 | `fn` | `dim` | `pub` | Returns the active embedding vector dimension from `meta` (or the default). |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 314 | `fn` | `set_dim` | `pub` | Stores a positive embedding vector dimension in `meta`. |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 324 | `fn` | `model` | `pub` | Returns the active embedding model name from `meta` (or the default). |
| `crates/rebyte_storage/src/components/caches/embeddings.rs` | 334 | `fn` | `set_model` | `pub` | Stores a non-empty embedding model name in `meta`. |
| `crates/rebyte_storage/src/components/caches/gemini_quota.rs` | 10 | `struct` | `GeminiQuotaRecord` | `pub` | Active per-key, per-model Gemini API exhaustion entry (`gemini_quota`). |
| `crates/rebyte_storage/src/components/caches/gemini_quota.rs` | 26 | `struct` | `GeminiQuota` | `pub` | Scoped handle for Gemini API key/model exhaustion timestamps in `cache.gemini_quota`. |
| `crates/rebyte_storage/src/components/caches/gemini_quota.rs` | 31 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/caches/gemini_quota.rs` | 37 | `fn` | `load_active` | `pub` | Loads all active exhaustion rows whose `exhausted_until_epoch > now_epoch`, |
| `crates/rebyte_storage/src/components/caches/gemini_quota.rs` | 64 | `fn` | `upsert` | `pub` | Upserts one `(key_index, model)` exhaustion entry. |
| `crates/rebyte_storage/src/components/caches/gemini_quota.rs` | 78 | `fn` | `replace_active` | `pub` | Atomically replaces all `cache.gemini_quota` rows with entries still active (`until > now_epoch`). |
| `crates/rebyte_storage/src/components/caches/gemini_quota.rs` | 104 | `fn` | `prune_expired` | `pub` | Deletes all expired rows whose `exhausted_until_epoch <= now_epoch`. |
| `crates/rebyte_storage/src/components/caches/kuna_cache.rs` | 11 | `struct` | `KunaCacheRecord` | `pub` | One cached Kuna decompilation result stored in `cache.kuna_cache`. |
| `crates/rebyte_storage/src/components/caches/kuna_cache.rs` | 23 | `struct` | `KunaCache` | `pub` | Scoped handle for `cache.kuna_cache` operations. |
| `crates/rebyte_storage/src/components/caches/kuna_cache.rs` | 28 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/caches/kuna_cache.rs` | 33 | `fn` | `get` | `pub` | Looks up one cached Kuna decompilation for `(address, assertion_hash, kuna_commit)`. |
| `crates/rebyte_storage/src/components/caches/kuna_cache.rs` | 74 | `fn` | `upsert_batch` | `pub` | Inserts or updates a batch of cached Kuna decompilations atomically. |
| `crates/rebyte_storage/src/components/caches/kuna_cache.rs` | 106 | `fn` | `count` | `pub` | Counts cached Kuna decompilation rows. |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 11 | `struct` | `ObjCacheEntry` | `pub` | One portable `.obj` / verdict cache entry stored in `cache.obj_cache_index`. |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 31 | `struct` | `ObjCacheStats` | `pub` | Summary statistics for `cache.obj_cache_index`. |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 44 | `struct` | `ObjCacheIndex` | `pub` | Scoped handle for disposable `cache.obj_cache_index` operations. |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 49 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 54 | `fn` | `get` | `pub` | Looks up one portable `.obj` cache entry by its `portable_key`. |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 67 | `fn` | `upsert` | `pub` | Inserts or updates one portable `.obj` cache entry in `cache.obj_cache_index`. |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 95 | `fn` | `delete` | `pub` | Removes one entry by `portable_key`, returning `true` if a row was deleted. |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 104 | `fn` | `touch` | `pub` | Updates `updated_at` for an existing entry, returning `true` if present. |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 113 | `fn` | `list_recent` | `pub` | Returns up to `limit` most recently updated entries. |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 131 | `fn` | `filter_existing` | `pub` | Returns entries present in `cache.obj_cache_index` matching any key in `keys`. |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 142 | `fn` | `count` | `pub` | Returns total number of rows in `cache.obj_cache_index`. |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 153 | `fn` | `stats` | `pub` | Computes aggregate counts and byte totals for `cache.obj_cache_index`. |
| `crates/rebyte_storage/src/components/caches/obj_cache_index.rs` | 174 | `fn` | `row_to_entry` | `private` |  |
| `crates/rebyte_storage/src/components/caches/skipped_addrs.rs` | 12 | `struct` | `SkippedAddrRecord` | `pub` | Compiler-generated or thunk skip entry (`skipped_addrs`). |
| `crates/rebyte_storage/src/components/caches/skipped_addrs.rs` | 25 | `struct` | `SkippedAddrs` | `pub` | Scoped handle for compiler-generated and thunk skip entries in `cache.skipped_addrs`. |
| `crates/rebyte_storage/src/components/caches/skipped_addrs.rs` | 30 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/caches/skipped_addrs.rs` | 36 | `fn` | `upsert` | `pub` | Inserts or updates one compiler-generated/thunk skip entry in `cache.skipped_addrs` |
| `crates/rebyte_storage/src/components/caches/skipped_addrs.rs` | 49 | `fn` | `list` | `pub` | Lists all `cache.skipped_addrs` entries ordered by `address ASC`. |
| `crates/rebyte_storage/src/components/caches/skipped_addrs.rs` | 65 | `fn` | `load_set` | `pub` | Loads all skipped virtual addresses into a [`HashSet`] without reading `reason`. |
| `crates/rebyte_storage/src/components/caches/skipped_addrs.rs` | 79 | `fn` | `has_populated` | `pub` | Returns `true` when `cache.skipped_addrs` has been populated at least once. |
| `crates/rebyte_storage/src/components/caches/skipped_addrs.rs` | 85 | `fn` | `replace` | `pub` | Atomically replaces all `cache.skipped_addrs` rows, marks the table populated in `meta`, |
| `crates/rebyte_storage/src/components/caches/undname.rs` | 16 | `struct` | `Undname` | `pub` | Scoped handle for the shared `undname` MSVC demangled-symbol cache table. |
| `crates/rebyte_storage/src/components/caches/undname.rs` | 21 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/caches/undname.rs` | 26 | `fn` | `get` | `pub` | Fetches a cached demangled symbol string for `decorated`. |
| `crates/rebyte_storage/src/components/caches/undname.rs` | 37 | `fn` | `upsert` | `pub` | Inserts or updates one `decorated -> undecorated` symbol mapping in `cache.undname`. |
| `crates/rebyte_storage/src/components/caches/undname.rs` | 44 | `fn` | `load_all` | `pub` | Loads every cached `decorated -> undecorated` mapping from `cache.undname`. |
| `crates/rebyte_storage/src/components/caches/undname.rs` | 59 | `fn` | `upsert_batch` | `pub` | Upserts a batch of `decorated -> undecorated` mappings in one transaction using a single |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 18 | `struct` | `StaleReviewRow` | `pub` | One `review` function whose latest cached verdict indicates it is stale and eligible for |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 29 | `struct` | `VerdictRecord` | `pub` | Equivalence verdict cache entry (`verdicts`). |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 92 | `struct` | `Verdicts` | `pub` | Scoped handle for the shared `verdicts` equivalence cache table. |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 97 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 102 | `fn` | `upsert` | `pub` | Inserts or updates one cached equivalence verdict keyed by `fingerprint`. |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 108 | `fn` | `upsert_batch` | `pub` | Inserts or updates a batch of cached verdicts inside a single transaction. |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 122 | `fn` | `get` | `pub` | Fetches one cached verdict by its `fingerprint`. |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 129 | `fn` | `list_by_address` | `pub` | Lists all cached verdicts for `address`, newest first (`created_at DESC`). |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 141 | `fn` | `latest_checker_digest` | `pub` | The checker digest of the most recently written verdict, if any. |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 149 | `fn` | `count` | `pub` | Returns total number of rows cached in `cache.verdicts`. |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 161 | `fn` | `list_stale_reviews` | `pub` | Finds functions recorded as `review` in `worktree` whose latest cached verdict is |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 198 | `fn` | `list_low_run_reviews` | `pub` | Finds `review` functions in `worktree` whose latest non-timed-out cached verdict reached |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 236 | `fn` | `latest_checker_digests` | `pub` | Returns the newest cached `checker_digest` recorded per function address in `cache.verdicts`. |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 255 | `fn` | `exec_upsert` | `private` |  |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 310 | `fn` | `col_str` | `private` |  |
| `crates/rebyte_storage/src/components/caches/verdicts.rs` | 320 | `fn` | `row_to_verdict` | `private` |  |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 14 | `struct` | `WorkQueueRow` | `pub` | One function row in the ephemeral `cache.work_queue` table. |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 39 | `struct` | `GraphLevelSummary` | `pub` | Aggregated statistics for one topological level of the condensed call-graph DAG. |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 50 | `struct` | `WorkQueue` | `pub` | Scoped handle for ephemeral `cache.work_queue` operations. |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 55 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 61 | `fn` | `replace_for_worktree` | `pub` | Replaces every queued row for `worktree` atomically inside a transaction, preserving any |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 141 | `fn` | `claim_batch` | `pub` | Atomically claims an ephemeral same-class batch (`1..=max_batch` ready functions from the |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 236 | `fn` | `renew_batch` | `pub` | Extends ephemeral heartbeat leases for `(worktree, owner, batch_key)`. |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 255 | `fn` | `release_batch` | `pub` | Releases ephemeral leases held by `(worktree, owner, batch_key)`. |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 266 | `fn` | `ready_list` | `pub` | Lists top ready (`unfinished_deps == 0`) functions ordered by `priority_rank DESC`. |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 301 | `fn` | `level_summary` | `pub` | Returns per-level counts across the condensed call-graph DAG for `worktree`. |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 330 | `fn` | `scc_members` | `pub` | Loads all members of one strongly connected component (`scc_id`) in `worktree`. |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 349 | `fn` | `all_for_worktree` | `pub` | Loads every `work_queue` row for `worktree`. |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 369 | `fn` | `list_requeued` | `pub` | Lists rows flagged for automatic re-evaluation after a `checker_digest` or |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 404 | `fn` | `count` | `pub` | Counts queued functions for `worktree`. |
| `crates/rebyte_storage/src/components/caches/work_queue.rs` | 414 | `fn` | `row_to_work_queue` | `private` |  |
| `crates/rebyte_storage/src/components/history/call_stage.rs` | 9 | `enum` | `CallStage` | `pub` | Harness stage recorded in `calls.level` (stored string values never change). |
| `crates/rebyte_storage/src/components/history/call_stage.rs` | 40 | `fn` | `parse` | `pub` | Parses a stored `calls.level` string into a typed [`CallStage`]. |
| `crates/rebyte_storage/src/components/history/call_stage.rs` | 64 | `fn` | `custom_step_stored` | `pub` | Returns the stored `calls.level` string for a 1-based custom escalation step. |
| `crates/rebyte_storage/src/components/history/call_stage.rs` | 75 | `fn` | `as_stored` | `pub` | Returns the canonical stored string form written to `calls.level`. |
| `crates/rebyte_storage/src/components/history/call_stage.rs` | 91 | `fn` | `display_name` | `pub` | Returns the display label shown in the UI. |
| `crates/rebyte_storage/src/components/history/call_stage.rs` | 100 | `fn` | `order_key` | `private` |  |
| `crates/rebyte_storage/src/components/history/call_stage.rs` | 111 | `fn` | `cmp` | `private` |  |
| `crates/rebyte_storage/src/components/history/call_stage.rs` | 117 | `fn` | `partial_cmp` | `private` |  |
| `crates/rebyte_storage/src/components/history/call_stage.rs` | 123 | `fn` | `fmt` | `private` |  |
| `crates/rebyte_storage/src/components/history/calls.rs` | 16 | `struct` | `CallRecord` | `pub` | Stored row from `calls` (permanent model-loop and agent-session spend history). |
| `crates/rebyte_storage/src/components/history/calls.rs` | 151 | `struct` | `CallFilter` | `pub` | Conditions of a filtered `calls` listing; every `None` field matches all rows. |
| `crates/rebyte_storage/src/components/history/calls.rs` | 167 | `fn` | `where_clause` | `private` |  |
| `crates/rebyte_storage/src/components/history/calls.rs` | 205 | `struct` | `Calls` | `pub` | Scoped handle for permanent model-loop and agent-session history in `calls`. |
| `crates/rebyte_storage/src/components/history/calls.rs` | 210 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/history/calls.rs` | 215 | `fn` | `insert` | `pub` | Inserts one row into `calls` and returns its autoincrement `id`. |
| `crates/rebyte_storage/src/components/history/calls.rs` | 223 | `fn` | `insert_with_trace` | `pub` | Inserts one row into `calls` and its texts into the attached `trace` schema in one |
| `crates/rebyte_storage/src/components/history/calls.rs` | 232 | `fn` | `insert_batch` | `pub` | Inserts a batch of call rows inside a single transaction using one cached statement. |
| `crates/rebyte_storage/src/components/history/calls.rs` | 247 | `fn` | `list` | `pub` | Lists `calls` rows filtered optionally by `worktree` and/or `address`, newest first, |
| `crates/rebyte_storage/src/components/history/calls.rs` | 278 | `fn` | `list_filtered` | `pub` | Rows matching `filter` across all worktrees, oldest first (`id ASC`). |
| `crates/rebyte_storage/src/components/history/calls.rs` | 295 | `fn` | `get` | `pub` | The row with `id`, if any. |
| `crates/rebyte_storage/src/components/history/calls.rs` | 303 | `fn` | `count` | `pub` | Returns total row count in `telemetry.calls`. |
| `crates/rebyte_storage/src/components/history/calls.rs` | 313 | `fn` | `max_id` | `pub` | Returns the highest `id` currently in `telemetry.calls` (or `0` when empty). |
| `crates/rebyte_storage/src/components/history/calls.rs` | 322 | `fn` | `sum_output_tokens_since` | `pub` | Sums `output_tokens` across `telemetry.calls` rows inserted after `after_id`. |
| `crates/rebyte_storage/src/components/history/calls.rs` | 331 | `fn` | `list_after_id` | `pub` | Lists `calls` rows with `id > after_id`, ordered oldest-first (`id ASC`). |
| `crates/rebyte_storage/src/components/history/calls.rs` | 338 | `fn` | `list_legacy` | `pub` | Lists legacy rows imported from `calls.tsv` (`job_id IS NULL AND logged_at = 0`), |
| `crates/rebyte_storage/src/components/history/calls.rs` | 345 | `fn` | `latest_checker_digests` | `pub` | Returns the newest non-empty `checker_digest` recorded per address in `telemetry.calls` |
| `crates/rebyte_storage/src/components/history/calls.rs` | 369 | `fn` | `limit_param` | `private` |  |
| `crates/rebyte_storage/src/components/history/calls.rs` | 376 | `fn` | `exec_insert` | `private` |  |
| `crates/rebyte_storage/src/components/history/calls.rs` | 432 | `fn` | `collect_call_rows` | `private` |  |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 15 | `enum` | `JobState` | `pub` | Allowed job states matching `jobs.state CHECK (...)`. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 25 | `fn` | `as_str` | `pub` | Returns the canonical lowercase string stored in `jobs.state`. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 36 | `fn` | `parse` | `pub` | Parses a stored `jobs.state` string into a [`JobState`]. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 52 | `struct` | `NewJob` | `pub` | Input parameters for enqueueing a new persistent job (`jobs`). |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 64 | `struct` | `ActiveJobCounts` | `pub` | Active non-terminal job counts from `jobs` (`queued`, `running`, `paused`). |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 72 | `struct` | `JobRecord` | `pub` | Stored row from `jobs`. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 175 | `struct` | `Jobs` | `pub` | Scoped handle for permanent persistent job history in `telemetry.jobs`. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 180 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 185 | `fn` | `insert` | `pub` | Inserts a new job row and returns its autoincrement `id`. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 203 | `fn` | `get` | `pub` | Fetches one job by `id`. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 211 | `fn` | `list` | `pub` | Lists jobs filtered optionally by `worktree` and/or `state`, ordered by `id ASC`. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 233 | `fn` | `set_paused_params` | `pub` | Replaces the parameters of paused job `id`; `false` when it is not paused. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 242 | `fn` | `update_state` | `pub` | Transitions a job's state and optional lifecycle metadata. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 280 | `fn` | `transition_from` | `pub` | Conditionally transitions a job's state only if its current state equals `expected`. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 319 | `fn` | `count_active` | `pub` | Counts non-terminal jobs (`queued`, `running`, `paused`) using `idx_jobs_active` without |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 343 | `fn` | `list_active_and_recent` | `pub` | Lists all active jobs (`queued`, `running`, `paused`, `id ASC`) followed by up to |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 387 | `fn` | `list_active` | `pub` | Lists all non-terminal jobs (`queued`, `running`, `paused`), ordered by `id ASC`. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 393 | `fn` | `set_build_id` | `pub` | Stores the SHA-256 of the binary that starts running the job. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 403 | `fn` | `reset_for_resume` | `pub` | Resumes a `paused` job back to `queued`, clearing prior crash/pause error metadata. |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 421 | `fn` | `reconcile_crashed` | `pub` | Startup crash reconciliation: atomically transitions every `running` job whose `app_pid` |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 442 | `fn` | `collect_jobs` | `private` |  |
| `crates/rebyte_storage/src/components/history/jobs.rs` | 450 | `fn` | `row_to_job` | `private` |  |
| `crates/rebyte_storage/src/components/history/traces.rs` | 12 | `enum` | `TraceKind` | `pub` | What a stored call text is. |
| `crates/rebyte_storage/src/components/history/traces.rs` | 45 | `fn` | `as_str` | `pub` | Stored `call_trace.kind` string. |
| `crates/rebyte_storage/src/components/history/traces.rs` | 59 | `fn` | `parse` | `pub` | Parses a stored kind string. |
| `crates/rebyte_storage/src/components/history/traces.rs` | 66 | `struct` | `TraceText` | `pub` | One text of a call. |
| `crates/rebyte_storage/src/components/history/traces.rs` | 73 | `fn` | `new` | `pub` | A text of `kind`. |
| `crates/rebyte_storage/src/components/history/traces.rs` | 82 | `fn` | `sha256_hex` | `pub` | Lowercase hex SHA-256 of `bytes`. |
| `crates/rebyte_storage/src/components/history/traces.rs` | 91 | `struct` | `TraceCounts` | `pub` | Rows of the `trace` schema. |
| `crates/rebyte_storage/src/components/history/traces.rs` | 97 | `fn` | `write_traces` | `pub(crate)` | Writes `traces` for call `call_id`; a text already stored is linked, not stored again. |
| `crates/rebyte_storage/src/components/history/traces.rs` | 122 | `struct` | `Traces` | `pub` | Scoped handle for reading and pruning call texts in `telemetry.db`. |
| `crates/rebyte_storage/src/components/history/traces.rs` | 127 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/history/traces.rs` | 132 | `fn` | `for_call` | `pub` | Every stored text of call `call_id`, in kind order. |
| `crates/rebyte_storage/src/components/history/traces.rs` | 154 | `fn` | `text` | `pub` | The text of `kind` of call `call_id`, if stored. |
| `crates/rebyte_storage/src/components/history/traces.rs` | 166 | `fn` | `counts` | `pub` | Row counts of `telemetry.call_trace` and `telemetry.trace_blobs`. |
| `crates/rebyte_storage/src/components/history/traces.rs` | 187 | `fn` | `prune_before` | `pub` | Deletes the texts of calls logged before `cutoff` (Unix seconds) and every blob no |
| `crates/rebyte_storage/src/components/ledgers/claims.rs` | 11 | `struct` | `ClaimRecord` | `pub` | Area/byte-band contributor claim (`claims`). |
| `crates/rebyte_storage/src/components/ledgers/claims.rs` | 22 | `struct` | `Claims` | `pub` | Scoped handle for branch-scoped `claims` table operations. |
| `crates/rebyte_storage/src/components/ledgers/claims.rs` | 27 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/ledgers/claims.rs` | 32 | `fn` | `replace_in_tx` | `pub(crate)` | Replaces all `claims` rows for `worktree` inside an active transaction. |
| `crates/rebyte_storage/src/components/ledgers/claims.rs` | 61 | `fn` | `replace` | `pub` | Atomically replaces all `claims` rows for `worktree` and bumps `units_revision`. |
| `crates/rebyte_storage/src/components/ledgers/claims.rs` | 70 | `fn` | `list` | `pub` | Lists all `claims` rows for `worktree` in canonical order (`all-engine` first). |
| `crates/rebyte_storage/src/components/ledgers/waivers.rs` | 13 | `struct` | `WaiverRecord` | `pub` | Signed unreachable-instruction waiver (`waivers`). |
| `crates/rebyte_storage/src/components/ledgers/waivers.rs` | 24 | `struct` | `Waivers` | `pub` | Scoped handle for branch-scoped signed `waivers` rows. |
| `crates/rebyte_storage/src/components/ledgers/waivers.rs` | 29 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/ledgers/waivers.rs` | 34 | `fn` | `replace_in_tx` | `pub(crate)` | Replaces all `waivers` rows for `worktree` inside an active transaction. |
| `crates/rebyte_storage/src/components/ledgers/waivers.rs` | 68 | `fn` | `replace` | `pub` | Atomically replaces all `waivers` rows for `worktree`. |
| `crates/rebyte_storage/src/components/ledgers/waivers.rs` | 74 | `fn` | `list` | `pub` | Lists all signed `waivers` rows for `worktree`, ordered by `(address ASC, unit ASC)`. |
| `crates/rebyte_storage/src/components/units/mod.rs` | 20 | `struct` | `Units` | `pub` | Scoped handle for branch-scoped `units` and `functions` table operations. |
| `crates/rebyte_storage/src/components/units/mod.rs` | 25 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/components/units/mod.rs` | 30 | `fn` | `col_str` | `private` |  |
| `crates/rebyte_storage/src/components/units/mod.rs` | 40 | `fn` | `encode_waiver_json` | `pub(super)` |  |
| `crates/rebyte_storage/src/components/units/mod.rs` | 48 | `fn` | `decode_waiver_json` | `private` |  |
| `crates/rebyte_storage/src/components/units/mod.rs` | 56 | `fn` | `row_to_function` | `pub(super)` |  |
| `crates/rebyte_storage/src/components/units/mod.rs` | 73 | `fn` | `collect_strings` | `pub(super)` |  |
| `crates/rebyte_storage/src/components/units/mod.rs` | 81 | `fn` | `collect_unit_records` | `pub(super)` |  |
| `crates/rebyte_storage/src/components/units/mod.rs` | 96 | `fn` | `collect_unit_headers` | `pub(super)` |  |
| `crates/rebyte_storage/src/components/units/mod.rs` | 109 | `fn` | `merge_function_rows` | `pub(super)` |  |
| `crates/rebyte_storage/src/components/units/mod.rs` | 133 | `fn` | `merge_ui_rows` | `pub(super)` |  |
| `crates/rebyte_storage/src/components/units/read.rs` | 14 | `fn` | `load_doc` | `pub` | Loads one full unit (header + address-sorted function rows) for `worktree`. |
| `crates/rebyte_storage/src/components/units/read.rs` | 35 | `fn` | `list` | `pub` | Lists unit metadata rows for `worktree` (optionally filtered by `area`). |
| `crates/rebyte_storage/src/components/units/read.rs` | 55 | `fn` | `list_dirty` | `pub` | Lists `(area, stem)` pairs for all units with `dirty_export != 0` in `worktree`. |
| `crates/rebyte_storage/src/components/units/read.rs` | 69 | `fn` | `list_worktrees_with_dirty` | `pub` | Lists distinct worktree names that currently hold any `dirty_export != 0` unit. |
| `crates/rebyte_storage/src/components/units/read.rs` | 77 | `fn` | `find_function` | `pub` | Finds one function row and its `(area, stem)` by `address` in `worktree`. |
| `crates/rebyte_storage/src/components/units/read.rs` | 99 | `fn` | `list_areas` | `pub` | Lists distinct sorted area names in `cache.units` for `worktree`. |
| `crates/rebyte_storage/src/components/units/read.rs` | 108 | `fn` | `load_all_docs` | `pub` | Bulk-loads all units (and their address-sorted function rows) for `worktree` |
| `crates/rebyte_storage/src/components/units/read.rs` | 151 | `fn` | `load_docs_for_areas` | `pub` | Loads only units belonging to `areas` via indexed per-area queries, returning them sorted |
| `crates/rebyte_storage/src/components/units/read.rs` | 167 | `fn` | `load_ui_index_rows` | `pub` | Loads a compact single-pass UI projection of all units and functions for `worktree`, |
| `crates/rebyte_storage/src/components/units/read.rs` | 200 | `fn` | `find` | `pub` | Finds units matching `query`: exact area match first, else matching `class_name` or `stem`. |
| `crates/rebyte_storage/src/components/units/read.rs` | 238 | `fn` | `count_units_and_functions` | `pub` | Returns `(unit_count, function_count)` for `worktree` in one atomic query. |
| `crates/rebyte_storage/src/components/units/read.rs` | 252 | `fn` | `function_state_summary` | `pub` | Returns per-state `(state, functions, bytes)` aggregates for `worktree`. |
| `crates/rebyte_storage/src/components/units/read.rs` | 269 | `fn` | `load_unit_functions` | `private` |  |
| `crates/rebyte_storage/src/components/units/record.rs` | 10 | `enum` | `FunctionState` | `pub` | Allowed function states matching `functions.state CHECK (...)`. |
| `crates/rebyte_storage/src/components/units/record.rs` | 33 | `fn` | `as_str` | `pub` | Returns the canonical lowercase string stored in `functions.state`. |
| `crates/rebyte_storage/src/components/units/record.rs` | 46 | `fn` | `parse` | `pub` | Parses a stored `functions.state` string into a [`FunctionState`]. |
| `crates/rebyte_storage/src/components/units/record.rs` | 62 | `fn` | `is_done` | `pub` | Returns `true` when the function is in an accepted terminal state. |
| `crates/rebyte_storage/src/components/units/record.rs` | 72 | `struct` | `UnitRecord` | `pub` | Metadata row from `units`. |
| `crates/rebyte_storage/src/components/units/record.rs` | 83 | `struct` | `FunctionRow` | `pub` | One function row inside a unit (stored in `functions`). |
| `crates/rebyte_storage/src/components/units/record.rs` | 97 | `struct` | `UnitDoc` | `pub` | Complete in-memory unit document: one class and its functions. |
| `crates/rebyte_storage/src/components/units/record.rs` | 106 | `struct` | `StateSummaryRow` | `pub` | Aggregated function counts and total bytes per state (`rebyte inspect stats`). |
| `crates/rebyte_storage/src/components/units/record.rs` | 114 | `struct` | `UiUnitMeta` | `pub` | Lightweight unit header metadata for UI index synchronization. |
| `crates/rebyte_storage/src/components/units/record.rs` | 125 | `struct` | `UiFunctionRow` | `pub` | Lightweight function row projected for UI index synchronization. |
| `crates/rebyte_storage/src/components/units/record.rs` | 140 | `struct` | `UiUnitIndex` | `pub` | Compact single-pass projection of all units and functions for `rebyte_core::ui_data`. |
| `crates/rebyte_storage/src/components/units/write.rs` | 14 | `fn` | `upsert_doc_in_tx` | `pub(crate)` | Upserts one unit and its function rows inside an active transaction. |
| `crates/rebyte_storage/src/components/units/write.rs` | 83 | `fn` | `upsert_doc` | `pub` | Atomically upserts one unit and replaces all of its function rows for `worktree`, |
| `crates/rebyte_storage/src/components/units/write.rs` | 98 | `fn` | `mark_clean` | `pub` | Marks one unit clean (`dirty_export = 0`) after the log cache records it. |
| `crates/rebyte_storage/src/components/units/write.rs` | 111 | `fn` | `update_function_state` | `pub` | Updates one function row's state, metadata, waiver, and timestamp, marks its parent unit |
| `crates/rebyte_storage/src/components/units/write.rs` | 164 | `fn` | `delete` | `pub` | Deletes one unit and its `functions` rows for `worktree`, bumping `units_revision` when |
| `crates/rebyte_storage/src/core/database/analysis_migration.rs` | 24 | `fn` | `migrate_ghidra_to_analysis` | `pub` | Losslessly migrates a legacy `ghidra.db` (v1 inline `pseudo_c` or already v2) into the |
| `crates/rebyte_storage/src/core/database/cache_state.rs` | 17 | `struct` | `CachedSourceHash` | `pub` | A remembered source hash and the files it was computed from. |
| `crates/rebyte_storage/src/core/database/cache_state.rs` | 24 | `struct` | `CacheState` | `pub` | Scoped handle over `cache_stamps` and `source_hashes`. |
| `crates/rebyte_storage/src/core/database/cache_state.rs` | 29 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/core/database/cache_state.rs` | 34 | `fn` | `stamps` | `pub` | `(log stamp, source tree stamp)` the checkout's cache was last built at. |
| `crates/rebyte_storage/src/core/database/cache_state.rs` | 46 | `fn` | `set_stamps` | `pub` | Records the stamps the checkout's cache now matches. |
| `crates/rebyte_storage/src/core/database/cache_state.rs` | 57 | `fn` | `source_hashes` | `pub` | Every remembered source hash under `engine_dir`, keyed by source. |
| `crates/rebyte_storage/src/core/database/cache_state.rs` | 81 | `fn` | `put_source_hash` | `pub` | Remembers the hash of `source` under `engine_dir`. |
| `crates/rebyte_storage/src/core/database/db.rs` | 54 | `struct` | `TxGuard` | `private` | Panic-safe RAII guard managing top-level `BEGIN IMMEDIATE` transactions and nested |
| `crates/rebyte_storage/src/core/database/db.rs` | 61 | `fn` | `begin` | `private` |  |
| `crates/rebyte_storage/src/core/database/db.rs` | 80 | `fn` | `db` | `private` |  |
| `crates/rebyte_storage/src/core/database/db.rs` | 84 | `fn` | `commit` | `private` |  |
| `crates/rebyte_storage/src/core/database/db.rs` | 100 | `fn` | `db_mut` | `private` |  |
| `crates/rebyte_storage/src/core/database/db.rs` | 106 | `fn` | `drop` | `private` |  |
| `crates/rebyte_storage/src/core/database/db.rs` | 123 | `struct` | `Database` | `pub` | Direct handle to `<main>/.rebyte/db/state.db` with `telemetry.db` (`telemetry`), `cache.db` |
| `crates/rebyte_storage/src/core/database/db.rs` | 134 | `fn` | `open_rw` | `pub` | Opens or creates `state.db` plus its sibling `telemetry.db` and `cache.db` in WAL |
| `crates/rebyte_storage/src/core/database/db.rs` | 172 | `fn` | `open_ro` | `pub` | Opens an existing `state.db` and its sibling `telemetry.db` and `cache.db` strictly |
| `crates/rebyte_storage/src/core/database/db.rs` | 210 | `fn` | `open_in_memory` | `pub` | Opens an in-memory split database (`main`, `telemetry`, `cache` all `:memory:`) with full |
| `crates/rebyte_storage/src/core/database/db.rs` | 233 | `fn` | `open_ghidra_ro` | `pub` | Opens an isolated read-only in-memory handle with `<ghidra_db_path>` attached strictly |
| `crates/rebyte_storage/src/core/database/db.rs` | 254 | `fn` | `path` | `pub` | Returns the filesystem path of `state.db`, if file-backed. |
| `crates/rebyte_storage/src/core/database/db.rs` | 259 | `fn` | `is_read_only` | `pub` | Returns `true` if opened read-only via [`Self::open_ro`] or [`Self::open_ghidra_ro`]. |
| `crates/rebyte_storage/src/core/database/db.rs` | 265 | `fn` | `attach_ghidra` | `pub` | Attaches the read-only analysis database (`analysis.db` or legacy `ghidra.db`) strictly |
| `crates/rebyte_storage/src/core/database/db.rs` | 282 | `fn` | `detach_ghidra` | `pub` | Detaches the `ghidra` schema if attached. |
| `crates/rebyte_storage/src/core/database/db.rs` | 288 | `fn` | `has_schema` | `pub(crate)` | Returns `true` when `schema_name` is attached to this connection. |
| `crates/rebyte_storage/src/core/database/db.rs` | 299 | `fn` | `data_version` | `pub` | Returns a composite `PRAGMA data_version` across `main`, `telemetry`, and `cache` so |
| `crates/rebyte_storage/src/core/database/db.rs` | 325 | `fn` | `optimize` | `pub` | Runs `PRAGMA optimize` to refresh query-planner statistics for long-lived connections. |
| `crates/rebyte_storage/src/core/database/db.rs` | 332 | `fn` | `try_checkpoint_truncate` | `pub` | Attempts `PRAGMA wal_checkpoint(TRUNCATE)` on `main`, `telemetry`, and `cache` and returns |
| `crates/rebyte_storage/src/core/database/db.rs` | 356 | `fn` | `checkpoint_truncate` | `pub` | Runs `PRAGMA wal_checkpoint(TRUNCATE)` across all split schemas (used on graceful shutdown). |
| `crates/rebyte_storage/src/core/database/db.rs` | 363 | `fn` | `with_transaction` | `pub` | Runs a fallible closure inside a panic-safe `IMMEDIATE` transaction (or nested `SAVEPOINT` |
| `crates/rebyte_storage/src/core/database/db.rs` | 375 | `fn` | `with_transaction_mut` | `pub` | Runs a fallible closure requiring `&mut Self` inside a panic-safe `IMMEDIATE` transaction |
| `crates/rebyte_storage/src/core/database/db.rs` | 386 | `fn` | `meta` | `pub` | Returns a scoped handle for `meta` key/value operations (`state.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 391 | `fn` | `worktrees` | `pub` | Returns a scoped handle for registered `worktrees` operations (`state.db` + `cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 396 | `fn` | `cache_state` | `pub` | Returns a scoped handle for log cache stamps and remembered source hashes (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 401 | `fn` | `units` | `pub` | Returns a scoped handle for `units` and `functions` operations (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 406 | `fn` | `verdicts` | `pub` | Returns a scoped handle for verification `verdicts` cache operations (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 411 | `fn` | `calls` | `pub` | Returns a scoped handle for permanent LLM `calls` ledger operations (`telemetry.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 416 | `fn` | `traces` | `pub` | Returns a scoped handle for call texts stored in `telemetry.db`. |
| `crates/rebyte_storage/src/core/database/db.rs` | 421 | `fn` | `claims` | `pub` | Returns a scoped handle for `claims` operations (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 426 | `fn` | `waivers` | `pub` | Returns a scoped handle for signed `waivers` operations (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 431 | `fn` | `jobs` | `pub` | Returns a scoped handle for permanent `jobs` ledger operations (`telemetry.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 436 | `fn` | `embeddings` | `pub` | Returns a scoped handle for semantic `embeddings` operations (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 441 | `fn` | `corpus_features` | `pub` | Returns a scoped handle for extracted `corpus_features` cache operations (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 446 | `fn` | `skipped_addrs` | `pub` | Returns a scoped handle for `skipped_addrs` cache operations (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 451 | `fn` | `undname` | `pub` | Returns a scoped handle for `undname` demangled-symbol cache operations (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 456 | `fn` | `gemini_quota` | `pub` | Returns a scoped handle for `gemini_quota` exhaustion cache operations (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 461 | `fn` | `work_queue` | `pub` | Returns a scoped handle for strictly ephemeral `work_queue` scheduling rows (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 466 | `fn` | `canonical_signatures` | `pub` | Returns a scoped handle for verified `canonical_signatures` (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 471 | `fn` | `c2_cache` | `pub` | Returns a scoped handle for the `c2_*` compiler-trace cache tables (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 476 | `fn` | `kuna_cache` | `pub` | Returns a scoped handle for `kuna_cache` PE64 decompilation rows (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 481 | `fn` | `compiler_insights` | `pub` | Returns a scoped handle for strictly ephemeral mined `compiler_insights` (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 486 | `fn` | `obj_cache` | `pub` | Returns a scoped handle for portable cross-OS `.obj` / verdict cache entries (`cache.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 491 | `fn` | `oplog` | `pub` | Returns a scoped handle for the signed operation log and derived `log_*` state (`state.db`). |
| `crates/rebyte_storage/src/core/database/db.rs` | 496 | `fn` | `ghidra` | `pub` | Returns a scoped handle for read-only queries against attached `ghidra.*` tables (`analysis.db`). |
| `crates/rebyte_storage/src/core/database/meta.rs` | 17 | `struct` | `Meta` | `pub` | Scoped handle for `meta` key/value operations on a [`Database`]. |
| `crates/rebyte_storage/src/core/database/meta.rs` | 22 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/core/database/meta.rs` | 27 | `fn` | `get` | `pub` | Fetches a raw `meta` table value by key. |
| `crates/rebyte_storage/src/core/database/meta.rs` | 38 | `fn` | `set` | `pub` | Inserts or updates a raw `meta` table key/value pair. |
| `crates/rebyte_storage/src/core/database/meta.rs` | 48 | `fn` | `cache_get` | `pub` | Fetches a raw `cache.cache_meta` key/value entry (disposable cache metadata). |
| `crates/rebyte_storage/src/core/database/meta.rs` | 59 | `fn` | `cache_set` | `pub` | Inserts or updates a raw `cache.cache_meta` key/value entry. |
| `crates/rebyte_storage/src/core/database/meta.rs` | 69 | `fn` | `history_schema_version` | `pub` | Returns the stored `history_schema_version` from `meta`. |
| `crates/rebyte_storage/src/core/database/meta.rs` | 82 | `fn` | `rebuildable_schema_version` | `pub` | Returns the stored `rebuildable_schema_version` from `meta`. |
| `crates/rebyte_storage/src/core/database/meta.rs` | 95 | `fn` | `app_idle_timeout_secs` | `pub` | Auto-started `rebyte daemon` idle timeout in seconds (`0` disables idle exit; default 300). |
| `crates/rebyte_storage/src/core/database/meta.rs` | 106 | `fn` | `set_app_idle_timeout_secs` | `pub` | Updates `app_idle_timeout_secs` in `meta` (`0` disables idle exit). |
| `crates/rebyte_storage/src/core/database/meta.rs` | 111 | `fn` | `units_revision` | `pub` | Returns the monotonic `units_revision` counter stored in `meta` (`0` if absent). |
| `crates/rebyte_storage/src/core/database/meta.rs` | 122 | `fn` | `bump_units_revision` | `pub` | Atomically increments `units_revision` in `meta` and returns the new revision value. |
| `crates/rebyte_storage/src/core/database/migration.rs` | 27 | `struct` | `SplitMigrationReport` | `pub` | Row-count and pruning summary returned by [`migrate_legacy_to_split`]. |
| `crates/rebyte_storage/src/core/database/migration.rs` | 38 | `fn` | `checkpoint_legacy_if_writable` | `private` |  |
| `crates/rebyte_storage/src/core/database/migration.rs` | 56 | `fn` | `table_columns` | `pub(super)` |  |
| `crates/rebyte_storage/src/core/database/migration.rs` | 71 | `fn` | `count_rows` | `private` |  |
| `crates/rebyte_storage/src/core/database/migration.rs` | 80 | `fn` | `copy_common_columns` | `pub(super)` |  |
| `crates/rebyte_storage/src/core/database/migration.rs` | 113 | `fn` | `detect_pruned_worktrees` | `private` |  |
| `crates/rebyte_storage/src/core/database/migration.rs` | 155 | `fn` | `verify_row_count` | `pub(super)` |  |
| `crates/rebyte_storage/src/core/database/migration.rs` | 177 | `fn` | `migrate_legacy_to_split` | `pub` | Losslessly migrates a legacy monolithic `rebyte.db` (and optional `trace.db`) into the split |
| `crates/rebyte_storage/src/core/database/migration.rs` | 246 | `fn` | `stage_split_migration` | `private` |  |
| `crates/rebyte_storage/src/core/database/paths.rs` | 14 | `fn` | `telemetry_db_path_for_state` | `pub` | Returns the `telemetry.db` sibling path paired with `state_db`. |
| `crates/rebyte_storage/src/core/database/paths.rs` | 22 | `fn` | `cache_db_path_for_state` | `pub` | Returns the `cache.db` sibling path paired with `state_db`. |
| `crates/rebyte_storage/src/core/database/paths.rs` | 26 | `fn` | `sibling_db_path` | `private` |  |
| `crates/rebyte_storage/src/core/database/paths.rs` | 41 | `fn` | `plain_sqlite_path` | `pub(crate)` | Converts a filesystem path into a plain SQLite path string, stripping any Windows `\\?\` prefix. |
| `crates/rebyte_storage/src/core/database/paths.rs` | 47 | `fn` | `build_readonly_sqlite_uri` | `pub(crate)` | Builds a cross-platform SQLite `file:...?mode=ro` URI for `ATTACH DATABASE`. |
| `crates/rebyte_storage/src/core/database/paths.rs` | 83 | `fn` | `snapshot_sqlite_file` | `pub` | Non-destructively snapshots an existing SQLite database (`src`, including any uncheckpointed |
| `crates/rebyte_storage/src/core/database/paths.rs` | 138 | `fn` | `migrating_temp_path` | `pub(super)` |  |
| `crates/rebyte_storage/src/core/database/paths.rs` | 146 | `fn` | `remove_sqlite_and_sidecars` | `pub(super)` |  |
| `crates/rebyte_storage/src/core/database/paths.rs` | 155 | `fn` | `publish_file` | `pub(super)` |  |
| `crates/rebyte_storage/src/core/database/trace_attach.rs` | 16 | `fn` | `attach_trace` | `pub` | Ensures the `telemetry` trace tables are attached (already attached by [`Self::open_rw`]). |
| `crates/rebyte_storage/src/core/database/trace_attach.rs` | 27 | `fn` | `attach_trace_ro` | `pub` | Returns `Ok(true)` when the `telemetry` trace tables are attached (already attached by |
| `crates/rebyte_storage/src/core/database/trace_attach.rs` | 32 | `fn` | `has_trace` | `pub` | Whether the `telemetry` schema with `call_trace` is attached. |
| `crates/rebyte_storage/src/core/database/worktrees.rs` | 11 | `struct` | `WorktreeRecord` | `pub` | Registered worktree session row (`worktrees`). |
| `crates/rebyte_storage/src/core/database/worktrees.rs` | 22 | `struct` | `Worktrees` | `pub` | Scoped handle for registered `worktrees` operations on a [`Database`]. |
| `crates/rebyte_storage/src/core/database/worktrees.rs` | 27 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/core/database/worktrees.rs` | 32 | `fn` | `upsert` | `pub` | Registers or refreshes one worktree session row in `worktrees`. |
| `crates/rebyte_storage/src/core/database/worktrees.rs` | 54 | `fn` | `list` | `pub` | Lists all registered worktrees ordered by `worktree ASC`. |
| `crates/rebyte_storage/src/core/database/worktrees.rs` | 79 | `fn` | `remove` | `pub` | Removes a worktree and its per-checkout cache rows (`functions`, `units`, |
| `crates/rebyte_storage/src/core/database/writer.rs` | 18 | `enum` | `WriterCommand` | `private` |  |
| `crates/rebyte_storage/src/core/database/writer.rs` | 23 | `fn` | `panic_payload_message` | `private` |  |
| `crates/rebyte_storage/src/core/database/writer.rs` | 35 | `struct` | `WriterHandle` | `pub` | Cloneable handle to the dedicated single-writer thread owning `rebyte.db`. |
| `crates/rebyte_storage/src/core/database/writer.rs` | 43 | `fn` | `spawn` | `pub` | Spawns a named background thread (`db-writer`) opening `db_path` in WAL read-write |
| `crates/rebyte_storage/src/core/database/writer.rs` | 112 | `fn` | `write` | `pub` | Executes a closure serially on the sole writer connection and returns its result. |
| `crates/rebyte_storage/src/core/database/writer.rs` | 137 | `fn` | `write_tx` | `pub` | Executes a closure inside an `IMMEDIATE` SQLite transaction on the sole writer thread. |
| `crates/rebyte_storage/src/core/database/writer.rs` | 146 | `fn` | `checkpoint_truncate` | `pub` | Runs `PRAGMA wal_checkpoint(TRUNCATE)` on the writer connection without shutting down. |
| `crates/rebyte_storage/src/core/database/writer.rs` | 154 | `fn` | `shutdown` | `pub` | Gracefully optimizes, checkpoints the WAL (`TRUNCATE`), exits the writer thread, and joins it. |
| `crates/rebyte_storage/src/core/hex/mod.rs` | 11 | `struct` | `HexAddrBuf` | `pub(crate)` | Stack-formatted canonical lowercase hex address (`0x...`) with zero heap allocation. |
| `crates/rebyte_storage/src/core/hex/mod.rs` | 18 | `fn` | `format` | `pub(crate)` | Formats `addr` identically to `format!("{addr:#x}")`. |
| `crates/rebyte_storage/src/core/hex/mod.rs` | 38 | `fn` | `as_str` | `pub(crate)` |  |
| `crates/rebyte_storage/src/core/hex/mod.rs` | 45 | `struct` | `BorrowedStr` | `pub(crate)` | Deserializes a JSON string as a zero-copy borrow when unescaped, falling back to owned `String` |
| `crates/rebyte_storage/src/core/hex/mod.rs` | 48 | `fn` | `as_str` | `pub(crate)` |  |
| `crates/rebyte_storage/src/core/hex/mod.rs` | 54 | `fn` | `deserialize` | `private` |  |
| `crates/rebyte_storage/src/core/hex/mod.rs` | 94 | `fn` | `format_hex_addr` | `pub` | Formats a virtual address in canonical lowercase hex (`0x14022e9e0`). |
| `crates/rebyte_storage/src/core/hex/mod.rs` | 99 | `fn` | `parse_hex_u64` | `pub` | Parses a `0x...` / `0X...` (or bare hex) string into `u64`. |
| `crates/rebyte_storage/src/core/hex/mod.rs` | 114 | `fn` | `format_canonical_hex_json_array` | `private` |  |
| `crates/rebyte_storage/src/core/hex/mod.rs` | 130 | `fn` | `encode_hex_list_json` | `pub(crate)` | Encodes a deduplicated, sorted list of virtual addresses as a JSON string array. |
| `crates/rebyte_storage/src/core/hex/mod.rs` | 144 | `fn` | `decode_hex_list_json` | `pub(crate)` | Decodes a JSON array of hex address strings into a sorted, deduplicated `Vec<u64>`. |
| `crates/rebyte_storage/src/core/schema/mod.rs` | 43 | `struct` | `SchemaTargets` | `pub(crate)` | Target schema versions for split database initialization/upgrade. |
| `crates/rebyte_storage/src/core/schema/mod.rs` | 49 | `fn` | `default` | `private` |  |
| `crates/rebyte_storage/src/core/schema/mod.rs` | 58 | `fn` | `pre_migration_backup_path` | `pub(crate)` | Computes the backup path `<db_path>.pre-v<target>.bak` (e.g., `telemetry.db.pre-v3.bak`). |
| `crates/rebyte_storage/src/core/schema/mod.rs` | 64 | `fn` | `table_exists_in` | `pub(crate)` |  |
| `crates/rebyte_storage/src/core/schema/mod.rs` | 72 | `fn` | `read_meta_u32` | `private` |  |
| `crates/rebyte_storage/src/core/schema/mod.rs` | 92 | `fn` | `write_meta_u32` | `private` |  |
| `crates/rebyte_storage/src/core/schema/mod.rs` | 107 | `fn` | `ensure_app_idle_timeout_seeded` | `private` |  |
| `crates/rebyte_storage/src/core/schema/mod.rs` | 135 | `fn` | `ensure_schema_with` | `pub(crate)` | Initializes or upgrades `state.db` (`main`), `telemetry.db` (`telemetry`), and `cache.db` |
| `crates/rebyte_storage/src/core/schema/mod.rs` | 357 | `fn` | `ensure_schema` | `pub(crate)` | Default production schema initialization with additive history migrations. |
| `crates/rebyte_storage/src/core/schema/mod.rs` | 369 | `fn` | `migrate_history` | `private` | Additive history migrations on `telemetry.db`: |
| `crates/rebyte_storage/src/error.rs` | 7 | `enum` | `Error` | `pub` | Errors produced by `rebyte_storage` operations. |
| `crates/rebyte_storage/src/error.rs` | 45 | `fn` | `from` | `private` |  |
| `crates/rebyte_storage/src/error.rs` | 58 | `fn` | `io_err` | `pub(crate)` | Wraps an `std::io::Error` with the associated path. |
| `crates/rebyte_storage/src/error.rs` | 66 | `fn` | `to_sql_i64` | `pub(crate)` | Converts a `u64` into SQLite's signed `i64`, rejecting values above `i64::MAX`. |
| `crates/rebyte_storage/src/error.rs` | 72 | `fn` | `from_sql_u64` | `pub(crate)` | Converts a non-negative SQLite `i64` into `u64`, rejecting negative values. |
| `crates/rebyte_storage/src/ghidra_db/build.rs` | 27 | `fn` | `build_ghidra_db` | `pub` | Builds the read-only Ghidra database permanently from the pinned Ghidra export folder |
| `crates/rebyte_storage/src/ghidra_db/build.rs` | 63 | `fn` | `ghidra_db_matches_pin` | `pub` | Returns `true` when `db_path` exists and its `meta` matches both `EXPORT_SCHEMA_VERSION` |
| `crates/rebyte_storage/src/ghidra_db/build.rs` | 87 | `fn` | `query_meta_if_table_exists` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/build.rs` | 100 | `fn` | `is_no_such_table_error` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/build.rs` | 108 | `fn` | `temp_build_path` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/build.rs` | 115 | `fn` | `read_text_unix` | `pub(super)` | Reads a UTF-8 file and normalizes CRLF/CR line endings to LF. |
| `crates/rebyte_storage/src/ghidra_db/build.rs` | 125 | `fn` | `parse_offset_u64` | `pub(super)` | Parses a decimal or `0x`-prefixed hexadecimal offset into `u64`. |
| `crates/rebyte_storage/src/ghidra_db/build.rs` | 135 | `fn` | `col_index` | `pub(super)` | Returns the 0-based column index of `name` in a tab-separated header line. |
| `crates/rebyte_storage/src/ghidra_db/build.rs` | 140 | `fn` | `split_tsv_cells` | `pub(super)` | Extracts up to `N` tab-separated columns from `line` in one pass without heap allocation. |
| `crates/rebyte_storage/src/ghidra_db/build.rs` | 161 | `fn` | `build_ghidra_db_into` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/classes.rs` | 14 | `fn` | `insert_vtables` | `pub(super)` | Inserts class vtables and their slot rows from `vtables.tsv`. |
| `crates/rebyte_storage/src/ghidra_db/classes.rs` | 99 | `fn` | `insert_rtti_classes` | `pub(super)` | Inserts RTTI class metadata rows from `rtti-classes.tsv`. |
| `crates/rebyte_storage/src/ghidra_db/classes.rs` | 164 | `fn` | `insert_rtti_tree` | `pub(super)` | Inserts indented class-hierarchy lines from `rtti-tree.txt`. |
| `crates/rebyte_storage/src/ghidra_db/functions.rs` | 14 | `fn` | `insert_functions` | `pub(super)` | Inserts function metadata rows from `functions.tsv` and returns referenced `.c` file paths. |
| `crates/rebyte_storage/src/ghidra_db/functions.rs` | 79 | `fn` | `attach_pseudo_c` | `pub(super)` | Extracts `// ---- ... \| VA 0x<hex> \|` blocks from each `.c` file once and stores them in |
| `crates/rebyte_storage/src/ghidra_db/functions.rs` | 106 | `fn` | `split_pseudo_c_blocks` | `pub(crate)` | Splits one decompiled `.c` file into `(va, trimmed_block)` pairs using `// ---- ` boundaries. |
| `crates/rebyte_storage/src/ghidra_db/functions.rs` | 131 | `fn` | `insert_callgraph` | `pub(super)` | Populates `callees` edges and `functions.callers_count` from `callgraph-functions.tsv`. |
| `crates/rebyte_storage/src/ghidra_db/functions.rs` | 189 | `fn` | `insert_data_references` | `pub(super)` | Inserts function-to-referrer edges from `data-references.tsv` into `data_references`. |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 15 | `fn` | `transfer_helper_type` | `private` | Known serialization transfer helpers -> inferred C++ field type. |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 26 | `struct` | `ExtractedSqf` | `pub(crate)` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 39 | `fn` | `extract_sqf_commands` | `pub(crate)` | Parses `NularOperator`/`UnaryOperator`/`BinaryOperator` constructor invocations out of pseudo-C. |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 65 | `fn` | `parse_sqf_args` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 114 | `struct` | `ExtractedField` | `pub(crate)` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 125 | `fn` | `extract_serialization_fields` | `pub(crate)` | Extracts `(class_name, offset, field_name, field_type)` tuples by tracking local `RStringB` |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 195 | `fn` | `find_fun_call` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 207 | `fn` | `extract_call_args` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 252 | `fn` | `resolve_string_arg` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 263 | `fn` | `unescape_c_string` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 288 | `fn` | `parse_fun_va` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 302 | `fn` | `parse_dat_va` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 316 | `fn` | `normalize_var_ref` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 341 | `fn` | `parse_this_offset_expr` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_patterns.rs` | 347 | `fn` | `is_plausible_field_name` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_pseudoc.rs` | 24 | `fn` | `mine_pseudoc_tables` | `pub(crate)` | Runs all pseudo-C static miners in a single streaming read pass over `functions` + |
| `crates/rebyte_storage/src/ghidra_db/mining_pseudoc.rs` | 129 | `struct` | `ComputedMetrics` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_pseudoc.rs` | 142 | `fn` | `compute_metrics` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_pseudoc.rs` | 233 | `fn` | `collect_this_offsets` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_pseudoc.rs` | 248 | `fn` | `parse_leading_u64` | `pub(super)` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 18 | `fn` | `strings_for_function` | `pub` | Lists all strings referenced by function `address` along with each string's total |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 47 | `fn` | `all_unique_function_strings` | `pub` | Loads every `(function_va, string_text)` pair where the string is referenced by exactly |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 72 | `fn` | `sqf_commands_for_handler` | `pub` | Lists all SQF command registrations handled by `handler_va`. |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 88 | `fn` | `all_sqf_commands` | `pub` | Loads every SQF command registration in `ghidra.sqf_commands`. |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 102 | `fn` | `all_rtti_lambdas` | `pub` | Loads every parsed RTTI lambda/local-class enclosing C++ signature. |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 115 | `fn` | `rtti_lambdas_for_class` | `pub` | Lists parsed RTTI lambda enclosing C++ signatures belonging to `enclosing_class`. |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 129 | `fn` | `extracted_fields_for_class` | `pub` | Lists deterministically extracted serialization/config fields for `class_name`. |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 159 | `fn` | `function_metrics` | `pub` | Looks up precomputed structural complexity metrics for `address`. |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 180 | `fn` | `all_function_metrics` | `pub` | Loads precomputed complexity metrics for all functions in `analysis.db`. |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 199 | `fn` | `inlined_runs_for_function` | `pub` | Lists inlined primitive pattern counts for `function_va`. |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 220 | `fn` | `collect_sqf_rows` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 244 | `fn` | `collect_lambda_rows` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_queries.rs` | 258 | `fn` | `row_to_metrics` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_rtti.rs` | 12 | `fn` | `parse_direct_bases` | `pub(crate)` | Splits a comma-separated `direct_bases` string at top-level commas (outside `<...>`). |
| `crates/rebyte_storage/src/ghidra_db/mining_rtti.rs` | 39 | `fn` | `mine_rtti_tables` | `pub(crate)` | Computes transitive RTTI inheritance pairs `(class_name, ancestor_name, depth)` and extracts |
| `crates/rebyte_storage/src/ghidra_db/mining_rtti.rs` | 112 | `struct` | `ParsedLambdaDescriptor` | `pub(crate)` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_rtti.rs` | 123 | `fn` | `parse_rtti_lambda_descriptor` | `pub(crate)` | Extracts the normalized C++ enclosing method signature from a Ghidra-demangled RTTI lambda or |
| `crates/rebyte_storage/src/ghidra_db/mining_rtti.rs` | 156 | `fn` | `normalize_sig_spaces` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_rtti.rs` | 199 | `fn` | `extract_enclosing_class` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/mining_strings.rs` | 15 | `fn` | `insert_strings` | `pub(super)` | Imports `strings.tsv` (when present in `export_dir`) into `strings` and `string_refs`, |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 16 | `struct` | `Ghidra` | `pub` | Scoped read-only query handle against attached `ghidra.*` tables. |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 21 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 25 | `fn` | `has_split_pseudoc` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 32 | `fn` | `function` | `pub` | Looks up one function row from the attached read-only `ghidra.functions` table |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 66 | `fn` | `pseudo_c` | `pub` | Looks up only `pseudo_c` for one address from attached `ghidra.function_pseudoc` |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 81 | `fn` | `pseudo_c_batch` | `pub` | Batch-fetches `address -> pseudo_c` for `addresses` from attached `ghidra.function_pseudoc` |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 108 | `fn` | `callees` | `pub` | Returns sorted callee addresses for `caller_address` from attached `ghidra.callees`. |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 126 | `fn` | `vtables_for_class` | `pub` | Returns all vtables (with slots sorted by `slot`) for `class_name` from `ghidra.vtables`, |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 139 | `fn` | `vtable_class_by_va` | `pub` | Resolves `class_name` by `vftable_va` from attached `ghidra.vtables`. |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 152 | `fn` | `rtti_class` | `pub` | Looks up one RTTI class row from attached `ghidra.rtti_classes`. |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 178 | `fn` | `all_rtti_direct_bases` | `pub` | Loads all `(class_name, direct_bases)` rows from attached `ghidra.rtti_classes`. |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 191 | `fn` | `rtti_tree` | `pub` | Loads all lines from attached `ghidra.rtti_tree` in line order. |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 208 | `fn` | `data_references` | `pub` | Lists sorted referrer VAs for `function_va` from attached `ghidra.data_references`. |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 228 | `fn` | `all_function_meta` | `pub` | Loads lightweight metadata (without `pseudo_c`) for all functions in `ghidra.functions`. |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 252 | `fn` | `all_callees` | `pub` | Loads all `(caller_address, callee_address)` edges from attached `ghidra.callees`. |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 270 | `fn` | `all_vtables` | `pub` | Loads all vtables (with slots ordered by `slot`) from attached `ghidra.vtables`, |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 283 | `fn` | `vtable_map_by_va` | `pub` | Builds `vftable_va -> class_name` from attached `ghidra.vtables` (ordered by `id ASC` |
| `crates/rebyte_storage/src/ghidra_db/queries.rs` | 300 | `fn` | `collect_vtables_linear` | `private` |  |
| `crates/rebyte_storage/src/ghidra_db/rows.rs` | 5 | `struct` | `GhidraFunctionRow` | `pub` | Row from the Ghidra `functions` table (including `pseudo_c`). |
| `crates/rebyte_storage/src/ghidra_db/rows.rs` | 20 | `struct` | `GhidraFunctionMeta` | `pub` | Lightweight metadata row from `ghidra.functions` (omits `pseudo_c` for bulk loads). |
| `crates/rebyte_storage/src/ghidra_db/rows.rs` | 34 | `struct` | `GhidraVtableSlot` | `pub` | One slot in a class vtable (`ghidra.vtable_slots`). |
| `crates/rebyte_storage/src/ghidra_db/rows.rs` | 43 | `struct` | `GhidraVtable` | `pub` | One class vtable (`ghidra.vtables` joined with `ghidra.vtable_slots`). |
| `crates/rebyte_storage/src/ghidra_db/rows.rs` | 54 | `struct` | `GhidraRttiClass` | `pub` | Row from `ghidra.rtti_classes`. |
| `crates/rebyte_storage/src/ghidra_db/rows.rs` | 67 | `struct` | `GhidraRttiTreeLine` | `pub` | Row from `ghidra.rtti_tree`. |
| `crates/rebyte_storage/src/ghidra_db/rows.rs` | 75 | `struct` | `GhidraStringRef` | `pub` | One string referenced by a function in `analysis.db` (`strings` joined with `string_refs`). |
| `crates/rebyte_storage/src/ghidra_db/rows.rs` | 84 | `struct` | `GhidraSqfCommand` | `pub` | One SQF scripting command registration mined from `InitModuleGameState*` (`sqf_commands`). |
| `crates/rebyte_storage/src/ghidra_db/rows.rs` | 98 | `struct` | `GhidraRttiLambda` | `pub` | One parsed enclosing C++ method signature mined from an RTTI lambda/local-class descriptor. |
| `crates/rebyte_storage/src/ghidra_db/rows.rs` | 108 | `struct` | `GhidraExtractedField` | `pub` | One deterministically extracted serialization/config field offset binding (`extracted_fields`). |
| `crates/rebyte_storage/src/ghidra_db/rows.rs` | 120 | `struct` | `GhidraFunctionMetrics` | `pub` | Precomputed structural complexity metrics for one function (`function_metrics`). |
| `crates/rebyte_storage/src/ghidra_db/rows.rs` | 135 | `struct` | `GhidraBuildStats` | `pub` | Summary statistics returned by [`super::build_ghidra_db`]. |
| `crates/rebyte_storage/src/oplog/apply.rs` | 17 | `fn` | `rebuild` | `pub(crate)` | Clears the state tables and replays every stored operation in apply order. |
| `crates/rebyte_storage/src/oplog/apply.rs` | 50 | `fn` | `apply` | `pub(crate)` | Applies one operation on top of the current state. |
| `crates/rebyte_storage/src/oplog/apply.rs` | 363 | `fn` | `state_id` | `pub(crate)` | Id of a data state: SHA-256 hex of its sorted version vector. |
| `crates/rebyte_storage/src/oplog/apply.rs` | 370 | `fn` | `member` | `private` |  |
| `crates/rebyte_storage/src/oplog/apply.rs` | 382 | `fn` | `owner_count` | `private` |  |
| `crates/rebyte_storage/src/oplog/apply.rs` | 390 | `fn` | `upsert_peer` | `private` |  |
| `crates/rebyte_storage/src/oplog/apply.rs` | 402 | `fn` | `claim_clash` | `private` | Another owner's claim on an overlapping range of the same area. A wildcard claim |
| `crates/rebyte_storage/src/oplog/keys.rs` | 13 | `struct` | `PeerId` | `pub` | Public key of a peer; the author field of every operation. |
| `crates/rebyte_storage/src/oplog/keys.rs` | 17 | `fn` | `to_hex` | `pub` | Lowercase hex of the 32 key bytes. |
| `crates/rebyte_storage/src/oplog/keys.rs` | 22 | `fn` | `from_hex` | `pub` | Parses 64 hex characters. |
| `crates/rebyte_storage/src/oplog/keys.rs` | 30 | `fn` | `verify` | `pub(crate)` |  |
| `crates/rebyte_storage/src/oplog/keys.rs` | 40 | `fn` | `fmt` | `private` |  |
| `crates/rebyte_storage/src/oplog/keys.rs` | 46 | `struct` | `PeerKey` | `pub` | Secret signing key of the local peer. The 32-byte seed is also the network identity. |
| `crates/rebyte_storage/src/oplog/keys.rs` | 52 | `fn` | `generate` | `pub` | Generates a fresh key from the operating system's random source. |
| `crates/rebyte_storage/src/oplog/keys.rs` | 60 | `fn` | `from_seed` | `pub` | Builds the key from its 32-byte seed. |
| `crates/rebyte_storage/src/oplog/keys.rs` | 67 | `fn` | `seed` | `pub` | The 32-byte seed, as stored in `peer.key`. |
| `crates/rebyte_storage/src/oplog/keys.rs` | 72 | `fn` | `id` | `pub` | The public half of this key. |
| `crates/rebyte_storage/src/oplog/keys.rs` | 76 | `fn` | `sign` | `pub(crate)` |  |
| `crates/rebyte_storage/src/oplog/keys.rs` | 81 | `fn` | `load_or_create` | `pub` | Loads the seed at `path`, or creates the file with a new key when it is missing. |
| `crates/rebyte_storage/src/oplog/keys.rs` | 105 | `fn` | `restrict_permissions` | `private` |  |
| `crates/rebyte_storage/src/oplog/keys.rs` | 112 | `fn` | `restrict_permissions` | `private` |  |
| `crates/rebyte_storage/src/oplog/keys.rs` | 116 | `fn` | `decode_hex` | `pub(crate)` |  |
| `crates/rebyte_storage/src/oplog/op.rs` | 12 | `struct` | `Hlc` | `pub` | Hybrid logical clock value: wall-clock milliseconds in the high 48 bits, a counter in the low 16. |
| `crates/rebyte_storage/src/oplog/op.rs` | 16 | `fn` | `next` | `pub` | Next clock value after `last`, never behind the wall clock `now_ms`. |
| `crates/rebyte_storage/src/oplog/op.rs` | 21 | `fn` | `millis` | `pub` | Wall-clock milliseconds since the Unix epoch encoded in this value. |
| `crates/rebyte_storage/src/oplog/op.rs` | 28 | `enum` | `Role` | `pub` | Permission level of a peer. |
| `crates/rebyte_storage/src/oplog/op.rs` | 37 | `fn` | `as_str` | `pub` | Stored lowercase name. |
| `crates/rebyte_storage/src/oplog/op.rs` | 45 | `fn` | `parse` | `pub` | Role from its stored lowercase name. |
| `crates/rebyte_storage/src/oplog/op.rs` | 56 | `enum` | `OpBody` | `pub` | Typed content of one operation. Every change to shared project data is one of these. |
| `crates/rebyte_storage/src/oplog/op.rs` | 138 | `fn` | `kind` | `pub` | Short stable name stored in `ops.kind` for queries and logs. |
| `crates/rebyte_storage/src/oplog/op.rs` | 162 | `struct` | `PlantedBug` | `pub` | One self-test mutation: replace `old` with `new` in `class`'s source of `address`. |
| `crates/rebyte_storage/src/oplog/op.rs` | 171 | `struct` | `Op` | `pub` | A signed operation as stored in `ops` and sent between peers. |
| `crates/rebyte_storage/src/oplog/op.rs` | 197 | `fn` | `sign` | `pub` | Signs a new operation with `key`. |
| `crates/rebyte_storage/src/oplog/op.rs` | 210 | `fn` | `verify` | `pub` | True when `signature` is the author's signature over the other fields. |
| `crates/rebyte_storage/src/oplog/op.rs` | 216 | `fn` | `order_key` | `pub` | Total apply order shared by every peer. |
| `crates/rebyte_storage/src/oplog/op.rs` | 221 | `fn` | `encode` | `pub` | Wire encoding of the whole operation. |
| `crates/rebyte_storage/src/oplog/op.rs` | 226 | `fn` | `decode` | `pub` | Decodes [`Op::encode`] output. |
| `crates/rebyte_storage/src/oplog/op.rs` | 231 | `fn` | `signing_bytes` | `private` |  |
| `crates/rebyte_storage/src/oplog/op.rs` | 237 | `fn` | `encode` | `pub(crate)` |  |
| `crates/rebyte_storage/src/oplog/op.rs` | 241 | `fn` | `decode` | `pub(crate)` |  |
| `crates/rebyte_storage/src/oplog/schema.rs` | 107 | `fn` | `is_current` | `pub(crate)` | True when the stored state version matches, so schema setup can take its fast path. |
| `crates/rebyte_storage/src/oplog/schema.rs` | 112 | `fn` | `ensure` | `pub(crate)` | Creates `ops` and the state tables; drops and rebuilds the state when its version changed. |
| `crates/rebyte_storage/src/oplog/schema.rs` | 137 | `fn` | `clear_state` | `pub(crate)` | Empties every state table before a full replay. |
| `crates/rebyte_storage/src/oplog/schema.rs` | 144 | `fn` | `stored_state_version` | `private` |  |
| `crates/rebyte_storage/src/oplog/state.rs` | 13 | `struct` | `PeerRecord` | `pub` | Peer membership row. |
| `crates/rebyte_storage/src/oplog/state.rs` | 22 | `struct` | `LogClaim` | `pub` | Claim row derived from the log. |
| `crates/rebyte_storage/src/oplog/state.rs` | 33 | `struct` | `LogWaiver` | `pub` | Waiver row derived from the log. |
| `crates/rebyte_storage/src/oplog/state.rs` | 44 | `struct` | `LogClass` | `pub` | A declared class: `stem` names its source file, `class` is the class name. |
| `crates/rebyte_storage/src/oplog/state.rs` | 52 | `struct` | `LogFunction` | `pub` | A function's class placement and size. |
| `crates/rebyte_storage/src/oplog/state.rs` | 61 | `struct` | `LogVerdict` | `pub` | Verdict recorded for a function at one source hash. |
| `crates/rebyte_storage/src/oplog/state.rs` | 70 | `fn` | `peers` | `pub` | Every peer ever added, active or not. |
| `crates/rebyte_storage/src/oplog/state.rs` | 90 | `fn` | `claims` | `pub` | All claims, ordered by area then range. |
| `crates/rebyte_storage/src/oplog/state.rs` | 111 | `fn` | `waivers` | `pub` | All waivers, ordered by address. |
| `crates/rebyte_storage/src/oplog/state.rs` | 133 | `fn` | `classes` | `pub` | Every class in the log, sorted by area then stem. |
| `crates/rebyte_storage/src/oplog/state.rs` | 149 | `fn` | `functions` | `pub` | Every function's class placement and size, sorted by address. |
| `crates/rebyte_storage/src/oplog/state.rs` | 167 | `fn` | `verdicts` | `pub` | Every recorded verdict as `(address, source hash, verdict)`, oldest first per address. |
| `crates/rebyte_storage/src/oplog/state.rs` | 194 | `fn` | `verdict` | `pub` | Verdict recorded for `address` at `source_hash`. |
| `crates/rebyte_storage/src/oplog/state.rs` | 215 | `fn` | `config` | `pub` | Raw encoded value of a project configuration key. |
| `crates/rebyte_storage/src/oplog/state.rs` | 228 | `fn` | `configs` | `pub` | Every project configuration key with its raw encoded value, sorted by key. |
| `crates/rebyte_storage/src/oplog/state.rs` | 238 | `fn` | `pins` | `pub` | All pins as `(name, digest)`, sorted by name. |
| `crates/rebyte_storage/src/oplog/state.rs` | 248 | `fn` | `planted_bugs` | `pub` | All planted bugs, in the order they were added. |
| `crates/rebyte_storage/src/oplog/store.rs` | 18 | `struct` | `RemoteSummary` | `pub` | Result of [`OpLog::insert_remote`]. |
| `crates/rebyte_storage/src/oplog/store.rs` | 27 | `struct` | `RejectedOp` | `pub` | An operation the rules rejected, with the reason every peer computes. |
| `crates/rebyte_storage/src/oplog/store.rs` | 36 | `struct` | `OpLog` | `pub` | Scoped handle over the `ops` table and the `log_*` state it derives. |
| `crates/rebyte_storage/src/oplog/store.rs` | 41 | `fn` | `new` | `pub(crate)` |  |
| `crates/rebyte_storage/src/oplog/store.rs` | 48 | `fn` | `append` | `pub` | Signs `body` as the next operation of `key` and applies it. |
| `crates/rebyte_storage/src/oplog/store.rs` | 72 | `fn` | `insert_remote` | `pub` | Stores operations received from another peer and applies them. |
| `crates/rebyte_storage/src/oplog/store.rs` | 132 | `fn` | `rebuild` | `pub` | Clears and replays the whole state from `ops`. |
| `crates/rebyte_storage/src/oplog/store.rs` | 137 | `fn` | `version_vector` | `pub` | Highest `seq` held per author. |
| `crates/rebyte_storage/src/oplog/store.rs` | 154 | `fn` | `ops_after` | `pub` | Operations this peer holds that a peer at `known` lacks, per author in `seq` order. |
| `crates/rebyte_storage/src/oplog/store.rs` | 175 | `fn` | `op_count` | `pub` | Number of operations held. |
| `crates/rebyte_storage/src/oplog/store.rs` | 184 | `fn` | `state_id` | `pub` | Id of the current data state (SHA-256 of the version vector). |
| `crates/rebyte_storage/src/oplog/store.rs` | 190 | `fn` | `stamp` | `pub` | Changes whenever an operation is added: the operation count and the data state id. |
| `crates/rebyte_storage/src/oplog/store.rs` | 200 | `fn` | `data_vector` | `pub` | The version vector without each author's trailing `state.mark` operations: marking a |
| `crates/rebyte_storage/src/oplog/store.rs` | 225 | `fn` | `data_state_id` | `pub` | Id of the current data state: the id a commit trailer gets now. |
| `crates/rebyte_storage/src/oplog/store.rs` | 232 | `fn` | `mark_state` | `pub` | Makes the current data state resolvable by every peer and returns its id. Appends a |
| `crates/rebyte_storage/src/oplog/store.rs` | 242 | `fn` | `resolve_state` | `pub` | Version vector of a data state recorded by `state.mark`. |
| `crates/rebyte_storage/src/oplog/store.rs` | 259 | `fn` | `snapshot_at` | `pub` | An in-memory database holding only the operations inside `vector`, with state rebuilt. |
| `crates/rebyte_storage/src/oplog/store.rs` | 267 | `fn` | `snapshot_to` | `pub` | Writes a new `rebyte.db` at `path` holding only the operations inside `vector`, with |
| `crates/rebyte_storage/src/oplog/store.rs` | 275 | `fn` | `copy_into` | `private` |  |
| `crates/rebyte_storage/src/oplog/store.rs` | 290 | `fn` | `rejected` | `pub` | Operations the rules rejected, in apply order. |
| `crates/rebyte_storage/src/oplog/store.rs` | 308 | `fn` | `row_to_op` | `pub(crate)` |  |
| `crates/rebyte_storage/src/oplog/store.rs` | 322 | `fn` | `peer_from_row` | `pub(super)` |  |
| `crates/rebyte_storage/src/oplog/store.rs` | 330 | `fn` | `insert_row` | `private` |  |
| `crates/rebyte_storage/src/oplog/store.rs` | 345 | `fn` | `set_outcome` | `private` |  |
| `crates/rebyte_storage/src/oplog/store.rs` | 362 | `fn` | `max_seq` | `private` |  |
| `crates/rebyte_storage/src/oplog/store.rs` | 371 | `fn` | `load_op` | `private` |  |
| `crates/rebyte_storage/src/oplog/store.rs` | 379 | `fn` | `newest_key` | `private` |  |
