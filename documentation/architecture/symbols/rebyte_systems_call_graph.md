# Symbols — `rebyte_systems_call_graph`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 24 | `struct` | `DigestContext` | `pub` | Snapshot of active and previously observed checker/generator digests used for Law-2-safe |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 34 | `struct` | `UnitQueueScore` | `pub` | Aggregated global call-graph scheduling score for one unit `(area, stem)`. |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 42 | `fn` | `is_finished` | `private` |  |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 60 | `fn` | `build_work_queue_rows` | `pub` | Pure function computing global `WorkQueueRow` entries for every unfinished function in `units`. |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 80 | `fn` | `build_work_queue_rows_with_digests` | `pub` | Like [`build_work_queue_rows`], also stamping `generator_digest`/`checker_digest` and tagging |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 275 | `fn` | `refresh_work_queue_at` | `pub` | Recomputes the global call-graph `work_queue` for the active worktree and persists it to |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 329 | `fn` | `requeued_rows` | `pub` | Refreshes and returns rows flagged for retry due to `checker_digest` or `generator_digest` bumps. |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 341 | `fn` | `stamp_generator_digest` | `pub` | Records the active `generator_digest` in `cache.cache_meta` after a pattern-generation pass. |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 350 | `fn` | `refresh_work_queue` | `pub` | Refreshes `cache.work_queue` for the active repository root. |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 355 | `fn` | `ready_rows` | `pub` | Refreshes and returns the top ready (`unfinished_deps == 0`) functions from `cache.work_queue`. |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 370 | `fn` | `level_summaries` | `pub` | Refreshes and returns per-topological-level counts across the condensed global call graph. |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 379 | `fn` | `summarize_unit_scores` | `pub` | Summarizes global `WorkQueueRow`s by `(area, stem)` for unit-level batch scheduling within |
| `crates/rebyte/src/systems/call_graph/queue.rs` | 443 | `fn` | `order_unit_candidates` | `pub` | Orders eligible `(address, bytes)` functions within one unit so: |
| `crates/rebyte/src/systems/call_graph/tarjan.rs` | 8 | `struct` | `CondensedGraph` | `pub` | Condensed SCC metadata computed over the set of active (`open` / `review`) call-graph nodes. |
| `crates/rebyte/src/systems/call_graph/tarjan.rs` | 23 | `fn` | `condense_call_graph` | `pub` | Computes strongly connected components, topological DAG levels, cross-SCC dependency counts, |
