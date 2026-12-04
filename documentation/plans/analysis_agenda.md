# Pre-Upgrade Analysis Agenda

**Status:** live

Checklist of data veins, telemetry measurements, and candidate ideas to inspect and weigh together before designing the next pipeline upgrade. Nothing here is pre-decided; each item points to the exact repository code, local data, or external reference needed to evaluate it directly.

---

## 0. Source and Location Directory

### Repository Code and Documentation

- Workspace manifest and guide: [Cargo.toml](/Cargo.toml), [AGENTS.md](/AGENTS.md), [Crate Boundary Rules](/documentation/standards/crate_boundary_rules.md), [Code and Documentation Standard](/documentation/standards/code_and_documentation.md)
- Active roadmap and plans: [Roadmap](/documentation/roadmap.md), [Ideas From Other Projects](/documentation/plans/prior_art_ideas.md), [Workspace Layout](/documentation/architecture/workspace_layout.md)
- Workspace crates: `/crates/{rebyte, rebyte_core, rebyte_peer, rebyte_storage, rebyte_ui}` and `/tools/{rebyte_report, xtask}`
- Reconstructed C++ corpus: `/engine/src/` and `/engine/include/`

### Local Machine Data and Toolchains (Gitignored)

- Live SQLite databases: `.rebyte/db/state.db` (signed operation log and its projections), `.rebyte/db/cache.db` (rebuildable caches: units, verdicts, embeddings), `.rebyte/db/telemetry.db` (`calls`, jobs, full prompt/reply/feedback texts), `.rebyte/db/analysis.db` (read-only Ghidra export and binary analysis)
- Local Rebyte config: `.rebyte/config/config.json`, `.rebyte/config/pipeline.json`, `.rebyte/config/peer.key`
- Managed toolchains: `.rebyte/tools/{msvc, msvc-wine, wine, ghidra, jdk}/`
  - Pinned compiler back end: `.rebyte/tools/msvc/VC/Tools/MSVC/14.43.34808/bin/HostX64/x64/c2.dll` (public PDB `c2.pdb`, ID `1B2DC36D0839957CEF5686BA3FB702371`, confirmed available on `msdl.microsoft.com`)
- Reference executables and vendor sources: `.workstation/reference/engine/{arma3_x64.exe, arma3server_x64.exe}`, `.workstation/reference/vendor/{archives, staged, upstream}/`
- Reference Ghidra exports: `.workstation/reference/decompiled/arma3_x64/` (`strings.tsv`, `callgraph-functions.tsv`, `callgraph-classes.tsv`, `functions.tsv`, `vtables.tsv`, `rtti-classes.tsv`, `rtti-tree.txt`, `data-references.tsv`, `summary.md`, `classes/`, `unattributed/`), plus sibling exports `.workstation/reference/decompiled/{arma3server_x64, PhysX_64, RTDynamics_64}/`

### External References and Prior-Art Codebases (Local Machine)

- Original Ghidra exporter in `a3-rust`: `/run/media/system/Disk_2/Projects/a3-rust/tools/re/ghidra/A3Export.java` and `/run/media/system/Disk_2/Projects/a3-rust/tools/re/a3re.py`
- Cloned reference decompilation projects (`/run/media/system/Main_storage/Projects/decomp_compare/`):
  - `c2scope` (upstream: https://github.com/NoahBPeterson/c2scope) — MSVC `c2.dll` tracer, NColor/register-allocator model, rewrite sweeps (`docs/c2/tracer.md`, `port-1700.md`, `ncolor.md`, `sched17.md`, `tools/helpersweep.py`, `tools/rwsweep.py`, `tools/ccache.py`)
  - `skyrim_decomp`, `fnv_decomp` (final report: https://fnvdecomp.com/), `botw`, `decomp.me`, `decomp.anything`, `scarface_decomp`, `CMR2Decomp`, `starcraft-match`, `reccmp`, `rea`, `ghidra-lisa`
- Fallout 4 contributor toolkit (`f4d`, upstream site: https://f4decomp.com/):
  - Archives: `/home/Samuel/Downloads/f4d-2026-11-24.zip`, `/home/Samuel/Downloads/f4d-linux-2026-11-25.1.zip`
  - Unpacked copy: `/home/Samuel/.gemini/antigravity/brain/afd1689a-23fa-45c4-bbf6-39f37bdacaad/scratch/f4d/f4d/` (`docs/tooling.md`, `docs/insights.md`, `docs/worker_plan.md`, `tools/permuter.py`, `tools/nmrewrite.py`, `tools/nearmiss.py`, `tools/llm_bakeoff.py`, `tools/plugins/tiny_decomp.py`)
- Earlier design notes and snapshots from the planning session (`/home/Samuel/.gemini/antigravity/brain/afd1689a-23fa-45c4-bbf6-39f37bdacaad/`):
  - `c2trace_integration_plan.md` (draft MSVC 14.43 pass-through `c2.dll` proxy + x64 hook plan)
  - `rebyte_pipeline.md`, `pipeline_design.md`, `rebyte_improvements.md`, `callgraph_example.md`, `callgraph_explorer.html`
  - `scratch/fnvdecomp.stats.json`, `scratch/f4decomp.stats.json`, `scratch/build_graph.py`

---

## 1. Export and Binary Data Veins to Audit

Audit everything already extracted from the game binaries that Rebyte is not mining yet:

1. **`strings.tsv` import into `analysis.db` (done: `strings` and `string_refs` tables exist).**
   - Data: `.workstation/reference/decompiled/arma3_x64/strings.tsv` (47,964 strings, ~17.8k referencing functions).
   - Code: [ghidra_tables.rs](/crates/rebyte_storage/src/core/schema/ghidra_tables.rs) and [workstation_setup/mod.rs](/crates/rebyte/src/systems/workstation_setup/mod.rs).
   - Analyze: What fraction of open and large functions have unique strings, asserts, or log messages?
2. **Serialization, config, and network field-mapping patterns (`ParamClassDbFunctions`, `SerializeClass`, `ParamArchive`, `NetworkMessage`, `ParamEntry`).**
   - Data: `.workstation/reference/decompiled/arma3_x64/{strings.tsv, callgraph-functions.tsv, classes/, unattributed/}`.
   - Code: `/crates/rebyte/src/engines/llm/header_synthesis/`.
   - Analyze: How many exact `(Class, offset, field_name, field_type, default_value)` tuples can be recovered deterministically from `RStringB("name") + Transfer(..., this + offset, ...)` calls (for example `FUN_140146520` + `FUN_14043f480`)?
3. **Inlined engine primitives (`RStringB`, `Ref<T>`, `SRef<T>`, `AutoArray<T>`, `MemAlloc`, `FindArray`).**
   - Data: `.workstation/reference/decompiled/arma3_x64/{classes/, unattributed/}` and `/engine/include/engine/`.
   - Analyze: What share of bytes in 1–5 KB open functions is repeated inlined destructor or container boilerplate (for example `~RStringB()` SRWLock + `FUN_140141280` + refcount free in `Editor3D::E3DObject::Attributes::FUN_1405ac8e0`)? If defined cleanly in `engine.h`, how much do functions shrink and do they still compile byte-identically?
4. **SQF command registration tables (`InitModuleGameState*`).**
   - Data: `.workstation/reference/decompiled/arma3_x64/strings.tsv` (~7.5k `InitModuleGameState*` strings), `.workstation/reference/engine/arma3_x64.exe` `.rdata`, and `classes/InitModuleGameState*.c`.
   - Analyze: How reliably can a static extractor map ~3,000 SQF command names, argument specs, and docstrings directly to their handler `FUN_14…` addresses?
5. **RTTI lambda and local-class mangled descriptors (526 entries containing `??`).**
   - Data: `.workstation/reference/decompiled/arma3_x64/{strings.tsv, rtti-classes.tsv}`.
   - Code: `/crates/rebyte/src/engines/llm/header_synthesis/`.
   - Analyze: How many exact C++ enclosing method signatures, `const` qualifiers, namespaces, and container template instantiations can feed header synthesis and type recovery?
6. **Original source paths, sibling binaries, and Rich header compiler builds.**
   - Data: `.workstation/reference/decompiled/arma3_x64/strings.tsv` (`d:\Bis\Source\Profile\Futura\lib\...`), `.workstation/reference/engine/{arma3_x64.exe, arma3server_x64.exe}`, `.workstation/reference/decompiled/{arma3server_x64, PhysX_64, RTDynamics_64}/`, `.workstation/reference/vendor/`.
   - Analyze: Does `arma3server_x64` expose extra symbols, strings, or un-inlined copies? Which third-party libraries were built with older MSVC builds (`27412`, `31114`, `34321`) versus 14.43 (`34808`), and which match vendored sources?
7. **Full call graph, missing virtual-call edges, and unwind boundaries.**
   - Data: `callees`, `vtables`, and `vtable_slots` in `.rebyte/db/analysis.db`; `.pdata` unwind table in `.workstation/reference/engine/arma3_x64.exe`.
   - Reference: [Ideas From Other Projects](/documentation/plans/prior_art_ideas.md) (#14) and `callgraph_example.md`.
   - Analyze: Global readiness, SCC cycles, CRT/library blockers (`0x141a3aef0` `memmove`, `cpp-runtime`), how many virtual calls can be linked via `vtable_slots`, and whether `.pdata` reveals mis-bounded Ghidra functions.

---

## 2. Current Corpus, Database, and Telemetry Audit

Measure where time, tokens, and failures actually go today:

1. **Token, retry, and cost profile by size band, ladder step, and failure mode.**
   - Data: `calls` in `.rebyte/db/telemetry.db` (texts in `call_trace`), `.rebyte/config/pipeline.json`.
   - Code: `/crates/rebyte/src/systems/call_debug/` (`rebyte inspect tuning`).
   - Analyze: Tokens/byte, try-1 pass rate, and retry cost across size buckets (`<150`, `150–300`, `300–500`, `500–1k`, `1k+`), and which ladder steps rarely convert.
2. **Prompt cache hit rate (~50% versus 95–98% in FNV).**
   - Data: `calls` (`cache_read_tokens`, `cache_write_tokens`) in `.rebyte/db/telemetry.db`.
   - Code: `/crates/rebyte/src/engines/llm/prompts/`, [resumed_session.rs](/crates/rebyte/src/systems/model_loop/state/resumed_session.rs).
   - Reference: `scratch/fnvdecomp.stats.json`.
   - Analyze: Where cache prefixes break across consecutive functions, and the measured effect of same-class batching, prefix ordering, warm sessions, and cache TTLs.
3. **Root-cause breakdown of `review`, `parked`, and `equivalent` functions.**
   - Data: `verdicts` in `.rebyte/db/cache.db` and `calls.divergence_kind` in `.rebyte/db/telemetry.db`.
   - Code: [classified_diff.rs](/crates/rebyte/src/engines/binary/disasm/classified_diff.rs).
   - Analyze: What share are register/scheduling-only (`r`) versus offset (`o`), immediate (`i`), symbol (`s`), missing/extra instructions, coverage gaps, or float diffs? This sets the real ceiling for `nmrewrite`/permuter, `c2trace`, coverage seeding, and prompt improvements.
4. **Cross-file signature and struct drift in reconstructed C++.**
   - Data: `/engine/src/` and `/engine/include/`.
   - Code: [verified_callees.rs](/crates/rebyte/src/engines/ghidra_data/verified_callees.rs), [callee_context.rs](/crates/rebyte/src/engines/ghidra_data/callee_context.rs).
   - Analyze: How many verified functions have conflicting local declarations across callers (like `FUN_1401437e0`'s ~50 variants) and duplicate local struct guesses?
5. **Measured ROI of current context features (embeddings, few-shot examples, callee bodies).**
   - Data: `.rebyte/db/cache.db` and `.rebyte/db/telemetry.db`.
   - Code: `/crates/rebyte/src/engines/llm/example_retrieval/`.
   - Analyze: Do retrieved examples lift try-1 acceptance enough to justify prompt tokens and backfill/sync cost once call-graph context is in place?
6. **Codebase, schema, and documentation hygiene.**
   - Files: [tables.rs](/crates/rebyte_storage/src/core/schema/tables.rs) (`verdicts`/`verdicts_v2`, `embeddings`/`embeddings_v2`, `calls` versus `callees` naming), remaining `REBYTE_*` env switches in `/crates/`, and stale documentation (for example [Workspace Layout](/documentation/architecture/workspace_layout.md) still citing `/data/`, `engine/units/`, and the older 12-crate layout).

---

## 3. Pipeline and Scheduling Ideas to Evaluate

Evaluate how these fit together and which ones supersede each other:

1. **Global call-graph scheduling versus `yield_queue`, `band_sweep`, and `claims`.**
   - Code: [yield_queue.rs](/crates/rebyte/src/systems/model_loop/state/yield_queue.rs), [selection/mod.rs](/crates/rebyte/src/systems/selection/mod.rs), `/crates/rebyte/src/systems/{band_sweep, claims}/`.
   - Reference: [Ideas From Other Projects](/documentation/plans/prior_art_ideas.md) (#15), `callgraph_example.md`, `rebyte_pipeline.md`.
   - Check: Per-function readiness (with soft-ready timeout for parked callees), bottleneck unblock priority, SCC cycle grouping, fixing `yield_queue`'s unit-local `open_set`, and unifying sweeps, claims, and yield ordering into one queue with small same-class leases.
2. **Difficulty scoring instead of raw byte size.**
   - Code: [ladder.rs](/crates/rebyte/src/engines/llm/catalog/ladder.rs) (`steps_for_size`), [attempt_loop.rs](/crates/rebyte/src/systems/model_loop/runners/attempt_loop.rs).
   - Check: Correlate structural complexity (basic blocks, branches, loops, field offsets, repetition/unrolling, unfinished callees) against actual retries and tokens in `calls` to see whether a difficulty score beats byte size for priority and model routing.
3. **Config-driven `Stage` pipeline, event bus, unified session, and header work items.**
   - Code: `/crates/rebyte/src/systems/model_loop/` (`attempt_loop.rs`, `parallel_functions.rs`, `on_accepted/`), `/crates/rebyte/src/systems/agent_session/`.
   - Reference: `pipeline_design.md`, `agent_pipeline_review.md`.
   - Check: Replacing fixed `run_escalation_loop` with config-defined stages; unifying one-shot and agent sessions; separating header edits into per-class work items to simplify `parallel_functions.rs` 3-way merges; moving post-accept side effects to event subscribers.
4. **Pluggable context providers with token budget and attribution.**
   - Code: [function_page.rs](/crates/rebyte/src/systems/model_loop/stages/function_page.rs), `/crates/rebyte/src/engines/llm/prompts/compaction/`, [callee_context.rs](/crates/rebyte/src/engines/ghidra_data/callee_context.rs).
   - Reference: `f4d` `tiny_decomp` hole seeds (`scratch/f4d/f4d/docs/tooling.md` §8.3).
   - Check: Always emitting all canonical callee signatures (removing `BTreeSet::take(28)`), budgeting bodies, 1-line callee summaries, caller return-value usage, unrolled-loop collapse, partial `HOLE_<off>` seeds from `pattern_generator`, and logging active providers per attempt in `telemetry.db`.
5. **Names as Data and Ghidra feedback loop.**
   - Code: [names_as_data.rs](/crates/rebyte/src/engines/ghidra_data/names_as_data.rs), `/crates/rebyte/src/engines/ghidra_sidecar/`.
   - Reference: [Ideas From Other Projects](/documentation/plans/prior_art_ideas.md) (#2, #6, #19).
   - Check: Adding provenance-tagged origins (`SqfCommand`, `RttiLambdaOwner`, `UniqueString`, `SourceFile`, `SerializeField`) with confidence; measuring whether pushing rebuilt class layouts and names back into Ghidra improves pseudo-C on 1 KB+ functions.
6. **Mined compiler-behavior knowledge base and local model bake-off.**
   - Reference: `f4d` `docs/insights.md` and `tools/llm_bakeoff.py`, [Ideas From Other Projects](/documentation/plans/prior_art_ideas.md) (#11), `scratch/fnvdecomp.stats.json`.
   - Check: Distilling recurring MSVC 14.43 quirks from `.rebyte/db/telemetry.db`; building a fixed 50–100 function benchmark suite to score ladders and test whether a local coder model is worth running for first tries.
7. **Additional local reference projects not yet audited.**
   - Code: `/run/media/system/Main_storage/Projects/decomp_compare/skyrim_decomp` (not yet in `prior_art_ideas.md`) and `/run/media/system/Main_storage/Projects/decomp_compare/fnv_decomp`.
   - Check: Any x64 or Bethesda C++ decompilation patterns or harness techniques worth carrying over.

---

## 4. Verification, Near-Miss, and Compiler-Matching Ideas to Evaluate

1. **Fuzzy match percentage and human `objdiff` GUI export.**
   - Code: [classified_diff.rs](/crates/rebyte/src/engines/binary/disasm/classified_diff.rs), [byte_compare/mod.rs](/crates/rebyte/src/engines/binary/byte_compare/mod.rs).
   - Reference: `objdiff` / `objdiff-core` (https://github.com/encounter/objdiff), `f4d` `tools/nearmiss.py`, `/run/media/system/Main_storage/Projects/decomp_compare/decomp.me`.
   - Check: Scoring aligned instructions in `classified_diff` (for retry progress, best-of-N ranking, and metrics) plus an `objdiff <addr>` COFF exporter for manual debugging.
   - Built: `rebyte diff fn` reports the per-region fuzzy match ([function_diff](/crates/rebyte/src/systems/function_diff/README.md)).
2. **Zero-token near-miss closers (`nmrewrite` and short-burst CPU permuter).**
   - Reference: `f4d` `tools/nmrewrite.py`, `tools/permuter.py`, `docs/tooling.md` (§8.7, §8.12); `c2scope` `/run/media/system/Main_storage/Projects/decomp_compare/c2scope/tools/helpersweep.py` and `rwsweep.py`.
   - Check: How many `equivalent`, `review`, or failed functions sit 1–10 instructions from `identical` and can be closed by deterministic diff-aimed rewrites plus short (~500-trial) CPU permuter bursts.
3. **Large-function decomposition and FastVM checkpoints.**
   - Code: `/crates/rebyte/src/engines/emulator/`, `/crates/rebyte/src/systems/verify/emulation_check/`.
   - Check: Skeleton-first generation, detecting inlined copies of already-done functions inside 1–30 KB targets, and checking register/memory checkpoints at region boundaries instead of only at function return.
   - Built: call-anchored regions and the structural audit (`rebyte diff audit`, agent `audit` tool) compare a large function one region at a time.
4. **MSVC 14.43 compiler tracer (`c2trace`).**
   - Reference: `c2trace_integration_plan.md`, `/run/media/system/Main_storage/Projects/decomp_compare/c2scope` (`docs/c2/tracer.md`, `port-1700.md`, `ncolor.md`, `sched17.md`), and pinned `.rebyte/tools/msvc/VC/Tools/MSVC/14.43.34808/bin/HostX64/x64/c2.dll` (public `c2.pdb` `1B2DC36D0839957CEF5686BA3FB702371`, 5 exports allowing a pass-through x64 proxy).
   - Check: Weigh the 1–3+ week research investment against Section 2 item 3 (the actual fraction of `review` and `equivalent` functions caused by register/scheduling diffs).
5. **Decompile-the-rebuilt comparison, non-code checks, and floating-point strictness.**
   - Code: `/crates/rebyte/src/systems/verify/`.
   - Reference: [Ideas From Other Projects](/documentation/plans/prior_art_ideas.md) (#1, #3, #5, #16).
   - Check: Ghidra-decompiling rebuilt objects versus original to localize structural mismatches; verifying globals, vtables, and `.rdata`; measuring whether `/fp:fast` float drift in `equivalent` simulation/physics code threatens multiplayer determinism.
   - Built: `rebyte diff kuna` decompiles the rebuilt object with Kuna and diffs it per call-anchored segment; `rebyte diff audit` diffs `.rdata` float constants by value.
6. **Compile and verify throughput (`wibo` versus Wine, Verifier service interface, P2P caches).**
   - Code: `/crates/rebyte/src/engines/msvc/`, `/crates/rebyte/src/daemon/`, `/crates/rebyte_peer/`.
   - Reference: [Ideas From Other Projects](/documentation/plans/prior_art_ideas.md) (#10), `c2scope` `tools/ccache.py`, `f4d` `docs/worker_plan.md`.
   - Check: Whether `wibo` runs 64-bit MSVC 14.43 cleanly and faster than Wine shards; putting compile/emulate behind a `Verifier` interface so idle peer CPU can help; sharing `.obj`, verdict, and trace caches via `iroh-blobs`.
7. **Regression checks, auto-requeueing, and live in-game hook-DLL testing.**
   - Code: `/crates/rebyte/src/systems/verify/`.
   - Reference: [Ideas From Other Projects](/documentation/plans/prior_art_ideas.md) (#4, #12, #13); `re3` / `OpenRCT2` hook-DLL pattern.
   - Check: Re-checking dependent functions on shared header edits, retrying open/parked functions after generator or checker upgrades, binary-free refactoring checks, and live hook-DLL testing inside `arma3_x64.exe` once subsystems complete.

---

## 5. Storage, Governance, and Readability Questions

1. **Data-discipline guardrails:** `clippy.toml` `disallowed_methods` blocking ad-hoc file writes outside `/crates/rebyte_storage/`; verifying `state.db` verdict source hashes against git in a `doctor` health check.
2. **P2P sync scope and claim leases:** Code in `/crates/rebyte_peer/` and `/crates/rebyte/src/systems/peer_sync/`. Decide whether large caches, embeddings, and traces sync via `iroh-blobs` on demand, and whether static area/byte claims become dynamic short leases with expiry and heartbeat.
3. **Toolchain flexibility:** Code in `/crates/rebyte/src/engines/msvc/` and `/crates/rebyte/src/systems/workstation_setup/`. Supporting an optional locally installed MSVC (with a version-mismatch warning against `14.43.34808`) alongside `.rebyte/tools/msvc`.
4. **Readability pass and `a3-rust` handoff:** Code in `/engine/` and `/run/media/system/Disk_2/Projects/a3-rust`. Reference [Ideas From Other Projects](/documentation/plans/prior_art_ideas.md) (#17) and `rebyte_improvements.md` (Section G). Marking compiler-coaxing code, building a DB symbol map with address tags, verifying idiomatic C++ refactors (real constructors, destructors, smart pointers, loops) with `rebyte verify`, and identifying what `a3-rust` needs most from the finished C++ baseline.
