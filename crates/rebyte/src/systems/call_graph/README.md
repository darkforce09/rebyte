# Call Graph Readiness & Ephemeral Work Queue

Computes global bottom-up call-graph readiness across all unfinished functions in the active worktree, condenses mutual-recursion cycles via iterative Tarjan SCC condensation, assigns difficulty-weighted priority ranks, and persists the strictly ephemeral `cache.work_queue` table in `cache.db` (never touching `state.db::ops`).

## Key Capabilities

- **Tarjan SCC Condensation (`tarjan.rs`):** Iterative strongly connected component decomposition and topological level assignment across the full call graph without recursion-depth risk.
- **Soft-Ready Parked Fallback (`queue.rs`):** `parked` callees do not permanently deadlock callers; callers become soft-ready with a priority penalty so genuine leaves run first while progress never stalls.
- **Same-Class Batch Priority & `rebyte graph` (`queue.rs`, `mod.rs`):** Rewards `4–12` ready sibling functions per class for KV-cache reuse and powers `rebyte graph ready` and `rebyte graph levels`.
