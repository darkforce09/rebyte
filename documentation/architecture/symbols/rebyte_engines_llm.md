# Symbols — `rebyte_engines_llm`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/engines/llm/call_log/mod.rs` | 14 | `fn` | `py_round_int` | `pub` | Rounds `value` to the nearest integer using round-half-to-even ties. |
| `crates/rebyte/src/engines/llm/call_log/mod.rs` | 28 | `fn` | `parse_opt_f64` | `private` |  |
| `crates/rebyte/src/engines/llm/call_log/mod.rs` | 38 | `fn` | `record` | `pub` | Inserts one call record and its texts into the workspace `rebyte.db` and `trace.db`. |
| `crates/rebyte/src/engines/llm/call_log/mod.rs` | 47 | `fn` | `insert_call_row` | `pub` | Inserts one call record into an explicit database path via the sole writer or direct WAL, |
| `crates/rebyte/src/engines/llm/call_log/mod.rs` | 67 | `fn` | `checker_digest_for` | `pub` | Digest of the checker that wrote the newest cached verdict for `address`, read from |
| `crates/rebyte/src/engines/llm/call_log/mod.rs` | 80 | `fn` | `log_call` | `pub` | Builds a [`CallRecord`] populated with unit, function, stage label, attempt, model, usage, |
| `crates/rebyte/src/engines/llm/call_log/record.rs` | 12 | `struct` | `CallTexts` | `pub` | Texts of one call, stored in `trace.db`; `None` (or empty) texts are not stored. |
| `crates/rebyte/src/engines/llm/call_log/record.rs` | 25 | `fn` | `to_traces` | `pub` | The non-empty texts as trace rows, in kind order. |
| `crates/rebyte/src/engines/llm/call_log/record.rs` | 48 | `struct` | `CallRecord` | `pub` | Typed model-call log row inserted into the SQLite `calls` table with its texts. |
| `crates/rebyte/src/engines/llm/call_log/record.rs` | 92 | `fn` | `to_i64` | `private` |  |
| `crates/rebyte/src/engines/llm/call_log/record.rs` | 96 | `fn` | `finite` | `private` |  |
| `crates/rebyte/src/engines/llm/call_log/record.rs` | 101 | `fn` | `clipped_error` | `pub(super)` | The first `ERROR_TEXT_CHARS` characters of an error reply. |
| `crates/rebyte/src/engines/llm/call_log/record.rs` | 106 | `fn` | `to_storage` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/catalog/default_ladders.rs` | 20 | `fn` | `step` | `private` |  |
| `crates/rebyte/src/engines/llm/catalog/default_ladders.rs` | 33 | `fn` | `below` | `private` | A step for functions below `max_bytes`. |
| `crates/rebyte/src/engines/llm/catalog/default_ladders.rs` | 38 | `fn` | `any` | `private` | A step for functions of every size. |
| `crates/rebyte/src/engines/llm/catalog/default_ladders.rs` | 44 | `fn` | `ladder` | `private` | Ladder with the shared stage switches: pattern stage with clones, every candidate check, |
| `crates/rebyte/src/engines/llm/catalog/default_ladders.rs` | 72 | `fn` | `default_pipeline` | `pub` | The compiled default ladders and default ladder name. |
| `crates/rebyte/src/engines/llm/catalog/error.rs` | 7 | `enum` | `CatalogError` | `pub` | A model reference or ladder that does not match the compiled catalog. |
| `crates/rebyte/src/engines/llm/catalog/error.rs` | 45 | `fn` | `list_or_none` | `private` |  |
| `crates/rebyte/src/engines/llm/catalog/error.rs` | 58 | `fn` | `from` | `private` |  |
| `crates/rebyte/src/engines/llm/catalog/ids.rs` | 11 | `enum` | `ProviderId` | `pub` | A backend that serves model calls. |
| `crates/rebyte/src/engines/llm/catalog/ids.rs` | 30 | `fn` | `as_str` | `pub` | Stable string id (`claude`, `agy`, `muse`, `muse-api`, `gemini-api`). |
| `crates/rebyte/src/engines/llm/catalog/ids.rs` | 41 | `fn` | `parse` | `pub` | Parses a stable string id. |
| `crates/rebyte/src/engines/llm/catalog/ids.rs` | 46 | `fn` | `defaults` | `pub` | The provider's own overrides of the global defaults. |
| `crates/rebyte/src/engines/llm/catalog/ids.rs` | 51 | `fn` | `models` | `pub` | The provider's compiled model table. |
| `crates/rebyte/src/engines/llm/catalog/ids.rs` | 56 | `fn` | `model` | `pub` | Looks up a model of this provider by catalog name. |
| `crates/rebyte/src/engines/llm/catalog/ids.rs` | 62 | `fn` | `fmt` | `private` |  |
| `crates/rebyte/src/engines/llm/catalog/ids.rs` | 69 | `enum` | `Effort` | `pub` | Reasoning level of one call. |
| `crates/rebyte/src/engines/llm/catalog/ids.rs` | 82 | `fn` | `as_str` | `pub` | Stable string form (`low`, `medium`, `high`, `xhigh`, `max`). |
| `crates/rebyte/src/engines/llm/catalog/ids.rs` | 93 | `fn` | `parse` | `pub` | Parses a stable string form. |
| `crates/rebyte/src/engines/llm/catalog/ids.rs` | 99 | `fn` | `fmt` | `private` |  |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 23 | `struct` | `LadderStep` | `pub` | One model step of a ladder. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 42 | `fn` | `applies_to` | `pub` | Whether the step applies to a function of `size` bytes (ignoring difficulty filters). |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 47 | `fn` | `applies_to_with_difficulty` | `pub` | Whether the step applies to a function of `size` bytes and optional static `difficulty`. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 61 | `fn` | `sizes_disjoint` | `private` | Whether no function size lies in both steps' ranges. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 72 | `struct` | `HeaderStage` | `pub` | Model and tries of the class-header stage. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 79 | `struct` | `AgentStage` | `pub` | Tool-using agent stage after the last step. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 87 | `struct` | `Ladder` | `pub` | One named ladder with every model resolved. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 103 | `fn` | `label_steps` | `private` | Gives each step its stored label. Steps are numbered in order, except that a step whose |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 113 | `fn` | `model_at` | `private` |  |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 123 | `fn` | `from_spec` | `pub` | Builds ladder `name` from its manifest entry, validating every model and count. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 218 | `fn` | `single_model` | `pub` | One step of `model` for every size, with `model` also writing headers and driving the |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 249 | `fn` | `steps_for_size` | `pub` | The steps that apply to a function of `size` bytes, in ladder order. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 255 | `fn` | `steps_for_target` | `pub` | The steps that apply to a function of `size` bytes and optional static `difficulty`, |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 272 | `fn` | `first_model` | `pub` | Model of the first step, which names the provider a run starts on. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 278 | `fn` | `ladders` | `pub` | Every ladder of `pipeline`, sorted by name. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 292 | `fn` | `ladder` | `pub` | Ladder `name` of `pipeline`, or its default ladder when `name` is `None`. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 304 | `fn` | `unknown_ladder` | `private` |  |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 315 | `struct` | `LadderSelection` | `pub` | The ladder a command asked for: a named ladder (the local default when neither field |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 329 | `fn` | `resolve` | `pub` | The selected ladder, every model checked against the catalog. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 362 | `fn` | `resolve_active` | `pub` | The selected ladder from the active checkout's local ladders. |
| `crates/rebyte/src/engines/llm/catalog/ladder.rs` | 369 | `fn` | `active_pipeline` | `pub` | The active checkout's local ladders, or the compiled default ladders when its |
| `crates/rebyte/src/engines/llm/catalog/model.rs` | 14 | `struct` | `Model` | `pub` | One model of a provider's compiled table. |
| `crates/rebyte/src/engines/llm/catalog/model.rs` | 27 | `fn` | `effort_tuning` | `pub` | The overrides of `effort`, or `None` when the model does not support it. |
| `crates/rebyte/src/engines/llm/catalog/model.rs` | 35 | `fn` | `effort_names` | `pub` | Supported efforts in table order. |
| `crates/rebyte/src/engines/llm/catalog/model.rs` | 45 | `struct` | `ModelRef` | `pub` | A validated `provider/model[:effort]` reference into the catalog. |
| `crates/rebyte/src/engines/llm/catalog/model.rs` | 54 | `fn` | `parse` | `pub` | Parses `provider/model[:effort]`, checking each part against the catalog. |
| `crates/rebyte/src/engines/llm/catalog/model.rs` | 98 | `fn` | `backend_model` | `pub` | The model string the provider's adapter receives: the backend id with the effort |
| `crates/rebyte/src/engines/llm/catalog/model.rs` | 104 | `fn` | `from_backend` | `pub` | The catalog reference `provider` sends as `backend_model`. A string outside the catalog |
| `crates/rebyte/src/engines/llm/catalog/model.rs` | 124 | `fn` | `quota_group` | `pub` | Name of the quota group whose failures pause this model's calls. |
| `crates/rebyte/src/engines/llm/catalog/model.rs` | 130 | `fn` | `interned_model` | `private` | A model outside the catalog whose name and backend id are `backend_id`. |
| `crates/rebyte/src/engines/llm/catalog/model.rs` | 148 | `fn` | `fmt` | `private` |  |
| `crates/rebyte/src/engines/llm/catalog/resolve.rs` | 11 | `fn` | `layers` | `private` | The layers of `model_ref` above [`GLOBAL`], lowest first. |
| `crates/rebyte/src/engines/llm/catalog/resolve.rs` | 25 | `fn` | `resolve` | `pub` | Resolves the settings of `model_ref`; a later layer wins. |
| `crates/rebyte/src/engines/llm/catalog/resolve.rs` | 32 | `fn` | `resolve_with_sources` | `pub` | Resolves the settings of `model_ref` and the layer each field came from. |
| `crates/rebyte/src/engines/llm/catalog/resolve.rs` | 45 | `fn` | `sha256` | `pub` | SHA-256 of the profile's JSON form as lowercase hex. Prompt fields contribute the |
| `crates/rebyte/src/engines/llm/catalog/resolve.rs` | 51 | `fn` | `quota_group_name` | `pub(super)` | Name of the quota group `group` stands for under `provider`. |
| `crates/rebyte/src/engines/llm/catalog/resolve.rs` | 60 | `fn` | `backend_quota_group` | `pub` | Quota group of the catalog model `provider` sends as `backend_model`; a model string outside |
| `crates/rebyte/src/engines/llm/catalog/tuning.rs` | 16 | `enum` | `Layer` | `pub` | Catalog layer that supplied a resolved value; later layers win. |
| `crates/rebyte/src/engines/llm/catalog/tuning.rs` | 25 | `fn` | `as_str` | `pub` | Lowercase name of the layer. |
| `crates/rebyte/src/engines/llm/catalog/tuning.rs` | 37 | `struct` | `FieldSource` | `pub` | One resolved field with the layer it came from. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 12 | `struct` | `PromptRef` | `pub` | Handle to a prompt constant compiled into the binary. Serialises as its name and the |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 19 | `fn` | `text_sha256` | `pub` | SHA-256 of the prompt text as lowercase hex. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 25 | `fn` | `serialize` | `private` |  |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 87 | `enum` | `OutputCap` | `pub` | Cap on reply tokens sent with the request. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 96 | `enum` | `ToolGuard` | `pub` | Reply-format guard appended after the prompt. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 108 | `enum` | `SystemPlacement` | `pub` | Where the system prompt travels. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 118 | `enum` | `PromptCache` | `pub` | Lifetime the backend keeps a cached prompt prefix. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 127 | `enum` | `HeaderCompaction` | `pub` | When the class header on the function page is cut down to the parts the function uses. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 138 | `struct` | `Examples` | `pub` | Few-shot examples of verified functions added to the function page. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 153 | `enum` | `RetryStyle` | `pub` | What a retry inside one step sends. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 162 | `struct` | `Clips` | `pub` | Character limits of the texts quoted back to the model. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 174 | `enum` | `SessionMode` | `pub` | How a conversation continues across turns. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 188 | `enum` | `WarmSession` | `pub` | Reuse of one session for consecutive first tries of sibling functions in a unit |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 204 | `enum` | `ChildPool` | `pub` | Live backend processes kept between turns so a continued session skips the process start. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 214 | `enum` | `QuotaGroup` | `pub` | Pool whose consecutive failures pause all calls that share it. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 223 | `enum` | `Concurrency` | `pub` | Number of calls to one provider allowed in flight at once. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 231 | `enum` | `RateLimits` | `pub` | Client-side pacing of requests. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 245 | `enum` | `Price` | `pub` | Where the cost of a call comes from. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 262 | `fn` | `cap` | `pub` | The most calls in flight, or `None` when unbounded. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 272 | `fn` | `applies_to` | `pub` | Whether `header` (already trimmed) is compacted on the page. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 285 | `fn` | `for_function` | `pub` | Examples on the function page of a function of `size` bytes. |
| `crates/rebyte/src/engines/llm/catalog/values.rs` | 295 | `fn` | `prepended` | `pub` | `page` with each of `fragments` in front of it, separated by blank lines. |
| `crates/rebyte/src/engines/llm/example_retrieval/backfill.rs` | 12 | `struct` | `BackfillOptions` | `pub` | Options for `rebyte embed backfill`. |
| `crates/rebyte/src/engines/llm/example_retrieval/backfill.rs` | 21 | `struct` | `BackfillReport` | `pub` | Summary report returned by [`run_backfill`]. |
| `crates/rebyte/src/engines/llm/example_retrieval/backfill.rs` | 32 | `fn` | `run_backfill` | `pub` | Disabled no-op entrypoint retained for CLI/daemon compatibility. |
| `crates/rebyte/src/engines/llm/example_retrieval/embedding_client.rs` | 20 | `fn` | `build_batch_embed_request` | `pub` | Builds a Gemini `:batchEmbedContents` JSON request body for `dim`-dimensional vectors. |
| `crates/rebyte/src/engines/llm/example_retrieval/embedding_client.rs` | 42 | `fn` | `parse_batch_embed_response` | `pub` | Parses a `:batchEmbedContents` response into a list of L2-normalized vectors. |
| `crates/rebyte/src/engines/llm/example_retrieval/embedding_client.rs` | 75 | `fn` | `call_batch_embed` | `pub` | Calls `:batchEmbedContents` synchronously via `curl -K` (0600 ephemeral header config, |
| `crates/rebyte/src/engines/llm/example_retrieval/embedding_client.rs` | 103 | `fn` | `embed_batch_with_fallback` | `pub` | Embeds one batch (`<= EMBED_BATCH_SIZE`) trying `preferred_model` (if any) then |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 30 | `struct` | `SimExemplar` | `pub` | One indexed verified function in the local instruction-similarity store. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 42 | `struct` | `SimMatch` | `pub` | One scored nearest-neighbor match returned by [`nearest_by_instructions`]. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 50 | `struct` | `InsnNgramIndex` | `pub` | Pure-Rust instruction 3-gram inverted index over verified functions. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 60 | `fn` | `tokenize` | `pub` | Tokenizes raw x86-64 machine code into normalized `(mnemonic, operand-kinds)` token IDs. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 78 | `fn` | `insert_bytes` | `pub` | Inserts one verified function into the inverted index. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 125 | `fn` | `query_nearest` | `pub` | Queries top-`k` nearest verified exemplars for raw machine code `code_bytes`. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 238 | `fn` | `tokenize_readonly` | `private` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 251 | `fn` | `len` | `pub` | Number of verified functions currently indexed. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 256 | `fn` | `is_empty` | `pub` | Returns `true` when no verified functions are indexed. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 260 | `fn` | `build_from_repo` | `private` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 318 | `fn` | `checkout_key` | `private` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 322 | `fn` | `global_insn_index` | `private` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 356 | `fn` | `warm_insn_index` | `pub` | Warms the active checkout's instruction 3-gram similarity index sequentially before worker fan-out. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 365 | `fn` | `record_accepted_insn_exemplar` | `pub` | Live-updates the active checkout's instruction 3-gram index when a function is accepted. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 410 | `fn` | `nearest_by_instructions` | `pub` | Queries the local instruction 3-gram index for top-`k` nearest verified exemplars (`< 1 ms`). |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 432 | `fn` | `best_similarity_score` | `pub` | Returns the best similarity score (`0.0..=1.0`) against any verified function for yield ranking. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_index.rs` | 440 | `fn` | `format_sim_matches` | `pub(super)` | Formats local instruction-similarity matches into a concise prompt example section. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_math.rs` | 10 | `fn` | `decode_instruction_keys` | `pub(super)` | Tokenizes raw x86-64 machine code into normalized `(mnemonic, operand-kinds)` token keys. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_math.rs` | 24 | `fn` | `pack_instruction_key` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_math.rs` | 34 | `fn` | `operand_kind_tag` | `private` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_math.rs` | 80 | `fn` | `pack_gram` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_math.rs` | 84 | `fn` | `seq_digest` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_math.rs` | 93 | `fn` | `length_compatible` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_math.rs` | 102 | `fn` | `normalized_similarity` | `pub` | Early-exit banded Levenshtein similarity in `[0.0, 1.0]`, returning `0.0` if below `floor`. |
| `crates/rebyte/src/engines/llm/example_retrieval/insn_ngram_math.rs` | 116 | `fn` | `bounded_levenshtein` | `private` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/inspect_similar.rs` | 19 | `fn` | `load_query_context` | `pub(super)` | Loads byte size, Ghidra pseudo-C, and disassembly listing for one query function address. |
| `crates/rebyte/src/engines/llm/example_retrieval/inspect_similar.rs` | 44 | `fn` | `inspect_similar_cmd` | `pub` | Prints side-by-side Top-5 and selected Top-2 (`min_score = 0.45` and `0.70`) for |
| `crates/rebyte/src/engines/llm/example_retrieval/ranked_retrieval.rs` | 14 | `fn` | `rank_candidates_from_data` | `pub` | Ranks verified corpus examples against one query function under `mode`. |
| `crates/rebyte/src/engines/llm/example_retrieval/ranked_retrieval.rs` | 38 | `fn` | `rank_top_k_from_data` | `pub(super)` | Scores candidates into a compact tuple buffer, selects top `top_n` via `select_nth_unstable_by` |
| `crates/rebyte/src/engines/llm/example_retrieval/ranked_retrieval.rs` | 147 | `fn` | `retrieve_similar_examples_for_unit` | `pub` | Retrieves the top verified `(Ghidra pseudo-C -> Accepted C++)` examples for a target function |
| `crates/rebyte/src/engines/llm/example_retrieval/ranked_retrieval.rs` | 176 | `fn` | `retrieve_similar_examples` | `pub` | Retrieves the top `TOP_K_EXAMPLES` verified `(Ghidra pseudo-C -> Accepted C++)` |
| `crates/rebyte/src/engines/llm/example_retrieval/ranked_retrieval.rs` | 194 | `fn` | `retrieve_similar_examples_limited` | `pub` | Like [`retrieve_similar_examples`], with explicit `(limit, min_score)` controls. |
| `crates/rebyte/src/engines/llm/example_retrieval/ranked_retrieval.rs` | 258 | `fn` | `retrieve_ranked` | `pub` | Retrieves top-`top_n` ranked verified examples under `mode` strictly locally (using any |
| `crates/rebyte/src/engines/llm/example_retrieval/ranked_retrieval.rs` | 298 | `fn` | `format_retrieved_examples` | `pub` | Formats the top `limit` retrieved functions into a compact prompt section. |
| `crates/rebyte/src/engines/llm/example_retrieval/ranked_retrieval.rs` | 306 | `fn` | `format_retrieved_examples_with_min` | `private` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 22 | `enum` | `RankingMode` | `pub` | Retrieval ranking strategy (`rebyte inspect similar --compare-ranking`). |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 33 | `fn` | `label` | `pub` | Returns the human-readable display label for this ranking strategy. |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 42 | `fn` | `weights` | `pub` | Returns the `(cosine_weight, structural_weight)` blending factors for this strategy. |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 52 | `struct` | `RankedExample` | `pub` | One ranked similarity candidate for `rebyte inspect similar` and prompt formatting. |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 63 | `fn` | `sha256_hex` | `pub` | Canonical lowercase hex SHA-256 digest of UTF-8 text (for `text_sha256` / `source_sha256`). |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 72 | `struct` | `StructuralFeatures` | `pub` | Structural fingerprint of a function (extracted from either Ghidra pseudo-C + |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 91 | `fn` | `to_flags_mask` | `pub` | Packs the boolean structural flags into a 64-bit bitmask. |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 127 | `fn` | `from_flags_mask` | `pub` | Restores [`StructuralFeatures`] from a packed flag bitmask plus callee and offset lists. |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 150 | `fn` | `sorted_intersection_count` | `pub` | Counts shared elements between two sorted, deduplicated slices in O(m + n) with zero allocations. |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 167 | `fn` | `extract_fun_addrs` | `pub` | Extracts all sorted, deduplicated `FUN_14<7 hex>` virtual addresses referenced in `text`. |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 192 | `fn` | `extract_offsets` | `pub` | Extracts sorted, deduplicated `m_<hex>` field offsets in C++ or `+ 0x<hex>` offsets in pseudo-C. |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 237 | `fn` | `features_from_query` | `pub` | Extracts structural features from an open function's Ghidra pseudo-C and disassembly. |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 280 | `fn` | `features_from_cpp` | `pub` | Extracts structural features from an accepted C++ function body in `src/`. |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 328 | `fn` | `structural_similarity` | `pub` | Structural similarity in `[0.0, 1.0]` between a query function and an accepted |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 399 | `fn` | `build_embedding_text` | `pub` | Normalizes a Ghidra pseudo-C snippet into a compact, canonical text for embedding |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 446 | `fn` | `normalize_vector` | `pub` | L2-normalizes an embedding vector in place so cosine similarity is a dot product. |
| `crates/rebyte/src/engines/llm/example_retrieval/structural_features.rs` | 458 | `fn` | `cosine_similarity` | `pub` | Cosine similarity between two L2-normalized vectors. |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 28 | `struct` | `VerifiedFunction` | `pub` | One accepted function in the in-memory corpus. |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 38 | `struct` | `VerifiedCorpus` | `pub` | In-memory corpus of verified functions plus cached embedding vectors loaded from `rebyte.db`. |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 48 | `fn` | `default` | `private` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 55 | `fn` | `new` | `pub` | Creates an empty in-memory verified corpus configured with the default embedding model and dimension. |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 68 | `fn` | `embeddings_disabled` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 74 | `fn` | `warm_corpus` | `pub` | Initializes the local zero-API instruction 3-gram similarity index once sequentially before |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 82 | `fn` | `scan_verified_sources` | `pub` | Scans all `engine/src/<area>/*.cpp` files sequentially to build the verified corpus |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 150 | `fn` | `to_corpus_feature_record` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 177 | `fn` | `set_corpus_read_only` | `pub` | Stops this process from writing refreshed corpus features into `rebyte.db`; ranking still |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 182 | `fn` | `sync_corpus_features_in` | `pub` | Scans `engine/src/` and synchronizes changed entries into `rebyte.db` `corpus_features`. |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 215 | `fn` | `read_embedding_meta` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 234 | `fn` | `load_or_init_corpus` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/example_retrieval/verified_corpus.rs` | 290 | `fn` | `record_accepted_function` | `pub` | Records a newly accepted function into the local zero-API instruction 3-gram index immediately. |
| `crates/rebyte/src/engines/llm/header_synthesis/class_header.rs` | 13 | `fn` | `format_param_list` | `private` |  |
| `crates/rebyte/src/engines/llm/header_synthesis/class_header.rs` | 22 | `fn` | `emit_vtable_pad` | `private` |  |
| `crates/rebyte/src/engines/llm/header_synthesis/class_header.rs` | 61 | `fn` | `synthesize_header` | `pub` | Synthesizes a complete, self-contained C++ class header with exact vtable slots, |
| `crates/rebyte/src/engines/llm/header_synthesis/class_header.rs` | 80 | `fn` | `synthesize_header_with_fields` | `pub` | Same as [`synthesize_header`], also annotating emitted `m_<off>` fields with inline |
| `crates/rebyte/src/engines/llm/header_synthesis/class_header.rs` | 310 | `fn` | `emit_vtable_slots` | `private` |  |
| `crates/rebyte/src/engines/llm/header_synthesis/class_header.rs` | 344 | `fn` | `emit_fields_in_range` | `private` |  |
| `crates/rebyte/src/engines/llm/header_synthesis/class_header.rs` | 376 | `fn` | `emit_non_virtual_members` | `private` |  |
| `crates/rebyte/src/engines/llm/header_synthesis/field_types.rs` | 4 | `struct` | `FieldType` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/header_synthesis/field_types.rs` | 11 | `fn` | `classify_ghidra_field_type` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/header_synthesis/field_types.rs` | 99 | `fn` | `fit_field_type` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/header_synthesis/llm_fallback.rs` | 25 | `struct` | `HeaderPrepareOptions` | `pub` | Model, tries and budget of LLM header preparation. |
| `crates/rebyte/src/engines/llm/header_synthesis/llm_fallback.rs` | 35 | `fn` | `build_header_page` | `pub` | Renders the header-writing page of `profile` sent on the first header try for `unit`. |
| `crates/rebyte/src/engines/llm/header_synthesis/llm_fallback.rs` | 63 | `fn` | `header_may_need_model` | `pub` | Whether a model may be asked to write `unit`'s header: only class units with a C++ |
| `crates/rebyte/src/engines/llm/header_synthesis/llm_fallback.rs` | 69 | `fn` | `prepare_header` | `pub` | Writes the unit's header before its first function: synthesizes from Ghidra data when possible, |
| `crates/rebyte/src/engines/llm/header_synthesis/member_signature.rs` | 3 | `fn` | `map_signature_type` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/header_synthesis/member_signature.rs` | 46 | `fn` | `parse_member_signature` | `pub` | Parses a Ghidra pseudo-C function header into `(return_type, param_types)` for |
| `crates/rebyte/src/engines/llm/header_synthesis/member_signature.rs` | 125 | `fn` | `strip_param_name` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/header_synthesis/unit_header.rs` | 15 | `fn` | `synthesize_header_for_unit` | `pub` | Synthesizes a deterministic C++ class header for `unit` from cached Ghidra vtables and field accesses. |
| `crates/rebyte/src/engines/llm/header_synthesis/unit_header.rs` | 78 | `fn` | `synthesize_header_without_llm` | `pub` | Synthesizes and MSVC-verifies `unit`'s class header without calling a model. |
| `crates/rebyte/src/engines/llm/header_synthesis/vtable_specs.rs` | 7 | `struct` | `VtableSpec` | `pub` | Validated vtable layout for one polymorphic base sub-object at `this_offset`. |
| `crates/rebyte/src/engines/llm/header_synthesis/vtable_specs.rs` | 15 | `fn` | `parse_this_offset` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/header_synthesis/vtable_specs.rs` | 28 | `fn` | `parse_vtable_specs` | `pub` | Parses raw Ghidra vtable groups into sorted, deduplicated [`VtableSpec`]s, returning `None` if invalid. |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair.rs` | 13 | `fn` | `is_ident_byte` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair.rs` | 19 | `struct` | `AutoRepairOutcome` | `pub` | Output of a deterministic one-shot `no-build` micro-repair pass. |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair.rs` | 56 | `fn` | `pre_compile_sanitize` | `pub` | Runs unambiguous pre-compile cleanups on candidate `code` before invoking MSVC: |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair.rs` | 87 | `fn` | `repair_no_build` | `pub` | Attempts a deterministic, zero-token one-shot repair when MSVC rejects a candidate with |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair.rs` | 248 | `fn` | `replace_ghidra_pseudo_types` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair.rs` | 284 | `fn` | `contains_target_def_token` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair.rs` | 296 | `fn` | `strip_override_keyword` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair.rs` | 318 | `fn` | `extract_quoted_idents_for_codes` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair.rs` | 346 | `fn` | `contains_symbol_token` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair.rs` | 360 | `fn` | `has_extern_decl` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair.rs` | 368 | `fn` | `auto_repair_off` | `private` | Whether the running ladder turns auto-repair off. |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair_rules.rs` | 8 | `fn` | `is_ident_byte` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair_rules.rs` | 12 | `fn` | `is_addr_symbol` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair_rules.rs` | 18 | `fn` | `has_type_decl` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair_rules.rs` | 47 | `fn` | `is_opaque_pointer_candidate` | `pub(super)` | Returns `true` when `ident` looks like an undeclared opaque type name (`C2065`) that is |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair_rules.rs` | 112 | `fn` | `extract_c3640_local_types` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair_rules.rs` | 139 | `fn` | `hoist_local_virtual_structs` | `pub(super)` | Hoists local `struct`/`class` definitions cited by `C3640` out of the enclosing function body |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair_rules.rs` | 160 | `fn` | `hoist_one_local_struct` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/auto_repair_rules.rs` | 219 | `fn` | `match_local_struct_block` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 15 | `enum` | `ExternClash` | `pub` | Classification of a same-TU `FUN_14...` C++ overload clash inside a compiled unit COFF. |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 32 | `fn` | `inspect_same_tu_extern_clash` | `pub` | Inspects a compiled COFF object and full TU source for duplicate C++ overloads on any |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 107 | `fn` | `is_unfixable_target_hard_clash` | `pub` | Returns `true` when `clash` is an unfixable `HardClash` on `target_address` caused by an |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 132 | `fn` | `apply_reconcile` | `pub` | Applies a planned [`ExternClash::Reconcilable`] rewrite without mutating unrelated accepted |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 168 | `fn` | `find_target_section_bounds` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 190 | `fn` | `extract_target_section` | `private` | Returns the slice of `source_text` belonging to `// ---- 0x<target_address>`, or the whole |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 203 | `fn` | `source_outside_target_section` | `private` | Returns `source_text` with the `// ---- 0x<target_address>` section removed, or `None` when |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 213 | `fn` | `rewrite_stale_extern` | `pub` | Rewrites exact occurrences of `stale_extern` (in sections outside `target_address`) to |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 245 | `fn` | `has_compatible_same_arity_pair` | `private` | Checks whether two clashing COFF symbols consist of one defined free function and one |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 299 | `fn` | `try_plan_same_arity_reconcile` | `private` | Checks whether a clash on `target_address` consists of one defined symbol and one undefined |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 322 | `fn` | `try_plan_callee_extern_align` | `private` | Checks whether a same-arity clash on a callee (`clash_addr != target_address`) comes from |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 345 | `fn` | `find_top_level_decl_line` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 369 | `fn` | `find_definition_signature` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/extern_guard.rs` | 423 | `fn` | `contains_fn_call_token` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_edit.rs` | 9 | `fn` | `resolve_header_edit` | `pub` | Resolves an optional model header edit (`// HEADER` or `// HEADER_PATCH`) against |
| `crates/rebyte/src/engines/llm/model_reply/header_edit.rs` | 71 | `fn` | `resolve_session_header_edit` | `pub` | Session-aware variant of [`resolve_header_edit`] for multi-turn retries. |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 7 | `enum` | `Directive` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 26 | `fn` | `apply_header_fields` | `pub` | Applies a `// HEADER_FIELDS` directive block to `current_header`. |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 53 | `fn` | `parse_directives` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 74 | `fn` | `strip_line_comment` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 81 | `fn` | `parse_field_line` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 113 | `fn` | `parse_method_line` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 134 | `fn` | `split_type_and_name` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 162 | `fn` | `parse_hex_or_dec` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 172 | `fn` | `msvc_x64_type_size` | `pub` | Computes the exact MSVC x64 byte size of primitive/pointer types supported by `FIELD`. |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 209 | `struct` | `ClassSpan` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 214 | `fn` | `find_class_span` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 263 | `fn` | `parse_pad_line` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 282 | `fn` | `apply_field_directive` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_field_directive.rs` | 354 | `fn` | `apply_method_directive` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_patch.rs` | 6 | `fn` | `apply_header_patch` | `pub` | Applies one or more `<<<<<<< SEARCH` / `=======` / `>>>>>>> REPLACE` hunks to |
| `crates/rebyte/src/engines/llm/model_reply/header_patch.rs` | 26 | `fn` | `apply_header_patch_with_fallback` | `pub` | Applies `patch` against `raw_header` first; if that fails and the prompt showed a |
| `crates/rebyte/src/engines/llm/model_reply/header_patch.rs` | 45 | `fn` | `parse_search_replace_hunks` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_patch.rs` | 101 | `fn` | `apply_one_search_replace` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/header_patch.rs` | 219 | `fn` | `normalize_cpp_line` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/hole_guard.rs` | 10 | `fn` | `find_hole_placeholder` | `pub` | Scans C++ `code` outside comments and string literals for any `HOLE_<id>` or `REBYTE_HOLE` |
| `crates/rebyte/src/engines/llm/model_reply/hole_guard.rs` | 37 | `fn` | `contains_hole_placeholder` | `pub` | Returns `true` iff `code` contains an unfilled `HOLE_<id>` or `REBYTE_HOLE` placeholder |
| `crates/rebyte/src/engines/llm/model_reply/hole_guard.rs` | 43 | `fn` | `hole_placeholder_refusal` | `pub` | Formats Law 2 refusal feedback when `code` still contains an unfilled `HOLE_` placeholder, |
| `crates/rebyte/src/engines/llm/model_reply/hole_guard.rs` | 55 | `fn` | `find_skeleton_hole_markers` | `pub` | Extracts all unique `HOLE_0x...` / `HOLE_<id>` / `REBYTE_HOLE(...)` markers in order of |
| `crates/rebyte/src/engines/llm/model_reply/mod.rs` | 39 | `enum` | `HeaderEdit` | `pub` | Header update emitted by a model alongside `// UNIT`. |
| `crates/rebyte/src/engines/llm/model_reply/raw_offset_guard.rs` | 11 | `fn` | `raw_offsets` | `pub` | Returns refusal feedback when `code` accesses fields via raw `this` casts, derives a helper |
| `crates/rebyte/src/engines/llm/model_reply/raw_offset_guard.rs` | 21 | `fn` | `forbidden_symbol_macro` | `pub` | Refuses preprocessor `#define FUN_14...` / `#undef FUN_14...` directives in unit code or |
| `crates/rebyte/src/engines/llm/model_reply/raw_offset_guard.rs` | 58 | `fn` | `raw_offsets_for` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/raw_offset_guard.rs` | 82 | `fn` | `match_this_call` | `private` | Matches `this` (optionally wrapped in balanced parentheses) with a word boundary after `this`. |
| `crates/rebyte/src/engines/llm/model_reply/raw_offset_guard.rs` | 111 | `fn` | `parse_cast_tokens` | `private` | Parses up to 8 simple ASCII type tokens (`ident`, `ns::ident`, `*`) inside `(...)` starting at `open`. |
| `crates/rebyte/src/engines/llm/model_reply/raw_offset_guard.rs` | 152 | `fn` | `is_qualifier` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/raw_offset_guard.rs` | 159 | `fn` | `is_byte_ptr_cast` | `private` | Matches byte-pointer casts such as `(char*)`, `(const uint8_t*)`, `(uint8_t const*)`, |
| `crates/rebyte/src/engines/llm/model_reply/raw_offset_guard.rs` | 197 | `fn` | `is_int_offset_cast` | `private` | Matches pointer-width integer casts such as `(uintptr_t)`, `(size_t)`, `(uint64_t)`, |
| `crates/rebyte/src/engines/llm/model_reply/raw_offset_guard.rs` | 240 | `fn` | `match_c_style_cast` | `private` | Matches C-style byte-pointer or pointer-width integer casts of `this` forward from `open`. |
| `crates/rebyte/src/engines/llm/model_reply/raw_offset_guard.rs` | 250 | `fn` | `match_reinterpret_cast` | `private` | Matches `reinterpret_cast<...>(this)` (including nested parens around `this`) starting at `open`. |
| `crates/rebyte/src/engines/llm/model_reply/raw_offset_guard.rs` | 271 | `fn` | `find_this_cast` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/raw_offset_guard.rs` | 290 | `fn` | `find_derived_helper` | `private` | Matches `struct Helper : Class` or `class Helper : public Class` derived helper types. |
| `crates/rebyte/src/engines/llm/model_reply/reply_blocks.rs` | 8 | `fn` | `blocks_of_with_patch` | `pub` | Splits a model reply into its optional [`HeaderEdit`] (`// HEADER` or |
| `crates/rebyte/src/engines/llm/model_reply/reply_blocks.rs` | 113 | `fn` | `extract_unfenced_fun_unit` | `private` | Fallback extractor when a model emits plain C++ without markdown code fences. |
| `crates/rebyte/src/engines/llm/model_reply/reply_blocks.rs` | 176 | `fn` | `has_fun_definition_header` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/reply_blocks.rs` | 203 | `fn` | `blocks_of` | `pub` | Splits a model reply into its full `// HEADER` block and `// UNIT` block, stripping `#include` lines. |
| `crates/rebyte/src/engines/llm/model_reply/reply_blocks.rs` | 212 | `fn` | `after_first_line` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/reply_blocks.rs` | 219 | `fn` | `is_accepted_fence_lang` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/reply_blocks.rs` | 237 | `fn` | `fenced_blocks_with_context` | `private` | Extracts every accepted fenced block together with the non-empty line immediately preceding its opening fence. |
| `crates/rebyte/src/engines/llm/model_reply/reply_blocks.rs` | 272 | `fn` | `find_fence` | `private` |  |
| `crates/rebyte/src/engines/llm/model_reply/text_scan.rs` | 3 | `fn` | `is_word` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/model_reply/text_scan.rs` | 7 | `fn` | `boundary_after` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/model_reply/text_scan.rs` | 11 | `fn` | `boundary_before` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/model_reply/text_scan.rs` | 15 | `fn` | `skip_spaces` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/model_reply/text_scan.rs` | 24 | `fn` | `mask_comments_and_strings` | `pub(super)` | Replaces C++ `// ...`, `/* ... */`, `"..."`, and `'...'` spans with ASCII spaces while |
| `crates/rebyte/src/engines/llm/model_reply/text_scan.rs` | 100 | `fn` | `contains_whole_word` | `pub(crate)` | Returns true when `needle` appears in `haystack` bounded on both sides by non-word characters. |
| `crates/rebyte/src/engines/llm/model_reply/unit_code_fixups.rs` | 12 | `fn` | `inject_noinline` | `pub` | Prepends `__declspec(noinline)` to the definition of `FUN_<target_address>` in |
| `crates/rebyte/src/engines/llm/model_reply/unit_code_fixups.rs` | 109 | `fn` | `sanitize_unit_code` | `pub` | Strips any `// ---- 0x...` section from `code` that re-emits an already-accepted |
| `crates/rebyte/src/engines/llm/prompts/compaction/header_compaction.rs` | 10 | `fn` | `find_target_header_declaration` | `pub` | Finds the existing declaration line/statement of `FUN_<target_address>` inside |
| `crates/rebyte/src/engines/llm/prompts/compaction/header_compaction.rs` | 32 | `fn` | `is_non_virtual_fun_decl` | `private` |  |
| `crates/rebyte/src/engines/llm/prompts/compaction/header_compaction.rs` | 79 | `enum` | `HeaderLinePart` | `private` |  |
| `crates/rebyte/src/engines/llm/prompts/compaction/header_compaction.rs` | 84 | `fn` | `classify_header_line` | `private` |  |
| `crates/rebyte/src/engines/llm/prompts/compaction/header_compaction.rs` | 133 | `fn` | `compact_header_for_target` | `pub` | Target-aware header compaction for prompts: |
| `crates/rebyte/src/engines/llm/prompts/compaction/header_compaction.rs` | 209 | `fn` | `compact_header_for_prompt` | `pub` | Folds contiguous dummy virtual-padding declarations (`virtual void v0_1(); ...`) |
| `crates/rebyte/src/engines/llm/prompts/compaction/header_compaction.rs` | 267 | `fn` | `parse_dummy_vtable_line` | `private` | If `line` consists purely of dummy vtable slot declarations like |
| `crates/rebyte/src/engines/llm/prompts/compaction/insn_pre_hints.rs` | 13 | `fn` | `dynamic_msvc_pre_hints` | `pub` | Inspects the target function's bytes, listing, and pseudo-C and returns a concise |
| `crates/rebyte/src/engines/llm/prompts/compaction/layout_compaction.rs` | 8 | `fn` | `extract_vtable_offsets` | `private` | Extracts 8-byte-aligned hex offsets (`+ 0x...` / `+0x...`, `<= 0x4000`) from |
| `crates/rebyte/src/engines/llm/prompts/compaction/layout_compaction.rs` | 37 | `fn` | `parse_vtable_slot_offset` | `private` |  |
| `crates/rebyte/src/engines/llm/prompts/compaction/layout_compaction.rs` | 43 | `fn` | `parse_vtable_slot_va_hex` | `private` |  |
| `crates/rebyte/src/engines/llm/prompts/compaction/layout_compaction.rs` | 53 | `fn` | `compact_class_layout_for_target` | `pub` | Compacts `class_layout` for a specific target function: keeps the RTTI |
| `crates/rebyte/src/engines/llm/prompts/compaction/layout_compaction.rs` | 105 | `fn` | `extract_relevant_vtable_slots` | `pub` | Extracts only the vtable slot lines directly relevant to `target_address` or |
| `crates/rebyte/src/engines/llm/prompts/compaction/loop_collapse.rs` | 12 | `struct` | `LineShape` | `private` |  |
| `crates/rebyte/src/engines/llm/prompts/compaction/loop_collapse.rs` | 18 | `fn` | `parse_line_shape` | `private` |  |
| `crates/rebyte/src/engines/llm/prompts/compaction/loop_collapse.rs` | 78 | `fn` | `is_structural_candidate` | `private` |  |
| `crates/rebyte/src/engines/llm/prompts/compaction/loop_collapse.rs` | 88 | `fn` | `match_pseudoc_unrolled` | `private` |  |
| `crates/rebyte/src/engines/llm/prompts/compaction/loop_collapse.rs` | 162 | `fn` | `format_stride` | `private` |  |
| `crates/rebyte/src/engines/llm/prompts/compaction/loop_collapse.rs` | 170 | `fn` | `format_base` | `private` |  |
| `crates/rebyte/src/engines/llm/prompts/compaction/loop_collapse.rs` | 180 | `fn` | `collapse_unrolled_pseudoc` | `pub` | Collapses `>= 4` consecutive structurally identical unrolled statement blocks in `pseudo_c`, |
| `crates/rebyte/src/engines/llm/prompts/compaction/retry_prompt.rs` | 10 | `fn` | `build_stateless_retry_prompt` | `pub` | Builds a self-contained single-turn retry prompt (the full page, the last draft clipped to |
| `crates/rebyte/src/engines/llm/prompts/compaction/retry_prompt.rs` | 32 | `fn` | `format_prior_step_summary` | `pub` | Formats a tail-appended handoff summary when escalating from one step |
| `crates/rebyte/src/engines/llm/prompts/compaction/source_compaction.rs` | 10 | `fn` | `collect_target_symbols` | `pub` | Collects every `FUN_14...`, `DAT_14...`, and `PTR_14...` symbol name referenced |
| `crates/rebyte/src/engines/llm/prompts/compaction/source_compaction.rs` | 38 | `fn` | `extract_referenced_file_decls` | `pub` | Extracts top-level declarations from an omitted source section that reference any symbol in `referenced_symbols`. |
| `crates/rebyte/src/engines/llm/prompts/compaction/source_compaction.rs` | 75 | `fn` | `compact_unit_source` | `pub` | Compacts a unit's `.cpp` source file for prompt efficiency: |
| `crates/rebyte/src/engines/llm/prompts/compaction/source_compaction.rs` | 94 | `fn` | `compact_unit_source_for_prefix` | `pub` | Target-independent unit-source compaction for the shared KV-cache prefix above `# Task`. |
| `crates/rebyte/src/engines/llm/prompts/compaction/source_compaction.rs` | 104 | `fn` | `extract_omitted_callee_sections` | `pub` | Extracts accepted `// ---- 0x...` sections from `full_source` whose address is in |
| `crates/rebyte/src/engines/llm/prompts/compaction/source_compaction.rs` | 143 | `fn` | `compact_unit_source_preserving_decls` | `pub` | Symbol-safe version of [`compact_unit_source`]: in addition to keeping in-unit |
| `crates/rebyte/src/engines/llm/prompts/templates/render.rs` | 5 | `fn` | `render` | `pub` | Replaces every `{name}` placeholder in `template` in a single pass so substituted |
| `crates/rebyte/src/engines/llm/prompts/templates/render.rs` | 45 | `fn` | `split_for_system_cache` | `pub` | Splits a rendered `PAGE`, `HEADER_PAGE`, or `AGENT_PAGE` into an invariant |
| `crates/rebyte/src/engines/llm/providers/agy/mod.rs` | 28 | `struct` | `Agy` | `pub(super)` | The `agy` provider. |
| `crates/rebyte/src/engines/llm/providers/agy/mod.rs` | 32 | `fn` | `command` | `private` | The strict text-only `agy` argv (no `--dangerously-skip-permissions`, turns streamed on |
| `crates/rebyte/src/engines/llm/providers/agy/mod.rs` | 55 | `fn` | `stream_input` | `private` | One user turn as NDJSON for `agy --input-format stream-json`. |
| `crates/rebyte/src/engines/llm/providers/agy/mod.rs` | 65 | `fn` | `ask` | `private` | The text of one turn: the system prompt in front of a conversation's first turn (when the |
| `crates/rebyte/src/engines/llm/providers/agy/mod.rs` | 85 | `fn` | `session_parts` | `private` | Conversation id and cumulative `(input, output, cache_read, thinking)` usage of a session |
| `crates/rebyte/src/engines/llm/providers/agy/mod.rs` | 104 | `fn` | `id` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/mod.rs` | 108 | `fn` | `defaults` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/mod.rs` | 112 | `fn` | `models` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/mod.rs` | 117 | `fn` | `backend_model` | `private` | `agy` takes the effort as a model-id suffix (`gemini-4-hydrogen-low`). |
| `crates/rebyte/src/engines/llm/providers/agy/mod.rs` | 124 | `fn` | `prepare` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/mod.rs` | 147 | `fn` | `execute` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 24 | `struct` | `PersistentAgyChild` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 35 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 41 | `fn` | `spawn` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 96 | `fn` | `is_alive` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 102 | `fn` | `send_turn` | `private` | Sends one NDJSON user turn and collects output lines until a terminal |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 189 | `struct` | `AgyPool` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 194 | `fn` | `prune_stale` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 211 | `fn` | `prune_expired` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 221 | `fn` | `pool` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 227 | `fn` | `drain_pool` | `pub(in crate::engines::llm::providers)` | Drops every idle pooled `agy` subprocess immediately (killing and reaping their process groups). |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 238 | `fn` | `prune_expired_idle` | `pub(in crate::engines::llm::providers)` | Reaps any idle pooled `agy` subprocess whose idle TTL has elapsed or that already exited. |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 248 | `struct` | `PoolLimits` | `pub(super)` | Size and idle lifetime of the pool of live `agy` children. |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 255 | `struct` | `PooledSession` | `pub(super)` | The pooled session a turn continues: backend model, conversation id (empty for a new |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 262 | `fn` | `pool_limits` | `pub(super)` | The pool limits of `profile`, or `None` when its `child_pool` keeps no processes. |
| `crates/rebyte/src/engines/llm/providers/agy/pool.rs` | 278 | `fn` | `try_persistent_agy_turn` | `pub(super)` | Attempts one turn using a live pooled `agy` subprocess (or spawns a new persistent one). |
| `crates/rebyte/src/engines/llm/providers/agy/reply.rs` | 13 | `fn` | `parse_agy_stream_output` | `pub(super)` | Extracts the terminal `result` JSON object from either `stream-json` NDJSON |
| `crates/rebyte/src/engines/llm/providers/agy/reply.rs` | 48 | `fn` | `is_truncation_error` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/reply.rs` | 62 | `fn` | `mentions_known_backend_model` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/reply.rs` | 74 | `fn` | `decorate_agy_error` | `pub(super)` | Appends an actionable daemon-lifecycle hint when `agy` rejects a valid catalog model |
| `crates/rebyte/src/engines/llm/providers/agy/reply.rs` | 88 | `fn` | `is_quota_error` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/agy/reply.rs` | 101 | `fn` | `parse_agy_reply` | `pub(super)` | Maps Antigravity's JSON result envelope onto [`ModelReply`]. |
| `crates/rebyte/src/engines/llm/providers/claude/mod.rs` | 19 | `struct` | `Claude` | `pub(super)` | The `claude` provider. |
| `crates/rebyte/src/engines/llm/providers/claude/mod.rs` | 22 | `fn` | `split_model` | `private` | Splits an optional `:effort` suffix (`sonnet:low`) off a backend model string. |
| `crates/rebyte/src/engines/llm/providers/claude/mod.rs` | 30 | `fn` | `command` | `private` | The `claude -p` argv: `--resume` for a continued session, else `--system-prompt system`. |
| `crates/rebyte/src/engines/llm/providers/claude/mod.rs` | 61 | `fn` | `cache_env` | `private` | Child environment for the profile's prompt-cache lifetime. |
| `crates/rebyte/src/engines/llm/providers/claude/mod.rs` | 69 | `fn` | `id` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/claude/mod.rs` | 73 | `fn` | `defaults` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/claude/mod.rs` | 77 | `fn` | `models` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/claude/mod.rs` | 81 | `fn` | `prepare` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/claude/mod.rs` | 106 | `fn` | `execute` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/claude/reply.rs` | 8 | `fn` | `usage_of` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/claude/reply.rs` | 20 | `fn` | `billed_weight` | `private` | Billing weight of a token count relative to one uncached input token: a 5-minute cache write |
| `crates/rebyte/src/engines/llm/providers/claude/reply.rs` | 27 | `fn` | `turn_cost_usd` | `private` | Cost of this turn alone. `total_cost_usd` and `modelUsage` cover the whole session, so on a |
| `crates/rebyte/src/engines/llm/providers/claude/reply.rs` | 60 | `fn` | `claude_error_text` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/claude/reply.rs` | 92 | `fn` | `parse_claude_reply` | `pub(super)` | Maps Claude's JSON reply onto the common shape, classifying max-output-token |
| `crates/rebyte/src/engines/llm/providers/gemini_api/call.rs` | 24 | `fn` | `record_quota_error_and_persist` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/call.rs` | 37 | `fn` | `gemini_url` | `pub(super)` | `generateContent` endpoint of `model` (its `:effort` suffix is dropped). |
| `crates/rebyte/src/engines/llm/providers/gemini_api/call.rs` | 43 | `fn` | `gemini_headers` | `pub(super)` | HTTPS headers of a Gemini call authenticated with `key`. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/call.rs` | 52 | `fn` | `call_gemini_api` | `pub(super)` | Sends `input` to the first model of its chain with quota left, rotating keys and models and |
| `crates/rebyte/src/engines/llm/providers/gemini_api/mod.rs` | 23 | `struct` | `GeminiApi` | `pub(super)` | The `gemini-api` provider. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/mod.rs` | 26 | `fn` | `id` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/mod.rs` | 30 | `fn` | `defaults` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/mod.rs` | 34 | `fn` | `models` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/mod.rs` | 39 | `fn` | `prepare` | `private` | The request to the first model of the chain; a real call may move along the chain. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/mod.rs` | 92 | `fn` | `execute` | `private` | Rebuilds the body for whichever chain model gets the quota slot. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/models.rs` | 25 | `struct` | `GeminiModelLimits` | `pub(crate)` | Free-tier rate limits for one Gemini or Gemma model in Google AI Studio. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/models.rs` | 34 | `fn` | `gemini_model_limits` | `pub(crate)` | Returns known Google AI Studio free-tier rate limits for `model`. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/models.rs` | 71 | `fn` | `split_gemini_model` | `pub(crate)` | Splits an optional `:thinking_level` suffix (`:minimal`, `:low`, `:medium`, `:high`) from a model name. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/models.rs` | 82 | `fn` | `expand_gemini_models` | `pub(crate)` | Expands a comma-separated model chain or shorthand alias into an ordered list of unique model names. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 19 | `struct` | `GeminiQuota` | `pub(crate)` | Process-wide rate pacer and multi-model quota rotator for `gemini-api`. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 26 | `struct` | `GeminiLease` | `pub(crate)` | One reserved `(key_index, model)` lease issued by [`GeminiQuota`]. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 34 | `enum` | `GeminiAcquire` | `pub(crate)` | Outcomes of trying to acquire a `(key, model)` slot from [`GeminiQuota`]. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 41 | `fn` | `default` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 48 | `fn` | `new` | `pub(crate)` | Creates an empty [`GeminiQuota`] tracker with no active reservations. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 55 | `fn` | `base_model` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 59 | `fn` | `slot_mut` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 68 | `fn` | `acquire` | `pub(crate)` | Selects and reserves the best available `(key_index, model)` slot from `candidates` at `now`. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 154 | `fn` | `record_success` | `pub(crate)` | Updates the slot's token window and counters after an HTTP call succeeds. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 172 | `fn` | `record_error` | `pub(crate)` | Records a failed HTTP call on `lease`, returning `true` if daily-exhausted disk state changed. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 210 | `fn` | `apply_persisted_entries` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 221 | `fn` | `active_entries` | `pub(super)` | Collects active exhaustion timestamps in memory (no I/O under lock). |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 241 | `fn` | `parse_legacy_quota_json` | `pub(in crate::engines::llm::providers)` | Parses legacy `"<key_index>:<model>": <epoch>` quota JSON text into `(key_index, model, epoch)` rows. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 262 | `fn` | `load_persisted_entries` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 293 | `fn` | `persist_quota_entries` | `pub(super)` | Persists active Gemini exhaustion entries into `rebyte.db` (`gemini_quota`) outside locks. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 320 | `fn` | `gemini_quota` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 330 | `fn` | `gemini_quota_notify` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_pool.rs` | 334 | `fn` | `current_epoch_secs` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_slots.rs` | 8 | `struct` | `GeminiWindowEntry` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_slots.rs` | 15 | `struct` | `GeminiSlotState` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_slots.rs` | 27 | `fn` | `refresh_epoch` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_slots.rs` | 41 | `fn` | `prune` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_slots.rs` | 52 | `fn` | `used_rpm` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_slots.rs` | 56 | `fn` | `used_tpm` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_slots.rs` | 60 | `fn` | `is_daily_exhausted` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/gemini_api/quota_slots.rs` | 69 | `fn` | `check_ready` | `pub(super)` | Checks whether this `(key, model)` slot can accept `est_tokens` right now, or returns the wait duration. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/reply.rs` | 11 | `enum` | `GeminiApiError` | `pub(crate)` | Error classification for a Gemini REST response used by [`super::GeminiQuota`] to pace or rotate models. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/reply.rs` | 27 | `fn` | `message` | `pub(crate)` | Returns the human-readable error message carried by this variant. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/reply.rs` | 39 | `fn` | `parse_retry_delay` | `pub(crate)` | Parses a `retryDelay` string like `"42s"` or `"18.5s"` from Google RPC `RetryInfo`. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/reply.rs` | 50 | `fn` | `parse_gemini_response` | `pub(crate)` | Parses a Gemini `:generateContent` or `/v1beta/interactions` JSON response into `(text, Usage)`. |
| `crates/rebyte/src/engines/llm/providers/gemini_api/request.rs` | 12 | `fn` | `request_body` | `pub(super)` | Builds a Gemini `generateContent` JSON request body with `system` and earlier `history` |
| `crates/rebyte/src/engines/llm/providers/gemini_api/request.rs` | 74 | `fn` | `gemma_brief_guard` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/mod.rs` | 26 | `trait` | `Provider` | `pub` | One model backend: its catalog entry and how a call reaches it. |
| `crates/rebyte/src/engines/llm/providers/mod.rs` | 47 | `fn` | `provider` | `pub` | The provider `id` names. |
| `crates/rebyte/src/engines/llm/providers/mod.rs` | 58 | `fn` | `prepare` | `pub` | Builds the call `request` would make without sending it. |
| `crates/rebyte/src/engines/llm/providers/mod.rs` | 64 | `fn` | `drain_child_pools` | `pub` | Drops all idle pooled provider child processes immediately (e.g. when the daemon becomes idle, |
| `crates/rebyte/src/engines/llm/providers/mod.rs` | 69 | `fn` | `prune_idle_child_pools` | `pub` | Reaps any idle pooled provider child processes whose idle TTL has elapsed. |
| `crates/rebyte/src/engines/llm/providers/mod.rs` | 77 | `fn` | `call` | `pub` | Makes one call: a canned reply when `REBYTE_FAKE_CALLS` is set, otherwise `prepare` then |
| `crates/rebyte/src/engines/llm/providers/muse/mod.rs` | 25 | `struct` | `Muse` | `pub(super)` | The `muse` provider. |
| `crates/rebyte/src/engines/llm/providers/muse/mod.rs` | 28 | `fn` | `contributor_model` | `pub(in crate::engines::llm::providers)` | Contributor-tier model name and optional effort of a backend model string. |
| `crates/rebyte/src/engines/llm/providers/muse/mod.rs` | 44 | `fn` | `command` | `private` | The `muse exec --json` argv (contributor tier, no tools). |
| `crates/rebyte/src/engines/llm/providers/muse/mod.rs` | 83 | `fn` | `ask` | `private` | The text `muse exec` reads from its prompt file: the system prompt in front of a fresh |
| `crates/rebyte/src/engines/llm/providers/muse/mod.rs` | 102 | `fn` | `prompt_file_placeholder` | `private` | The prompt-file path a prepared call shows in place of the one next to the reply file. |
| `crates/rebyte/src/engines/llm/providers/muse/mod.rs` | 110 | `fn` | `tail_chars` | `private` | The last 800 characters of `text`. |
| `crates/rebyte/src/engines/llm/providers/muse/mod.rs` | 117 | `fn` | `wait_or_stop` | `private` | Sleeps `secs`, returning `true` early when a stop is requested for `group`. |
| `crates/rebyte/src/engines/llm/providers/muse/mod.rs` | 133 | `fn` | `id` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/muse/mod.rs` | 137 | `fn` | `defaults` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/muse/mod.rs` | 141 | `fn` | `models` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/muse/mod.rs` | 145 | `fn` | `prepare` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/muse/mod.rs` | 171 | `fn` | `execute` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/muse/reply.rs` | 10 | `struct` | `MuseEvents` | `pub(super)` | Aggregated JSONL events from one `muse exec --json` invocation. |
| `crates/rebyte/src/engines/llm/providers/muse/reply.rs` | 20 | `fn` | `parse_muse_events` | `pub(super)` | Parses newline-delimited JSON events emitted by `muse exec --json` into [`MuseEvents`]. |
| `crates/rebyte/src/engines/llm/providers/muse_api/mod.rs` | 28 | `struct` | `MuseApi` | `pub(super)` | The `muse-api` provider. |
| `crates/rebyte/src/engines/llm/providers/muse_api/mod.rs` | 32 | `fn` | `request_body` | `private` | Messages API body: model, the profile's output cap, the system prompt, earlier turns and |
| `crates/rebyte/src/engines/llm/providers/muse_api/mod.rs` | 60 | `fn` | `headers` | `private` | HTTPS headers of a call authenticated with `key`. |
| `crates/rebyte/src/engines/llm/providers/muse_api/mod.rs` | 72 | `fn` | `id` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/muse_api/mod.rs` | 76 | `fn` | `defaults` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/muse_api/mod.rs` | 80 | `fn` | `models` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/muse_api/mod.rs` | 84 | `fn` | `prepare` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/muse_api/mod.rs` | 112 | `fn` | `execute` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/muse_api/reply.rs` | 8 | `fn` | `parse_response` | `pub(super)` | Text, usage and stop reason of a Messages API response, or the error it carries. |
| `crates/rebyte/src/engines/llm/providers/shared/fake_caller.rs` | 10 | `fn` | `fake_reply` | `pub(in crate::engines::llm::providers)` | Converts one canned reply line into a [`ModelReply`] (`TRUNCATED:`, `ERROR:`, or plain text). |
| `crates/rebyte/src/engines/llm/providers/shared/fake_caller.rs` | 44 | `fn` | `decode_fake_line` | `pub(in crate::engines::llm::providers)` | Decodes one canned reply line: JSON-encoded string, or bare text when not valid JSON. |
| `crates/rebyte/src/engines/llm/providers/shared/fake_caller.rs` | 49 | `fn` | `pop_fake_call` | `pub(in crate::engines::llm::providers)` | Pops one canned reply when `REBYTE_FAKE_CALLS` names a reply file; fails fatally once exhausted. |
| `crates/rebyte/src/engines/llm/providers/shared/https_post.rs` | 17 | `struct` | `EphemeralFile` | `pub(in crate::engines::llm::providers)` | RAII guard that removes an ephemeral file on drop. |
| `crates/rebyte/src/engines/llm/providers/shared/https_post.rs` | 20 | `fn` | `path` | `pub(in crate::engines::llm::providers)` |  |
| `crates/rebyte/src/engines/llm/providers/shared/https_post.rs` | 26 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/shared/https_post.rs` | 31 | `fn` | `escape_curl_quoted` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/shared/https_post.rs` | 42 | `fn` | `format_curl_header_config` | `pub(in crate::engines::llm::providers)` | Formats HTTP headers as `curl -K` `header = "Name: Value"` lines, rejecting CR/LF/NUL. |
| `crates/rebyte/src/engines/llm/providers/shared/https_post.rs` | 62 | `fn` | `create_curl_header_config_in` | `pub(in crate::engines::llm::providers)` | Creates a mode-`0600` ephemeral `curl -K` header config file inside `tmp_dir`. |
| `crates/rebyte/src/engines/llm/providers/shared/https_post.rs` | 106 | `fn` | `https_post_json_blocking` | `pub(in crate::engines::llm)` | Sends a blocking HTTPS POST with a JSON payload via `curl`, passing all headers via an |
| `crates/rebyte/src/engines/llm/providers/shared/https_post.rs` | 194 | `fn` | `https_post_json_with_timeout` | `pub(crate)` | Sends an async HTTPS POST via `curl` with an explicit `max_time_secs` timeout. |
| `crates/rebyte/src/engines/llm/providers/shared/https_post.rs` | 223 | `fn` | `api_runtime` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/shared/https_post.rs` | 234 | `fn` | `block_on_api` | `pub(in crate::engines::llm::providers)` | Runs an API future on `API_RUNTIME`, bridging through a scoped OS thread if already on a Tokio worker. |
| `crates/rebyte/src/engines/llm/providers/shared/mod.rs` | 29 | `fn` | `call_cwd` | `pub(super)` | Path of the shared empty folder subprocess callers run in (the caller creates it). |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 22 | `struct` | `CallRequest` | `pub` | One model call as the caller states it. |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 37 | `fn` | `new` | `pub` | A call to `model` with its resolved profile and that profile's system prompt for `mode`. |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 55 | `fn` | `backend_model` | `pub` | Model string the backend is sent. |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 60 | `fn` | `timeout` | `pub` | Wall-clock limit of the call. |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 67 | `enum` | `Transport` | `pub` | How a prepared call reaches its backend. |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 84 | `struct` | `PreparedCall` | `pub` | Exact system text, user text and transport of one call, built without I/O. |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 98 | `fn` | `request` | `pub` | The transport as JSON: program/argv/env/stdin, or method/url/headers/body. |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 119 | `fn` | `string_map` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 127 | `fn` | `owned_pairs` | `pub(in crate::engines::llm::providers)` | Owned `(name, value)` pairs from borrowed ones. |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 138 | `struct` | `CallSink` | `pub` | Where a call writes its raw reply. |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 145 | `struct` | `CallError` | `pub` | Why a call could not be prepared. |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 152 | `fn` | `into_reply` | `pub` | The failure as an error reply. |
| `crates/rebyte/src/engines/llm/providers/shared/prepared_call.rs` | 163 | `fn` | `fmt` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/shared/reply.rs` | 7 | `enum` | `CallErrorKind` | `pub` | Structured classification of model-call errors so the harness can distinguish |
| `crates/rebyte/src/engines/llm/providers/shared/reply.rs` | 24 | `fn` | `stored` | `pub` | Stored `calls.error_kind` string; `None` for a call without error. |
| `crates/rebyte/src/engines/llm/providers/shared/reply.rs` | 38 | `enum` | `PromptMode` | `pub` | Selects the system/turn framing guard for a model call. |
| `crates/rebyte/src/engines/llm/providers/shared/reply.rs` | 48 | `struct` | `Usage` | `pub` | Token usage of one model call, in a uniform shape across every backend. |
| `crates/rebyte/src/engines/llm/providers/shared/reply.rs` | 57 | `struct` | `ModelReply` | `pub` | Uniform result of one model call across every caller backend. |
| `crates/rebyte/src/engines/llm/providers/shared/reply.rs` | 73 | `fn` | `failure` | `pub` | An error reply of `kind` carrying `detail`. |
| `crates/rebyte/src/engines/llm/providers/shared/reply.rs` | 84 | `fn` | `transport_failure` | `pub` | The reply of a transport that failed with `detail`: timed out when it timed out or was |
| `crates/rebyte/src/engines/llm/providers/shared/reply.rs` | 97 | `fn` | `parsed_with_stderr` | `pub(in crate::engines::llm::providers)` | Writes raw stdout to `out` and parses it as a JSON object; otherwise a transient error reply |
| `crates/rebyte/src/engines/llm/providers/shared/reply.rs` | 120 | `fn` | `with_stderr_detail` | `pub(in crate::engines::llm::providers)` | Fills an empty error text from the child's stderr (first 2,000 characters). |
| `crates/rebyte/src/engines/llm/providers/shared/reply.rs` | 132 | `fn` | `cost_text` | `pub(in crate::engines::llm::providers)` | Cost text of a call under `price`: the backend's `reported` figure, an estimate from token |
| `crates/rebyte/src/engines/llm/providers/shared/run_child.rs` | 15 | `struct` | `RunOutput` | `pub(crate)` | Captured UTF-8 output of a finished child process. |
| `crates/rebyte/src/engines/llm/providers/shared/run_child.rs` | 21 | `struct` | `ChildGroupGuard` | `pub(super)` | RAII guard ensuring a child process group is always killed and reaped on early return or panic. |
| `crates/rebyte/src/engines/llm/providers/shared/run_child.rs` | 26 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/shared/run_child.rs` | 30 | `fn` | `as_mut` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/shared/run_child.rs` | 34 | `fn` | `disarm` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/shared/run_child.rs` | 38 | `fn` | `kill_now` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/shared/run_child.rs` | 46 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/shared/run_child.rs` | 53 | `fn` | `spawn_lossy_drain` | `pub(super)` |  |
| `crates/rebyte/src/engines/llm/providers/shared/run_child.rs` | 59 | `fn` | `spawn_lossy_drain_capped` | `pub(in crate::engines::llm::providers)` |  |
| `crates/rebyte/src/engines/llm/providers/shared/run_child.rs` | 88 | `fn` | `run_with_timeout_for` | `pub(crate)` | Runs `program argv` in its own process group, aborting on `timeout`, immediate stop, or a `quota_group` outage. |
| `crates/rebyte/src/engines/llm/providers/shared/run_child.rs` | 100 | `fn` | `run_with_timeout_env` | `pub(crate)` | Runs `program argv` like [`run_with_timeout_for`], additionally applying `extra_env` variables. |
| `crates/rebyte/src/engines/llm/providers/shared/sent_call.rs` | 23 | `enum` | `SessionKind` | `pub` | How a call relates to the backend's conversation state. |
| `crates/rebyte/src/engines/llm/providers/shared/sent_call.rs` | 34 | `fn` | `as_str` | `pub` | Stored `calls.session_kind` string. |
| `crates/rebyte/src/engines/llm/providers/shared/sent_call.rs` | 42 | `fn` | `of` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/shared/sent_call.rs` | 55 | `struct` | `SentCall` | `pub` | The record of one sent call. |
| `crates/rebyte/src/engines/llm/providers/shared/sent_call.rs` | 76 | `fn` | `new` | `pub` | The record of `request` as `prepared` sends it, or as the request states it when |
| `crates/rebyte/src/engines/llm/providers/shared/sent_call.rs` | 114 | `fn` | `redact_secrets` | `pub` | Replaces with [`REDACTED`] every value under a header or environment name that names a |
| `crates/rebyte/src/engines/llm/providers/shared/sent_call.rs` | 140 | `fn` | `is_secret_name` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/shared/sent_call.rs` | 146 | `fn` | `redact_url_key` | `private` |  |
| `crates/rebyte/src/engines/llm/providers/shared/session.rs` | 11 | `fn` | `fresh_session_id` | `pub(in crate::engines::llm::providers)` | A random version-4 UUID string. |
| `crates/rebyte/src/engines/llm/providers/shared/session.rs` | 36 | `fn` | `stop_requested_for` | `pub(in crate::engines::llm::providers)` | Whether an immediate stop was requested or `quota_group` is paused by an outage. |
| `crates/rebyte/src/engines/llm/providers/shared/session.rs` | 51 | `struct` | `ApiMessage` | `pub` | One replayed conversation turn. |
| `crates/rebyte/src/engines/llm/providers/shared/session.rs` | 58 | `struct` | `History` | `pub(in crate::engines::llm::providers)` | Earlier turns of the most recent conversations, by session id. |
| `crates/rebyte/src/engines/llm/providers/shared/session.rs` | 65 | `fn` | `get` | `pub(in crate::engines::llm::providers)` | The turns of `sid` so far. |
| `crates/rebyte/src/engines/llm/providers/shared/session.rs` | 70 | `fn` | `push` | `pub(in crate::engines::llm::providers)` | Appends a user turn and the reply (`reply_role`), keeping the last `max_messages`. |
| `crates/rebyte/src/engines/llm/providers/shared/session.rs` | 103 | `fn` | `drop_session` | `pub(in crate::engines::llm::providers)` | Forgets `sid`. |
| `crates/rebyte/src/engines/llm/providers/shared/session.rs` | 109 | `fn` | `lock` | `pub(in crate::engines::llm::providers)` | Locks `store`, recovering from a poisoned lock. |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 15 | `struct` | `CachedSpend` | `private` |  |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 20 | `fn` | `spend_cache` | `private` |  |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 27 | `fn` | `note_recorded_call` | `pub(crate)` | Updates cached `--token-budget` totals in place after a call row is recorded in `db_path`, |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 41 | `fn` | `now_seconds` | `pub(crate)` | Returns the current wall-clock Unix timestamp in seconds. |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 49 | `fn` | `current_call_id` | `pub(crate)` | Returns the highest `calls.id` in the workspace database (`0` when absent or empty) as a `--token-budget` baseline. |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 60 | `fn` | `spent_output_tokens` | `pub(crate)` | Sums `output_tokens` across all `calls` rows in `db_path` with `id > after_call_id`. |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 69 | `fn` | `spent_output_tokens_cached` | `private` |  |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 99 | `fn` | `stopped` | `pub` | Returns the reason the run must stop now, or an empty string if it may continue. |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 108 | `fn` | `stopped_for` | `pub` | Returns the reason the run must stop for `quota_group`: job stop signal, quota outage, `--hours`, or `--token-budget`. |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 147 | `fn` | `call_failed_reply` | `pub` | Records a failed reply of `model` against its quota group's consecutive-failure count, |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 178 | `fn` | `call_succeeded` | `pub` | Resets the consecutive-failure count of `model`'s quota group after a good reply. |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 183 | `fn` | `clear_failures` | `pub` | Resets the consecutive-failure count of one quota group, or of all when `None`. |
| `crates/rebyte/src/engines/llm/stop_rules/mod.rs` | 188 | `fn` | `failure_count` | `pub` | Consecutive failed calls recorded for `quota_group`. |
| `crates/rebyte/src/engines/llm/work_files/mod.rs` | 10 | `fn` | `work_dir` | `pub(crate)` | Returns `.rebyte/trials/` for the active checkout, isolated under `_wt/<worktree>` when |
| `crates/rebyte/src/engines/llm/work_files/mod.rs` | 36 | `fn` | `read_text` | `pub(crate)` | Reads a UTF-8 file from disk, mapping I/O failures into [`crate::Error`]. |
| `crates/rebyte/src/engines/llm/work_files/mod.rs` | 41 | `fn` | `fresh_trial` | `pub(crate)` | Creates a clean `try<NN>` trial directory and its `include/<area>` folder, removing any prior attempt. |
| `crates/rebyte/src/engines/llm/work_files/mod.rs` | 64 | `fn` | `write_text` | `pub(crate)` | Writes UTF-8 `text` to `path`, creating parent directories as needed. |
| `crates/rebyte/src/engines/llm/work_files/mod.rs` | 80 | `struct` | `AcceptedCommit` | `pub(crate)` | Inputs for persisting an accepted candidate function to disk, unit DB, and optional embedding index. |
| `crates/rebyte/src/engines/llm/work_files/mod.rs` | 96 | `fn` | `commit_accepted_function` | `pub(crate)` | Writes optional updated header and unit source, updates `unit`'s row state and source path, |
