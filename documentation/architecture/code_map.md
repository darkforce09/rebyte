# Code Map

**Status:** live

Generated from the `//!` purpose line of every non-test module by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

## crates/rebyte

| Path | Purpose |
| --- | --- |
| `build.rs` | The emulator's 128-bit atomics come from libatomic on Linux (GCC does not inline them). |
| `src/lib.rs` | Unified Arma 3 reconstruction engine library powering the `rebyte` CLI binary. |
| `src/main.rs` | `rebyte`: unified command-line entry point for engine reconstruction, |
| `src/cli/` | Command-line parsing and thin top-level dispatch; one file per command. |
| `src/cli/agent.rs` | CLI `agent` (agent-session) command dispatch. |
| `src/cli/arguments.rs` | Top-level CLI argument definitions and subcommand enum. |
| `src/cli/c2.rs` | `rebyte c2 …`: trace the MSVC back end (`c2.dll`) while it compiles one function. |
| `src/cli/claim.rs` | CLI `claim` command dispatch (area claim listing, search, add, and drop). |
| `src/cli/config.rs` | `rebyte config show\|set`: the project configuration held in the operation log. |
| `src/cli/daemon.rs` | `rebyte daemon` (headless daemon host and `status`/`stop`/`config` subcommands). |
| `src/cli/data.rs` | Thin CLI dispatch for `rebyte data id\|mark\|at\|export\|import`. |
| `src/cli/diff.rs` | `rebyte diff <fn\|audit\|kuna> <addr>`: read-only diff of one rebuilt function against the game. |
| `src/cli/doctor.rs` | CLI dispatch for `rebyte doctor` (workstation health checks and `--fix-stale` reconciliation). |
| `src/cli/embed.rs` | `rebyte embed backfill`: full-corpus semantic embedding backfill command. |
| `src/cli/generate.rs` | CLI `generate` (pattern-generator) command dispatch. |
| `src/cli/graph.rs` | `rebyte graph ready \| levels`: inspect global call-graph readiness, Tarjan SCC cycles, |
| `src/cli/inspect.rs` | Thin CLI dispatch for `rebyte inspect <stats\|unit\|fn\|verdict\|calls\|call\|history\|tuning\|claims\|waivers\|worktrees\|similar\|insights>`. |
| `src/cli/job_show.rs` | `rebyte jobs show <id>`: a job's parameters, its progress from the calls it made, and what |
| `src/cli/jobs.rs` | `rebyte jobs`, `rebyte stop`, `rebyte pause`, `rebyte resume`, `rebyte pools`, and |
| `src/cli/library.rs` | CLI `library` command dispatch (third-party archive and vendor-source matching). |
| `src/cli/llm.rs` | Thin CLI dispatch for `rebyte llm <prompt\|list\|show\|ladder\|ping>`. |
| `src/cli/objdiff.rs` | `rebyte objdiff <addr>`: exports Win64 COFF `.obj` pairs + `objdiff.json` for interactive diffing. |
| `src/cli/peer.rs` | Thin CLI dispatch for `rebyte peer ...` and `rebyte relay`. |
| `src/cli/run.rs` | CLI `run` command dispatch (model-loop batch execution or daemon submission). |
| `src/cli/setup.rs` | CLI `setup` command dispatch. |
| `src/cli/split.rs` | CLI `split` command dispatch (function-row splitting). |
| `src/cli/status.rs` | CLI `status` command dispatch (fixed-width text table). |
| `src/cli/subcommand_arguments.rs` | Nested subcommand action enums (`daemon`, `waive`, `sync`, `inspect`, `embed`, `worktree`, |
| `src/cli/submit_job.rs` | Thin-client IPC job submission helper forwarding heavy commands to the daemon. |
| `src/cli/sweep.rs` | CLI `sweep` command dispatch (band progress table or band sweep job). |
| `src/cli/trial.rs` | CLI dispatch for `rebyte trial` (read-only fixed-dataset A/B benchmark harness). |
| `src/cli/ui.rs` | CLI `ui` command launching the native desktop window. |
| `src/cli/value_parsers.rs` | Clap value parsers for hexadecimal addresses and positive integer flags. |
| `src/cli/verify.rs` | CLI `verify` command dispatch (daemon job submission or standalone verification/selftest). |
| `src/cli/waive.rs` | CLI `waive` command dispatch (`list`, `inspect`, `sign`, and `revoke`). |
| `src/cli/watch.rs` | CLI `rebyte watch` runner printing JSON status snapshots. |
| `src/daemon/` | Background daemon process owning the local IPC socket, persistent job queue, database writer, and scheduler. |
| `src/daemon/job_kinds/` | Maps stored daemon job kinds and JSON parameters to their in-process command runners. |
| `src/daemon/job_kinds/param_change.rs` | Parameter changes applied to a paused job before it resumes: worker count and ladder. |
| `src/daemon/job_kinds/params.rs` | Serde parameter structs and defaults decoded from JSON payloads for each daemon job kind. |
| `src/daemon/job_kinds/test_hold.rs` | Deterministic `test_hold` job (enabled only by `REBYTE_ENABLE_TEST_JOBS`) for daemon IPC integration tests. |
| `src/daemon/jobs/` | Persistent SQLite-backed job queue, startup recovery, session tracking, and fair dispatch. |
| `src/daemon/jobs/control.rs` | Job cancellation, pause, resume, and daemon shutdown propagation. |
| `src/daemon/jobs/crash_recovery.rs` | Startup crash reconciliation and recording of classes edited before a crash. |
| `src/daemon/jobs/dispatch.rs` | Background fair round-robin dispatcher loop for queued jobs. |
| `src/daemon/jobs/git_head.rs` | Reads the current Git branch name and HEAD commit hash from a checkout, supporting |
| `src/daemon/jobs/queue.rs` | Job submission, active counts, idle detection, and bounded status summaries. |
| `src/daemon/jobs/sessions.rs` | Worktree session registration and read-only listing in `rebyte.db`. |
| `src/daemon/jobs/worker.rs` | Per-job OS worker thread spawning, panic isolation, ordered event forwarding, and completion. |
| `src/daemon/server/` | Daemon startup, exclusive locking, accept loop, signal/idle watchers, and status broadcasting. |
| `src/daemon/server/client_session.rs` | Per-client NDJSON IPC session: handshake, commands, live subscriptions, and attached job streams. |
| `src/engines/` | Pure domain engines: MSVC compilation and back-end tracing, PE/COFF binary analysis, Unicorn emulation, Ghidra metadata, and LLM primitives. |
| `src/engines/binary/` | Reads the original executable and compiled object files, links rebuilt functions for |
| `src/engines/binary/byte_compare/` | Is a compiled function byte-identical to the original? |
| `src/engines/binary/call_sites/` | CodeView `.debug$S` / `.debug$T` call-site & procedure signature extraction. |
| `src/engines/binary/call_sites/call_site_map.rs` | Indirect call-site signature map and deterministic cache-key hashing. |
| `src/engines/binary/call_sites/codeview.rs` | CodeView C13 record constants and little-endian / numeric-leaf readers. |
| `src/engines/binary/call_sites/extract.rs` | CodeView `S_CALLSITEINFO` and `S_*PROC32*` extractor for COFF `.debug$S` sections. |
| `src/engines/binary/call_sites/type_table.rs` | CodeView `.debug$T` type-table parser and Win64 ABI callable resolver. |
| `src/engines/binary/constant_guard/` | Static proof that a conditional jump of a function can only go one way: the register its |
| `src/engines/binary/constant_guard/flags.rs` | The flags a compare leaves, as the conditional jumps read them. |
| `src/engines/binary/constant_guard/float_limit.rs` | A float that is greater in magnitude than a limit is not zero. |
| `src/engines/binary/constant_guard/growth.rs` | A jump that asks whether a count has room for one more, behind a jump that said it has none. |
| `src/engines/binary/constant_guard/kept_local.rs` | A jump whose compare tests a local of the running call that the function filled with a |
| `src/engines/binary/constant_guard/own_frame.rs` | Proof that a compare of two pointers can only come out unequal: one side is the address of |
| `src/engines/binary/constant_guard/reach.rs` | Which instructions of a function can run once its one-way jumps go their one way. |
| `src/engines/binary/constant_guard/retest.rs` | A jump that reads flags an earlier jump has already settled. |
| `src/engines/binary/constant_guard/sign.rs` | A jump whose compare sets a register of known sign against a constant of the other sign. |
| `src/engines/binary/constant_guard/stored.rs` | A jump whose compare tests a memory cell the function filled with a constant just before. |
| `src/engines/binary/disasm/` | x86-64 disassembly wrapper and queries over the original executable and compiled code. |
| `src/engines/binary/disasm/call_patterns.rs` | Call/jump decoding, compared global pointer extraction, result-sign tests, stack probes, and |
| `src/engines/binary/disasm/callee_registers.rs` | Static proof of Win64 volatile registers preserved across pure-leaf direct callees. |
| `src/engines/binary/disasm/cfg_outline.rs` | Deterministic `SK²Decompile`-style structural CFG outline for large functions (`>= 1,000 B`). |
| `src/engines/binary/disasm/classified_diff.rs` | Classified `asm-differ`-style side-by-side x86-64 instruction diff. |
| `src/engines/binary/disasm/control_flow.rs` | Control-flow graph extraction for coverage-guided seeding and waiver inspection, and the |
| `src/engines/binary/disasm/eh_skeleton.rs` | Pure-Rust PE64 `.pdata`/`.xdata` MSVC C++ EH (`FuncInfo`) parser and RAII object-lifetime |
| `src/engines/binary/disasm/engine.rs` | Thread-local Capstone x86-64 disassembly engine and operand-target helpers. |
| `src/engines/binary/disasm/instruction_diff.rs` | Normalised x86-64 instruction diff between orig and recomp functions. |
| `src/engines/binary/disasm/jump_steps.rs` | Minimal decoded instruction steps for splitting merged code blocks. |
| `src/engines/binary/disasm/listing.rs` | Assembly listings, data-reference extraction, missed-instruction snippets, and data formatting. |
| `src/engines/binary/disasm/loop_collapse.rs` | Deterministic unrolled-loop detector and machine-code listing collapser (`iced-x86`). |
| `src/engines/binary/disasm/missed_proofs.rs` | What the proofs of one-way jumps say of a stretch of unreached instructions, in the words |
| `src/engines/binary/disasm/missed_triage.rs` | Read-only static triage classification for unreached instruction clusters in `rebyte waive inspect`. |
| `src/engines/binary/disasm/orig_analysis.rs` | Cached single-pass static disassembly analysis of an original function. |
| `src/engines/binary/disasm/pdata_check.rs` | PE64 `.pdata` (`RUNTIME_FUNCTION`) boundary cross-check against Ghidra function spans. |
| `src/engines/binary/disasm/region_skeleton.rs` | CFG + call/loop/EH/pseudo-C region partitioner for large functions (`>= 2,000 B`). |
| `src/engines/binary/disasm/seed_constants.rs` | Single-pass instruction offset, seed-constant and object-field extraction from orig functions. |
| `src/engines/binary/disasm/ways.rs` | From which instructions of a function a given instruction can be reached. |
| `src/engines/binary/object_file/` | Object files as the compiler writes them: sections, symbols, relocations. |
| `src/engines/binary/object_file/coff_writer.rs` | Pure-Rust Win64 AMD64 COFF `.obj` writer for exporting target game functions to `objdiff`. |
| `src/engines/binary/object_file/index.rs` | Lazily built per-object symbol, function-boundary, and jump-table indexes for [`ObjectFile`]. |
| `src/engines/binary/orig_image/` | The game's executable as addressable bytes. |
| `src/engines/binary/recomp_link/` | Recompiled function and reachable object sections linked near the orig image. |
| `src/engines/binary/signature/` | Where a function's arguments and result live, from its undecorated declaration. |
| `src/engines/c2trace/` | Traces the MSVC back end (`c2.dll`) during a real compile: staged proxy toolchain, public |
| `src/engines/c2trace/hooks/` | Hook requests, planned hooks and the proxy config text that installs them. |
| `src/engines/c2trace/hooks/spec.rs` | Typed value specs: what a hook reads from registers and memory, and how the proxy prints it. |
| `src/engines/c2trace/hooks/steal.rs` | Plans the bytes a hook displaces: whole instructions, checked safe, with relocation descriptors. |
| `src/engines/c2trace/layout/` | Verified addresses, structure offsets and tables of the pinned MSVC 14.43.34808 `c2.dll`. |
| `src/engines/c2trace/layout/emission.rs` | Code emission: the encoder, the `/FA` listing printer, and the IL tuple fields they read. |
| `src/engines/c2trace/layout/fpfast.rs` | The `/fp:fast` float-compare simplifier in the SSA optimizer (RVAs). |
| `src/engines/c2trace/layout/ncolor.rs` | `NColor`, the 14.43 x64 register allocator, and its duplicate-spill pass (RVAs and offsets). |
| `src/engines/c2trace/layout/scheduler.rs` | The 14.43 list scheduler: function RVAs, DAG structure offsets and the priority model. |
| `src/engines/c2trace/layout/stackpack.rs` | `StackPack`, the 14.43 stack-frame slot packer, and the frame calculator (RVAs and rules). |
| `src/engines/c2trace/log/` | Decodes the proxy's trace log into typed events. |
| `src/engines/c2trace/run/` | Compiles one unit with the stock or staged compiler, optionally traced, and proves that tracing |
| `src/engines/c2trace/run/identity.rs` | Object-file identity: proves a traced compile produced exactly the stock compile's output. |
| `src/engines/c2trace/staging/` | The traced toolchain: a private copy of the pinned `HostX64/x64` folder whose `c2.dll` is the |
| `src/engines/c2trace/staging/proxy_build.rs` | Builds the proxy `c2.dll` from `/native/c2trace/` with the pinned MSVC tools. |
| `src/engines/c2trace/symbols/` | `c2.dll` image and symbols: PE records, the public `c2.pdb`, and name to address resolution. |
| `src/engines/c2trace/symbols/fetch.rs` | Downloads a PDB from Microsoft's public symbol server and checks it matches its image. |
| `src/engines/c2trace/symbols/pdb_index.rs` | Reads `c2.pdb` (Microsoft's public symbols for the back end) into a flat symbol list. |
| `src/engines/c2trace/symbols/pe.rs` | The few PE32+ records the tracer reads that the shared image parser does not: the CodeView |
| `src/engines/emulator/` | Hybrid x86-64 emulator: pure-Rust `FastVM` with lazy zero-syscall Unicorn 2.1.5 fallback. |
| `src/engines/emulator/core/` | Core Unicorn emulator lifecycle, address-space layout, per-run state, and run execution. |
| `src/engines/emulator/core/fast_hash.rs` | Zero-dependency deterministic fast hasher and compact 64-byte-line `WriteMap`. |
| `src/engines/emulator/core/memory_map.rs` | Address layout, page limits, stack boundaries, physical pools, and overridable-memory checks. |
| `src/engines/emulator/core/overrides.rs` | Per-seed overrides applied by coverage search: memory bytes, stand-in call answers, and value bias. |
| `src/engines/emulator/core/registers.rs` | Register, virtual-to-physical translation, and stack-slot helpers for Unicorn hooks. |
| `src/engines/emulator/core/run_cleanup.rs` | Post-run memory isolation: reverse undo replay, targeted TB invalidation, and zero-syscall TLB flush. |
| `src/engines/emulator/core/run_one.rs` | Single seeded run execution: Unicorn resume loop and result materialization. |
| `src/engines/emulator/core/run_result.rs` | Emulation run inputs (`RunSpec`) and outputs (`Run`, `TracedRun`, `Call`, `Status`). |
| `src/engines/emulator/core/run_setup.rs` | Per-run state reset, shared Win64 entry-frame seeding, and Unicorn register isolation. |
| `src/engines/emulator/core/run_state.rs` | Mutable per-run emulation state shared with Unicorn memory, TLB, and block hooks. |
| `src/engines/emulator/core/stand_in_logic.rs` | Backend-agnostic stand-in call argument decoding, return synthesis, volatile register |
| `src/engines/emulator/core/vm.rs` | Hybrid per-thread emulator lifecycle: lightweight pure-Rust `FastVM` (~40 KiB) with lazy |
| `src/engines/emulator/fast_vm/` | Pure-Rust pre-decoded x86-64 virtual machine (`FastVM`) with one-time `iced-x86` decoding, |
| `src/engines/emulator/fast_vm/decode/` | One-time `iced-x86` decoding into the compact pre-decoded `FastVM` IR. |
| `src/engines/emulator/fast_vm/decode/decode_sse.rs` | SSE/SSE2/SSSE3/SSE4.1 mnemonic mapping for the `FastVM` one-time decoder. |
| `src/engines/emulator/fast_vm/decode/decoder.rs` | One-time `iced-x86` decoder compiling x86-64 machine code into dense [`CompiledProgram`]. |
| `src/engines/emulator/fast_vm/decode/ir.rs` | Compact pre-decoded x86-64 intermediate representation for `FastVM`. |
| `src/engines/emulator/fast_vm/exec/` | Instruction execution handlers and lazy x86-64 RFLAGS evaluation for `FastVM`. |
| `src/engines/emulator/fast_vm/exec/exec_bit.rs` | Bit test/scan, conditional move/set, lock atomic, string, and flag instructions for `FastVM`. |
| `src/engines/emulator/fast_vm/exec/exec_int.rs` | Core x86-64 integer data movement, stack, and ALU execution for `FastVM`. |
| `src/engines/emulator/fast_vm/exec/exec_mul_div.rs` | Shift, rotate, double-shift, multiply, and divide execution for `FastVM`. |
| `src/engines/emulator/fast_vm/exec/exec_sse.rs` | SSE/SSE2/SSE4.1 vector data movement, shuffle, bitwise, and floating-point arithmetic. |
| `src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | SSE/SSE2/SSE4.1 floating-point compares, rounding, dot product, conversions, and MXCSR ops. |
| `src/engines/emulator/fast_vm/exec/exec_sse_int.rs` | SSE2/SSSE3/SSE4.1 packed integer arithmetic, shuffle, unpack, pack, and insert/extract ops. |
| `src/engines/emulator/fast_vm/exec/flags.rs` | Exact lazy x86-64 RFLAGS engine (`CF/PF/AF/ZF/SF/OF/DF`) for `FastVM`. |
| `src/engines/emulator/fast_vm/runtime/` | `FastVM` execution runtime: CPU register file, zero-syscall memory model, Win64 setup, |
| `src/engines/emulator/fast_vm/runtime/checkpoints.rs` | Trace-only `FastVM` region checkpoints and hang back-edge localization. |
| `src/engines/emulator/fast_vm/runtime/cpu.rs` | Compact L1-resident x86-64 CPU register file for `FastVM`. |
| `src/engines/emulator/fast_vm/runtime/dataflow.rs` | Trace-only bounded backward dataflow slicer for `FastVM` divergence diagnosis and concolic |
| `src/engines/emulator/fast_vm/runtime/limits.rs` | The limits of a run that a caller of the fast VM may change. |
| `src/engines/emulator/fast_vm/runtime/memory.rs` | Pure-Rust zero-syscall memory model for `FastVM`: hot stack, dirty-line L1 cache, and fast paths. |
| `src/engines/emulator/fast_vm/runtime/memory_slow.rs` | Slow-path page walking, dirty-line overlays, and stand-in writes for [`FastMemory`]. |
| `src/engines/emulator/fast_vm/runtime/run.rs` | Monomorphized pure-Rust `FastVM` execution loop, coverage tracking, and fault handling. |
| `src/engines/emulator/fast_vm/runtime/setup.rs` | Per-run Win64 state setup for `FastVM`, delegating seeding to `core/run_setup.rs`. |
| `src/engines/emulator/fast_vm/runtime/stand_in.rs` | Inline pure-Rust stand-in call & stack-probe adapter for `FastVM`, delegating call |
| `src/engines/emulator/hooks/` | Unicorn memory-fault, write, trace-read, basic-block, lazy-page, and stand-in call hooks. |
| `src/engines/emulator/hooks/access_hooks.rs` | Unicorn memory-write, home-guard, trace-read, and basic-block hooks. |
| `src/engines/emulator/hooks/lazy_pages.rs` | Zero-syscall `UC_TLB_VIRTUAL` page resolution and deterministic lazy page filling. |
| `src/engines/emulator/hooks/stand_in_calls.rs` | Stand-in call handling when execution branches outside the function under test, |
| `src/engines/emulator/seeded_values/` | Seeded values: what untouched memory, arguments and stubbed results hold. |
| `src/engines/ghidra_data/` | Reads the Ghidra analysis database of orig and shapes it for prompts and generators. |
| `src/engines/ghidra_data/call_arity_census.rs` | Deterministic x86-64 call-site register-write arity census for unverified callees. |
| `src/engines/ghidra_data/call_graph.rs` | Cached Ghidra call graph and bottom-up function ordering within a unit. |
| `src/engines/ghidra_data/callee_context.rs` | Formats direct callee signatures, return-by-value ABI notes, and compact bodies for prompts. |
| `src/engines/ghidra_data/callee_summary.rs` | Deterministic zero-LLM 1-line summaries of verified C++ function bodies for prompt context |
| `src/engines/ghidra_data/class_layout.rs` | RTTI inheritance chains, vftable summaries, constructor pseudo-C, and C++ class identifiers. |
| `src/engines/ghidra_data/database_access.rs` | Cached access to Ghidra function metadata, pseudo-C bodies, and the orig executable image. |
| `src/engines/ghidra_data/engine_header.rs` | Cached reader for the shared read-only `engine/engine.h` (+ optional `engine/primitives.h`) |
| `src/engines/ghidra_data/field_table.rs` | Scans Ghidra pseudo-C for `this + offset` and `param_N + offset` field accesses. |
| `src/engines/ghidra_data/mined_context.rs` | Formats per-function statically mined facts from `analysis.db` (`sqf_commands`, `strings`, |
| `src/engines/ghidra_data/names_as_data.rs` | Read-only provenance-tagged symbol name hints ("Names as Data") derived from Ghidra symbols, |
| `src/engines/ghidra_data/synthetic_functions.rs` | Classifies compiler-synthesized functions such as import thunks, deleting destructors, and adjustor thunks. |
| `src/engines/ghidra_data/verified_callees.rs` | Live in-memory index of verified C++ function signatures, compact bodies, and vtable-slot |
| `src/engines/ghidra_data/vtable_index.rs` | Process-cached Ghidra vftable indexes by class name and by virtual address, plus [`VftableLookup`] adapter. |
| `src/engines/kuna/` | Mandatory managed Kuna decompiler engine (`.rebyte/tools/kuna/`): |
| `src/engines/kuna/assertions.rs` | Pure-C `--assert @FILE` generator for Kuna PE64 decompilation. |
| `src/engines/kuna/obj_diff.rs` | Structural C-level diff between original PE64 Kuna pseudo-C and compiled trial COFF `.obj` |
| `src/engines/kuna/runner.rs` | Subprocess runner and CI-mockable [`KunaRunner`] trait for PE64 and COFF `.obj` decompilation. |
| `src/engines/kuna/semantic_diff.rs` | Line diff of two Kuna pseudo-C bodies of the same function (the game's and a compiled |
| `src/engines/llm/` | LLM engine: model providers, prompt templates and compaction, reply parsing/fixups, header synthesis, few-shot retrieval, call logging, stop rules, and trial files. |
| `src/engines/llm/call_log/` | Per-attempt model-call records and their persistence: one `calls` row per call, with the |
| `src/engines/llm/call_log/record.rs` | The typed call record a model call produces and its conversion to the stored `calls` row |
| `src/engines/llm/catalog/` | Compiled model catalog: providers, models and efforts, four-layer tuning resolution |
| `src/engines/llm/catalog/default_ladders.rs` | Compiled default ladders, used when `.rebyte/config/pipeline.json` is missing |
| `src/engines/llm/catalog/error.rs` | Errors of model references and ladders checked against the catalog. |
| `src/engines/llm/catalog/global.rs` | Tool-wide default of every tuning field: the bottom layer every profile starts from. |
| `src/engines/llm/catalog/ids.rs` | Provider and effort identifiers with their stable string forms. |
| `src/engines/llm/catalog/ladder.rs` | Typed ladders built from the machine-local `.rebyte/config/pipeline.json` (the |
| `src/engines/llm/catalog/model.rs` | Catalog models and `provider/model[:effort]` references to them. |
| `src/engines/llm/catalog/resolve.rs` | Four-layer profile resolution (global, provider, model, effort) and the profile hash. |
| `src/engines/llm/catalog/tuning.rs` | `Tuning` (one layer's overrides) and `Profile` (fully resolved settings), generated from one |
| `src/engines/llm/catalog/values.rs` | Value types of the tuning fields: prompt handles and the small enums each setting takes. |
| `src/engines/llm/example_retrieval/` | Semantic and structural retrieval of similar verified engine functions as prompt examples. |
| `src/engines/llm/example_retrieval/backfill.rs` | Retired semantic embedding backfill (`rebyte embed backfill`) — no-op stub. |
| `src/engines/llm/example_retrieval/embedding_client.rs` | Gemini `:batchEmbedContents` HTTP client (parameterized by output dimension) |
| `src/engines/llm/example_retrieval/insn_ngram_index.rs` | Local zero-API instruction 3-gram + banded Levenshtein similarity index (`coddog`-style). |
| `src/engines/llm/example_retrieval/insn_ngram_math.rs` | Instruction tokenization and early-exit banded Levenshtein similarity for the local |
| `src/engines/llm/example_retrieval/inspect_similar.rs` | Interactive inspection of top-ranked similar verified functions for `inspect similar`. |
| `src/engines/llm/example_retrieval/ranked_retrieval.rs` | Full-corpus local structural + cached-cosine retrieval and prompt example formatting. |
| `src/engines/llm/example_retrieval/structural_features.rs` | Structural fingerprints, bitmask encoding, cosine similarity, and canonical embedding text. |
| `src/engines/llm/example_retrieval/verified_corpus.rs` | Local verified function corpus and in-memory instruction n-gram updates. |
| `src/engines/llm/header_synthesis/` | Deterministic C++ class header synthesis from Ghidra RTTI, vtables, field accesses, and signatures, with LLM fallback. |
| `src/engines/llm/header_synthesis/class_header.rs` | Renders synthesized single- and multiple-inheritance C++ class headers with offset assertions. |
| `src/engines/llm/header_synthesis/field_types.rs` | Maps Ghidra cast types to naturally aligned MSVC C++ struct field types. |
| `src/engines/llm/header_synthesis/llm_fallback.rs` | Model-driven class header preparation when deterministic header synthesis does not produce a compiling header. |
| `src/engines/llm/header_synthesis/member_signature.rs` | Extracts MSVC C++ return and parameter types from Ghidra member pseudo-C declarations. |
| `src/engines/llm/header_synthesis/reserved_names.rs` | Reserved C++ keywords, shared engine type names, and plausible struct/vtable bounds. |
| `src/engines/llm/header_synthesis/unit_header.rs` | Builds and MSVC-verifies a unit's C++ class header from Ghidra data without calling a model. |
| `src/engines/llm/header_synthesis/vtable_specs.rs` | Parses and validates per-subobject vtable slot tables for class header synthesis. |
| `src/engines/llm/model_reply/` | Parses model replies into unit code and header edits, applies header patches, and runs pre-compile fixups and guards. |
| `src/engines/llm/model_reply/auto_repair.rs` | Deterministic zero-token pre-compile sanitizer and one-shot `no-build` micro-repair. |
| `src/engines/llm/model_reply/auto_repair_rules.rs` | Additional deterministic `no-build` micro-repair rules for opaque pointer forward |
| `src/engines/llm/model_reply/extern_guard.rs` | Same-TU `extern` overload / arity clash guard and Law-2-safe same-arity reconciler. |
| `src/engines/llm/model_reply/header_edit.rs` | Applies full or search-replace header edits from model replies against on-disk and active session headers. |
| `src/engines/llm/model_reply/header_field_directive.rs` | Deterministic `// HEADER_FIELDS` directive applier that splits `pad_*` byte arrays at exact |
| `src/engines/llm/model_reply/header_patch.rs` | Parses and applies `<<<<<<< SEARCH` / `=======` / `>>>>>>> REPLACE` header patches. |
| `src/engines/llm/model_reply/hole_guard.rs` | Law 2 placeholder guard refusing any candidate containing unfilled `HOLE_` or `REBYTE_HOLE` |
| `src/engines/llm/model_reply/raw_offset_guard.rs` | Pre-compile guard refusing `this` pointer-offset casts and helper subclasses that bypass class headers. |
| `src/engines/llm/model_reply/reply_blocks.rs` | Extracts fenced `// UNIT`, `// HEADER`, and `// HEADER_PATCH` blocks from model replies. |
| `src/engines/llm/model_reply/text_scan.rs` | Character-level C++ identifier, comment/string masking, and word-boundary scanning helpers. |
| `src/engines/llm/model_reply/unit_code_fixups.rs` | Mechanical unit-source fixups applied to candidate C++ blocks before compiling. |
| `src/engines/llm/prompts/` | Prompt templates, small-model checklist, placeholder rendering, compaction, and cache-prefix splitting. |
| `src/engines/llm/prompts/compaction/` | Prompt compaction helpers for headers, class layouts, unit sources, and retry handoffs. |
| `src/engines/llm/prompts/compaction/header_compaction.rs` | Folds dummy vtable slots and unrelated non-virtual declarations in large class headers for prompts. |
| `src/engines/llm/prompts/compaction/insn_pre_hints.rs` | Dynamic per-function MSVC 14.43 x64 codegen pre-hints derived directly from decoded |
| `src/engines/llm/prompts/compaction/layout_compaction.rs` | Compacts Ghidra class-layout vtable listings to the slots relevant to a target function. |
| `src/engines/llm/prompts/compaction/loop_collapse.rs` | Pure-Rust pseudo-C unrolled-loop collapser for large Kuna/Ghidra decompilations. |
| `src/engines/llm/prompts/compaction/retry_prompt.rs` | Formats stateless single-turn retry prompts and prior-step escalation handoff summaries. |
| `src/engines/llm/prompts/compaction/source_compaction.rs` | Compacts a unit's `.cpp` source for prompt inclusion while preserving callees and referenced declarations. |
| `src/engines/llm/prompts/templates/` | Prompt page templates, small-model checklist, placeholder rendering, and system-cache splitting. |
| `src/engines/llm/prompts/templates/agent_page.rs` | Prompt template for interactive multi-turn agent sessions with checker and inspection tools. |
| `src/engines/llm/prompts/templates/function_page.rs` | Prompt template for single-function C++ reconstruction in the model loop. |
| `src/engines/llm/prompts/templates/header_page.rs` | Prompt template for model-authored C++ class headers. |
| `src/engines/llm/prompts/templates/render.rs` | Placeholder substitution and static/dynamic prompt splitting for system-prompt caching. |
| `src/engines/llm/prompts/templates/reply_guards.rs` | Reply-format guards appended after the prompt by the providers whose backends would |
| `src/engines/llm/prompts/templates/small_model_guide.rs` | Concise Ghidra-to-MSVC translation checklist appended for smaller models. |
| `src/engines/llm/prompts/templates/system_prompts.rs` | System prompts for code-generation calls and interactive agent sessions. |
| `src/engines/llm/providers/` | Model backends behind one [`Provider`] trait: each folder holds one provider's transport, |
| `src/engines/llm/providers/agy/` | `agy` provider: the Antigravity CLI in strict stream-json mode. The turn is streamed on |
| `src/engines/llm/providers/agy/models.rs` | Antigravity CLI (`agy`): provider defaults and model table. The effort is part of the model |
| `src/engines/llm/providers/agy/pool.rs` | Persistent `agy --input-format stream-json --output-format stream-json` process pool. |
| `src/engines/llm/providers/agy/reply.rs` | Parses `agy` stream-json output and maps its result envelope onto [`ModelReply`], with |
| `src/engines/llm/providers/claude/` | `claude` provider: Claude Code in print mode (`claude -p`) with no tools, from an empty |
| `src/engines/llm/providers/claude/models.rs` | Claude Code CLI (`claude -p`): provider defaults and model table. Everything not set here |
| `src/engines/llm/providers/claude/reply.rs` | Maps the `claude -p --output-format json` reply onto [`ModelReply`], classifying output |
| `src/engines/llm/providers/gemini_api/` | `gemini-api` provider: the Google Gemini REST API with free-tier rate pacing, key rotation, |
| `src/engines/llm/providers/gemini_api/call.rs` | Async Gemini REST request loop with quota pacing, key rotation, and thinking-config fallback. |
| `src/engines/llm/providers/gemini_api/models.rs` | Gemini model chains, free-tier rate limits, effort-suffix parsing, alias expansion, and the |
| `src/engines/llm/providers/gemini_api/quota_pool.rs` | Process-wide Gemini rate pacer, multi-model lease allocator, and SQLite quota persistence. |
| `src/engines/llm/providers/gemini_api/quota_slots.rs` | Per-(key, model) 60-second sliding-window RPM/TPM and daily exhaustion tracking. |
| `src/engines/llm/providers/gemini_api/reply.rs` | Parses Gemini REST JSON replies and classifies quota, rate-limit, model-unavailable, and truncation errors. |
| `src/engines/llm/providers/gemini_api/request.rs` | Builds Google Gemini `generateContent` JSON request bodies for Gemini and Gemma models. |
| `src/engines/llm/providers/muse/` | `muse` provider: the Muse CLI (`muse exec --json`) on the contributor tier with every tool |
| `src/engines/llm/providers/muse/models.rs` | Muse CLI (`muse exec`): provider defaults and model table. Everything not set here comes |
| `src/engines/llm/providers/muse/reply.rs` | Sums the newline-delimited JSON events of one `muse exec --json` run into its reply text, |
| `src/engines/llm/providers/muse_api/` | `muse-api` provider: the Muse contributor Messages API over HTTPS. The client keeps each |
| `src/engines/llm/providers/muse_api/models.rs` | Muse Messages API over HTTPS: provider defaults and model table. Everything not set here |
| `src/engines/llm/providers/muse_api/reply.rs` | Parses a Muse Messages API response into its text, token usage and stop reason. |
| `src/engines/llm/providers/shared/` | Code every provider shares: request and reply types, the record of what a call sent, the |
| `src/engines/llm/providers/shared/fake_caller.rs` | Deterministic file-backed test double for offline harness runs (`REBYTE_FAKE_CALLS`). |
| `src/engines/llm/providers/shared/https_post.rs` | Async and blocking HTTPS JSON POST helpers (via `curl -K` ephemeral 0600 header configs) and shared Tokio runtime bridge. |
| `src/engines/llm/providers/shared/prepared_call.rs` | What a call sends: the `CallRequest` a caller builds, and the `PreparedCall` a provider turns |
| `src/engines/llm/providers/shared/reply.rs` | Uniform reply types, token usage, error classification, prompt modes, and the reply |
| `src/engines/llm/providers/shared/run_child.rs` | Subprocess execution with process-group isolation, non-blocking pipes, and timeout/stop guards. |
| `src/engines/llm/providers/shared/sent_call.rs` | What one call actually sent, kept on its reply for the call log: provider, effort, profile |
| `src/engines/llm/providers/shared/session.rs` | Session ids, the stop check every transport polls, and the in-memory conversation history |
| `src/engines/llm/stop_rules/` | Run-level stop checks, amortized output-token budget enforcement, and quota-group failure guards. |
| `src/engines/llm/work_files/` | Per-function trial workspace paths (`.rebyte/trials/`), clean per-attempt trial folders, text file I/O, and accepted-function persistence. |
| `src/engines/msvc/` | Runs the pinned Microsoft C/C++ compiler and demangler natively on Windows or through Wine, with an object cache. |
| `src/engines/msvc/compile/` | Single-file, batched `/MP`, and micro-batch coalesced compilation with content-addressed |
| `src/engines/msvc/compile/batch_compile.rs` | Single-file and batched `/MP` compilation backed by the content-addressed object cache. |
| `src/engines/msvc/compile/compile_coalescer.rs` | Micro-batch compiler helper for compiling multiple independent candidate `.cpp` files |
| `src/engines/msvc/compile/object_cache.rs` | Content-addressed `.obj` cache keys, transitive `#include` scanning, and batch partitioning. |
| `src/engines/msvc/compile/pch.rs` | Content-addressed MSVC precompiled header (`/Yc` / `/Yu` / `/Fp`) cache for `engine/engine.h`. |
| `src/engines/msvc/compile/portable_key.rs` | Portable cross-OS `.obj` cache keys for Linux (Wine) <-> Windows MSVC cache sharing. |
| `src/engines/msvc/toolset/` | Pinned MSVC compiler toolset lookup, `cl.exe` argument formatting, version banners, |
| `src/engines/msvc/toolset/compile_arguments.rs` | Builds `cl.exe` command-line arguments, Windows/Wine paths, and system include directories. |
| `src/engines/msvc/toolset/demangle.rs` | Demangles MSVC-decorated C++ symbols via `undname.exe`, cached in memory and in `rebyte.db`. |
| `src/engines/msvc/toolset/error_hints.rs` | Targeted build-error hints for common MSVC diagnostics and conflicting symbol declarations. |
| `src/engines/msvc/toolset/version.rs` | Queries and parses the compiler version banner reported by `cl.exe`. |
| `src/engines/msvc/wine/` | Native Windows and sharded Linux Wine execution layer for pinned MSVC tools. |
| `src/engines/msvc/wine/install_cleanup.rs` | Disables MSVC's `vctip.exe` telemetry helper under Wine so `cl.exe` does not spawn crash dialogs. |
| `src/engines/msvc/wine/run_tool.rs` | Runs pinned MSVC executables with process-group timeouts, immediate-stop support, and pipe draining. |
| `src/engines/msvc/wine/wine_launcher.rs` | Builds the native or Wine command prefix and keeps a persistent `wineserver` warm on Linux. |
| `src/engines/msvc/wine/wine_shards.rs` | Sharded Linux Wine prefix pool for eliminating single-`wineserver` IPC lock contention. |
| `src/error.rs` | Unified error type for `rebyte` (compiler, analysis, checker, harness, sweep, and CLI). |
| `src/runtime/` | Shared process-wide infrastructure: fair slot scheduling, resilient worker pools, caller outage guards, and scoped git helpers. |
| `src/runtime/git/` | Shared scoped `git` command, status, staging, commit, and push helpers. |
| `src/runtime/quota_outage/` | In-memory caller-pool quota outage guard halting failing pools without `STOP*` files. |
| `src/runtime/slot_scheduler/` | Process-wide fair limiter for compiles and emulations, cap on model calls in flight per |
| `src/runtime/slot_scheduler/fair_queue.rs` | Round-robin fair permit queue across worktree sessions with per-waiter baton wakeups. |
| `src/runtime/slot_scheduler/global.rs` | Process-wide global scheduler handle installed by `rebyte daemon` (with lazy test fallback). |
| `src/runtime/slot_scheduler/memory_gate.rs` | Process-wide slot caps, Linux `/proc/meminfo` & `/proc/pressure/memory` sampling, |
| `src/runtime/slot_scheduler/model_slots.rs` | Process-wide cap on model calls in flight per quota group, shared by every job of the |
| `src/runtime/slot_scheduler/permits.rs` | RAII permit guards for compile slots, emulator slots, and live agent records. |
| `src/runtime/slot_scheduler/snapshot.rs` | Live scheduler telemetry snapshot assembly (slot usage, memory/PSI, active jobs, outages). |
| `src/runtime/test_support/` | Fixtures shared by unit tests: a started operation log and project configuration in a |
| `src/runtime/worker_pool/` | Persistent on-demand OS thread pool that runs work items in parallel, retries panicking items once, |
| `src/systems/` | High-level reconstruction, verification, matching, claiming, sweeping, and reporting systems. |
| `src/systems/agent_session/` | Multi-turn tool-using agent session for a single hard function and standalone batch runner. |
| `src/systems/agent_session/session/` | Turn loop orchestrating one multi-turn tool-using agent session for a single function. |
| `src/systems/agent_session/session/batch_run.rs` | Standalone batch runner executing interactive agent sessions across matching units and functions. |
| `src/systems/agent_session/session/outcome.rs` | Per-turn call logging, progress printing, next-prompt assembly, and post-loop session parking. |
| `src/systems/agent_session/session/page.rs` | Session workspace setup and initial `AGENT_PAGE` rendering for one agent session. |
| `src/systems/agent_session/session/session_state.rs` | Per-session mutable state, best-attempt ranking and persistence, and stateless prompt assembly. |
| `src/systems/agent_session/session/tool_turn.rs` | Executes all parsed tool calls of one agent turn and collects their outputs and verdicts. |
| `src/systems/agent_session/session/turn_loop.rs` | Single model turn of an agent session: stop checks, model call, truncation/error handling, and loop guard. |
| `src/systems/agent_session/tools/` | Tool parsing, read-only inspection tools, check/review execution, and read-only loop guard. |
| `src/systems/agent_session/tools/audit_tool.rs` | Agent `audit` tool: one part of the structural diff of the last compiled candidate |
| `src/systems/agent_session/tools/check_tool.rs` | Evaluates agent `check` and `finish_review` tool calls against MSVC and the emulator. |
| `src/systems/agent_session/tools/inspect_tools.rs` | Read-only binary, Ghidra pseudo-C, and sandboxed source inspection tools for agent sessions. |
| `src/systems/agent_session/tools/loop_guard.rs` | Agent-session read-only tool key adapter and display labels backed by |
| `src/systems/agent_session/tools/tool_call.rs` | Parses fenced JSON tool-call blocks and attached C++ blocks from agent model replies. |
| `src/systems/band_sweep/` | Size-band sweeps across engine areas: band progress summaries, model-loop execution, |
| `src/systems/band_sweep/progress_table.rs` | Size-band progress snapshot collection and table rendering for `rebyte sweep list`. |
| `src/systems/band_sweep/skipped_functions.rs` | Cached discovery of compiler-generated and import-thunk addresses skipped by size-band sweeps. |
| `src/systems/c2_tools/` | `rebyte c2`: compiler back-end reports built on the `c2trace` engine (setup and doctor, symbol |
| `src/systems/c2_tools/browse/` | `rebyte c2 symbols` and `rebyte c2 dis`: search the back end's public symbols and read its code. |
| `src/systems/c2_tools/fpfast/` | `rebyte c2 fpfast`: the `/fp:fast` compare-negation fold in `SSAOptimizer::SimplifyFloatCmp`. |
| `src/systems/c2_tools/fpfast/repro.rs` | The eight-case reproducer of the `/fp:fast` fold rule, and the listing of what each case |
| `src/systems/c2_tools/il/` | `rebyte c2 il`: the back end's final IL tuples next to the instructions they became. |
| `src/systems/c2_tools/regs/` | `rebyte c2 regs`: `NColor` register-allocation candidates in processing order, with priority, |
| `src/systems/c2_tools/regs/dds.rs` | `rebyte c2 dds`: `NColDetectDuplicateSpills`, which renames spilled constants back to their |
| `src/systems/c2_tools/regs/render.rs` | Text form of the allocator report. |
| `src/systems/c2_tools/regs/subsume.rs` | `rebyte c2 subsume`: why `NColSubsumption` merged two lifetimes into one register candidate |
| `src/systems/c2_tools/sched/` | `rebyte c2 sched`: the list scheduler's dependence DAG and issue order, per scheduled block. |
| `src/systems/c2_tools/setup/` | `rebyte c2 setup` and `rebyte c2 doctor`: install and check the traced toolchain. |
| `src/systems/c2_tools/setup/self_test.rs` | The zero-perturbation self-test: one real unit compiled three ways (stock toolchain, staged |
| `src/systems/c2_tools/slots/` | `rebyte c2 slots`: how `StackPack` packed the stack frame. |
| `src/systems/c2_tools/slots/frame.rs` | Frame-pointer placement read from a compiled prologue: `rbp - rsp` once the prologue is done. |
| `src/systems/c2_tools/slots/render.rs` | Text form of the frame-packer report. |
| `src/systems/c2_tools/target/` | Resolves what a `rebyte c2` command traces: a function address (unit, flags, includes and |
| `src/systems/c2_tools/trace/` | `rebyte c2 trace`: an ad-hoc trace with hooks given on the command line, printed one event per |
| `src/systems/c2_tools/tracer/` | Shared tracing session for every `rebyte c2` report: opens the staged toolchain and symbols, |
| `src/systems/c2_tools/tracer/cache.rs` | Trace caching in `cache.db`: keys, records, and stored reports. |
| `src/systems/c2_tools/tracer/sites.rs` | One hook per site: the proxy can patch an address once, so probes that hook the same site |
| `src/systems/c2_tools/why/` | `rebyte c2 why`: why a near-miss function compiles differently from the game. |
| `src/systems/c2_tools/why/compare.rs` | Static facts about one function's code, read the same way from the game image and from our |
| `src/systems/c2_tools/why/diagnose.rs` | Ties each difference between the game and our build to the traced decision behind it. |
| `src/systems/call_debug/` | Reads the call record back: filtered call lists, one call with its stored texts from |
| `src/systems/call_debug/inspect.rs` | Read-only SQLite inspection queries (`stats`, `unit`, `fn`, `verdict`, `claims`, `waivers`, |
| `src/systems/call_debug/logs.rs` | `rebyte logs <job>`: prints a job's log file, without `DEBUG` lines unless asked, and with |
| `src/systems/call_debug/tuning.rs` | `inspect tuning`: groups `calls` rows by chosen dimensions and computes the rates that |
| `src/systems/call_graph/` | Global call-graph readiness, iterative Tarjan SCC cycle condensation, difficulty-weighted |
| `src/systems/call_graph/queue.rs` | Builds and persists the strictly ephemeral `cache.work_queue` table from live unit states, |
| `src/systems/call_graph/tarjan.rs` | Iterative Tarjan strongly connected component (SCC) decomposition and topological level |
| `src/systems/claims/` | Area + byte-size claims (`claim.add`/`claim.drop` operations, cached in `rebyte.db`), |
| `src/systems/claims/command.rs` | `rebyte claim` command execution (`list`, `free`, `add`, `drop`). |
| `src/systems/claims/inventory.rs` | Claimed and unclaimed function counts across areas for a byte-size band. |
| `src/systems/claims/inventory_text.rs` | Human-readable table and JSON rendering for `rebyte claim list` and `rebyte claim free`. |
| `src/systems/claims/rules.rs` | Overlap rules, ownership lookup, and conflict checks for area + byte-band claims. |
| `src/systems/claims/saved_claims.rs` | Loading claims from the checkout's cache of the operation log and saving them as operations. |
| `src/systems/doctor/` | Workstation and repository diagnostics (`rebyte doctor [--json] [--fix-stale]`). |
| `src/systems/doctor/checks.rs` | Individual diagnostic probes for `rebyte doctor` and Law 2 stale-review reconciliation. |
| `src/systems/function_diff/` | Read-only diff of one rebuilt function against the game: exact bytes, fuzzy instruction |
| `src/systems/function_diff/analysis.rs` | Combines both decoded sides of one function: call alignment, regions, per-region |
| `src/systems/function_diff/calls.rs` | Call sequences of both sides and their alignment: the longest common subsequence of |
| `src/systems/function_diff/constants.rs` | Read-only constants the SSE code of each side loads (`0.5f`, `__xmm@` masks), counted by |
| `src/systems/function_diff/decoded.rs` | Decodes one function's machine code into instructions whose references (call targets, |
| `src/systems/function_diff/frame.rs` | Stack frame shape of one side: the prologue (pushed registers, frame pointer, stack |
| `src/systems/function_diff/kuna_view.rs` | Kuna-vs-Kuna view: decompiles the game's function and the compiled object's function with |
| `src/systems/function_diff/regions.rs` | Splits both sides of a function into regions that start at the same aligned call, so a |
| `src/systems/function_diff/render.rs` | Plain-text rendering of the `rebyte diff` reports. |
| `src/systems/function_diff/report.rs` | Report data for `rebyte diff fn` and `rebyte diff audit`, serialisable for `--json`. |
| `src/systems/function_diff/target.rs` | Loads one function's two sides: the game's bytes, and the compiled object, either compiled |
| `src/systems/insights/` | Mined MSVC 14.43 compiler insights cookbook (`rebyte inspect insights` and opt-in prompt |
| `src/systems/insights/miner.rs` | Deterministic MSVC 14.43 compiler-insight miner over `telemetry.db::calls`. |
| `src/systems/insights/prompt.rs` | Symptom-based relevance ranking and bounded Markdown prompt formatting for mined MSVC 14.43 |
| `src/systems/library_match/` | Matches open functions against pinned MSVC archives or compiled vendor sources and marks proven hits `library`. |
| `src/systems/library_match/candidates.rs` | Extracts candidate functions from COFF objects and checks them against orig byte slices. |
| `src/systems/library_match/emulate_unmatched.rs` | Emulator-proof pass for remaining unmatched library targets using 5,000-seed verification. |
| `src/systems/library_match/match_passes.rs` | Multi-pass exact-seed, call-graph propagation, and folded COMDAT/ICF tie-break matching. |
| `src/systems/library_match/options.rs` | Options, default archive lists, and summary types for library matching. |
| `src/systems/library_match/run.rs` | End-to-end runner for the `library` command across MSVC archives and compiled vendor sources. |
| `src/systems/llm_dry_run/` | Builds the exact first-turn prompt and request a model call would send for one function, |
| `src/systems/llm_dry_run/catalog_view.rs` | Text and JSON views of the compiled model catalog, one resolved profile, and one local |
| `src/systems/llm_dry_run/ping.rs` | `llm ping`: one tiny real call through a provider's `prepare` and `execute`, touching no |
| `src/systems/model_loop/` | Per-function write, compile, check, and retry loop over the steps of a ladder. |
| `src/systems/model_loop/fixers/` | Re-export facade for pre-compile guards/fixups, diff-aimed near-miss micro-rewriting, |
| `src/systems/model_loop/fixers/nmrewrite.rs` | Bounded opt-in diff-aimed near-miss micro-rewriter (`nmrewrite`). |
| `src/systems/model_loop/fixers/nmrewrite_rules.rs` | Expression, register-allocation, loop-guard, alias-pin, polarity, and atomic micro-rewrite |
| `src/systems/model_loop/fixers/nmrewrite_scan.rs` | Comment/string-safe C++ text scanning helpers and loop/branch/operand micro-rewrite rules |
| `src/systems/model_loop/on_accepted/` | Shared persistence helper for functions accepted by serial and parallel model-loop workers. |
| `src/systems/model_loop/runners/` | Serial and parallel function/unit runners, shared escalation loop, batch orchestration, and area commits. |
| `src/systems/model_loop/runners/attempt_loop.rs` | Shared escalation-step and per-attempt model-call loop used by serial and parallel workers. |
| `src/systems/model_loop/runners/attempt_stages.rs` | Passive state types and per-step helper stages for [`super::attempt_loop`]. |
| `src/systems/model_loop/runners/attempt_types.rs` | Inputs, outputs and the evaluator hook of the shared escalation loop, and its cached |
| `src/systems/model_loop/runners/best_of_n.rs` | Best-of-N parallel sampling on the first try of the first step, when the step lists `samples`. |
| `src/systems/model_loop/runners/commit_area.rs` | Records dirty units and creates a local git commit for one reconstructed area, carrying the |
| `src/systems/model_loop/runners/function_parallel.rs` | Parallel per-function model loop executed against an immutable header and source snapshot. |
| `src/systems/model_loop/runners/function_serial.rs` | Serial per-function model loop: pattern generation shortcut, escalating model tries, and agent handoff. |
| `src/systems/model_loop/runners/parallel_functions.rs` | Dependency layering, three-way header merging, and rebase commits for parallel per-function runs. |
| `src/systems/model_loop/runners/run.rs` | Entry point for running the model loop across named areas and classes. |
| `src/systems/model_loop/runners/staged_waves.rs` | Decoupled pure per-model/effort wave execution (ladder `staged_waves`) to eliminate both |
| `src/systems/model_loop/runners/unit_run.rs` | Per-unit model-loop orchestration across serial and parallel intra-unit dependency layers. |
| `src/systems/model_loop/stages/` | Per-attempt model-loop stages: prompt rendering, candidate verification, timeout retries, reporting, and agent handoff. |
| `src/systems/model_loop/stages/agent_escalation.rs` | Escalates an unresolved function from the model loop to the interactive agent session. |
| `src/systems/model_loop/stages/c2_hints.rs` | Retry-prompt compiler-decision hints from a traced compile of the attempt (`rebyte c2 why`). |
| `src/systems/model_loop/stages/context_providers.rs` | Pluggable prompt context providers strictly below `# Task`, per-call attribution JSON, |
| `src/systems/model_loop/stages/continuation_page.rs` | Compact continuation prompts for warm intra-unit and cross-unit resumed sessions. |
| `src/systems/model_loop/stages/function_check.rs` | Compiles, checks, sibling-verifies, and commits or diagnoses one serial candidate attempt. |
| `src/systems/model_loop/stages/function_page.rs` | Renders full function prompt pages and compact intra-unit continuation prompts. |
| `src/systems/model_loop/stages/pipeline.rs` | Config-driven composable [`Stage`] pipeline for per-function reconstruction. |
| `src/systems/model_loop/stages/serial_commit.rs` | Persists an accepted serial candidate (with Law 2 placeholder guard and header coordination). |
| `src/systems/model_loop/stages/skeleton_split.rs` | Opt-in warm-session `HOLE_0x...` skeleton-first splitting for large functions (`>= 2,000 B`). |
| `src/systems/model_loop/stages/timeout_retry.rs` | Serialized uncontended emulator retry for candidates that time out under parallel load. |
| `src/systems/model_loop/stages/try_report.rs` | Records one completed model-loop attempt in the call log, prints its progress summary, and |
| `src/systems/model_loop/state/` | Run/job option structs, intra-unit resumed session state, synchronous [`EventBus`], |
| `src/systems/model_loop/state/event_bus.rs` | Synchronous lifecycle [`EventBus`] for model-loop side effects and observability. |
| `src/systems/model_loop/state/header_coordinator.rs` | Per-class [`HeaderCoordinator`] serializing concurrent edits to the same header and |
| `src/systems/model_loop/state/options.rs` | The `run` command's arguments (clap and daemon job parameters alike), the resolved run |
| `src/systems/model_loop/state/resumed_session.rs` | Session reused across sibling functions of one unit (and optionally across consecutive units |
| `src/systems/model_loop/state/yield_queue.rs` | Yield-ranked unit queue and adaptive intra-unit concurrency for `free_*` units. |
| `src/systems/pattern_generator/` | Deterministic pattern recognition and clone propagation for open functions without a model. |
| `src/systems/pattern_generator/clones/` | Clone propagation: matches open functions against structurally identical accepted exemplars |
| `src/systems/pattern_generator/clones/index.rs` | In-memory index of accepted exemplar functions keyed by exact and constant-varying skeleton hashes. |
| `src/systems/pattern_generator/clones/instantiate.rs` | Exact-clone and constant-varying-clone C++ instantiation from matched exemplars. |
| `src/systems/pattern_generator/clones/literal_rewrite.rs` | Checked integer and floating-point literal rewriting for constant-varying clones. |
| `src/systems/pattern_generator/clones/ranking.rs` | Exemplar ranking and candidate lookup for exact and constant-varying clones. |
| `src/systems/pattern_generator/clones/rewrite.rs` | Whole-word identifier substitution, orig symbol scanning, and leading declaration splitting. |
| `src/systems/pattern_generator/clones/skeleton.rs` | Normalized instruction and control-flow skeletons for exact and constant-varying clone matching. |
| `src/systems/pattern_generator/clones/skeleton_match.rs` | T3 (offset-shifted) and T2+T3 (constant- and offset-varying) skeleton hashing and matching. |
| `src/systems/pattern_generator/patterns/` | Machine-code pattern recognisers that emit verified C++ for common engine idioms without a model. |
| `src/systems/pattern_generator/patterns/composite_ctor/` | Pattern recogniser for straight-line composite constructors (`composite-ctor`). |
| `src/systems/pattern_generator/patterns/composite_ctor/emit.rs` | C++ statement, parameter list, and function emission for composite constructors. |
| `src/systems/pattern_generator/patterns/composite_ctor/field_layout.rs` | Struct field typing and padded layout builder for composite constructors. |
| `src/systems/pattern_generator/patterns/composite_ctor/scan_mov.rs` | `mov` instruction handler on [`CtorScanState`]. |
| `src/systems/pattern_generator/patterns/composite_ctor/scan_simd_stores.rs` | SIMD constant load and store handlers on [`CtorScanState`]. |
| `src/systems/pattern_generator/patterns/composite_ctor/scan_simple.rs` | `xchg`, `test` ref-increment copy, `add`, `xor`, SIMD zero, and `lea` handlers on [`CtorScanState`]. |
| `src/systems/pattern_generator/patterns/composite_ctor/state.rs` | Symbolic register values, constructor step records, and scan state for composite constructors. |
| `src/systems/pattern_generator/patterns/composite_dtor/` | Pattern recogniser for composite Arma 3 destructors (`composite-dtor`). |
| `src/systems/pattern_generator/patterns/composite_dtor/cleanup_actions.rs` | Step types and free/post-zero/delete sequence parsers for composite destructors. |
| `src/systems/pattern_generator/patterns/composite_dtor/emit.rs` | C++ statement and function emission for composite destructors. |
| `src/systems/pattern_generator/patterns/composite_dtor/field_layout.rs` | Struct field typing and padded layout builder for composite destructors. |
| `src/systems/pattern_generator/patterns/composite_dtor/scan_mov.rs` | `mov` instruction handler on [`DtorScanState`]. |
| `src/systems/pattern_generator/patterns/composite_dtor/scan_simple.rs` | Simple instruction handlers and register-state helpers on [`DtorScanState`]. |
| `src/systems/pattern_generator/patterns/composite_dtor/scan_test.rs` | `test` instruction handler (null-checked release/free and scalar-delete guard) on [`DtorScanState`]. |
| `src/systems/pattern_generator/patterns/scalar_deleting_dtor/` | Pattern recogniser for MSVC scalar deleting destructors (`scalar-deleting-dtor-*`). |
| `src/systems/pattern_generator/patterns/scalar_deleting_dtor/delete_kind.rs` | Parses the guarded `if (flags & 1)` deallocation sequence of a scalar deleting destructor. |
| `src/systems/pattern_generator/patterns/scalar_deleting_dtor/emit.rs` | Epilogue verification and C++ emission for scalar deleting destructors. |
| `src/systems/pattern_generator/patterns/scalar_deleting_dtor/scan.rs` | Straight-line prologue and destructor-body scan before the scalar-delete guard. |
| `src/systems/pattern_generator/patterns/simple/` | Straightforward single-idiom machine-code pattern recognisers and shared x86-64 register tables. |
| `src/systems/pattern_generator/patterns/simple/alloc_vtable_ctor.rs` | Pattern recogniser for allocator-plus-vtable factory constructors (`alloc-vtable-ctor`). |
| `src/systems/pattern_generator/patterns/simple/copy_ctor.rs` | Pattern recogniser for straight-line memberwise copy constructors (`plain-copy-ctor`). |
| `src/systems/pattern_generator/patterns/simple/init_thread_singleton.rs` | Pattern recogniser for MSVC thread-safe static local singleton getters (`init-thread-singleton`). |
| `src/systems/pattern_generator/patterns/simple/plain_ctor.rs` | Pattern recogniser for straight-line plain constructors (`plain-ctor`). |
| `src/systems/pattern_generator/patterns/simple/pointer_dispatch.rs` | Pattern recogniser for pointer-matching dispatch chains (`nmma-ptr-match`). |
| `src/systems/pattern_generator/patterns/simple/ref_counted_ctor.rs` | Pattern recogniser for reference-counted global constructors (`nmra-ref-ctor`). |
| `src/systems/pattern_generator/patterns/simple/ref_release.rs` | Pattern recognisers for atomic reference-counted member and global release functions. |
| `src/systems/pattern_generator/patterns/simple/registers.rs` | Register-family, Win64 volatility, and register-state helpers for composite pattern recognisers. |
| `src/systems/pattern_generator/patterns/simple/rtti_type_chain.rs` | Pattern recogniser for RTTI / `IsType` address-comparison chains (`rtti-type-chain`). |
| `src/systems/pattern_generator/patterns/simple/thunks.rs` | Pattern recognisers for tail forwarders, adjustor thunks, and member-pointer forwarders. |
| `src/systems/pattern_generator/patterns/simple/tiny_functions.rs` | Pattern recognisers for 1- to 2-instruction functions (empty void, constant returns, global and field accessors). |
| `src/systems/pattern_generator/runner/` | Pattern and clone generation execution runners, instruction decoder, compile isolation, and block rendering. |
| `src/systems/pattern_generator/runner/bulk_run.rs` | Standalone bulk pattern and clone generation across areas or units. |
| `src/systems/pattern_generator/runner/bulk_unit.rs` | Per-unit probe staging, compile isolation, sibling verification, and commits for bulk generation. |
| `src/systems/pattern_generator/runner/compile_isolation.rs` | Binary-splitting compile isolation so one failing candidate never poisons its unit batch. |
| `src/systems/pattern_generator/runner/decoded_insn.rs` | Lightweight x86-64 instruction decoder (`Copy` Capstone IDs) and C++ type helpers for the pattern generator. |
| `src/systems/pattern_generator/runner/dependents.rs` | Ordering of a unit's hits and re-writing of accepted generated functions that declare a hit. |
| `src/systems/pattern_generator/runner/digest.rs` | Content digest over the deterministic pattern recognisers and clone-propagation engine. |
| `src/systems/pattern_generator/runner/header_patch.rs` | Safe zero-token header stub patching and cross-unit dependent verification for member-function |
| `src/systems/pattern_generator/runner/render_block.rs` | Renders recognised functions into `// ---- 0x<addr>` C++ blocks with conflict-free `extern` scoping. |
| `src/systems/pattern_generator/runner/single_function.rs` | Single-function pattern and clone generation attempt invoked before model escalation. |
| `src/systems/pattern_generator/runner/unit_files.rs` | Source section, model-free header, and unified accepted-function commit helpers. |
| `src/systems/peer_sync/` | Connects a checkout to `rebyte_peer` and implements the `rebyte peer`, `rebyte relay`, |
| `src/systems/peer_sync/cache_commands.rs` | Workflows for `rebyte peer cache status` and `rebyte peer cache sync [peer]`, plus the |
| `src/systems/peer_sync/data_commands.rs` | Workflow implementations for `rebyte data <id\|mark\|at\|export\|import>`: commit-trailer data |
| `src/systems/peer_sync/data_file.rs` | The operation log as a JSON file, for two machines that cannot reach each other over the |
| `src/systems/peer_sync/node.rs` | Glue between a checkout and `rebyte_peer`: log access, the peer key, `peer.json`, the daemon's |
| `src/systems/peer_sync/peer_commands.rs` | Workflow implementations for `rebyte peer <init\|id\|invite\|join\|list\|remove\|role\|status\|sync\|set>` |
| `src/systems/row_split/` | Cuts unit function rows whose byte range wrongly includes a separate jumped-to block of code. |
| `src/systems/selection/` | The functions a command works on: areas or classes, explicit addresses, states, a size range |
| `src/systems/session/` | Unified LLM turn driver, seamless same-model [`WarmCarry`] escalation, and shared |
| `src/systems/session/driver.rs` | Unified single-turn model invocation, activity tracking, and warm-to-cold fallback driver |
| `src/systems/session/guards.rs` | Deduplicated turn lifecycle guards shared by `model_loop` and `agent_session`: |
| `src/systems/session/warm_carry.rs` | Session execution modes and [`WarmCarry`] handoff state enabling zero-cold-start escalation |
| `src/systems/status/` | Fixed-width CLI status table (`rebyte status`). |
| `src/systems/status/table.rs` | Fixed-width `rebyte status` table rendering and summary reporting. |
| `src/systems/trial/` | Read-only fixed-dataset A/B benchmark harness (`rebyte trial`). |
| `src/systems/trial/report.rs` | Metric aggregation and Markdown/stdout report rendering for `rebyte trial`. |
| `src/systems/trial/runner.rs` | Isolated read-only variant execution against immutable per-function repository snapshots. |
| `src/systems/trial/spec.rs` | Variant specification parsing and deterministic target dataset loading for `rebyte trial`. |
| `src/systems/verify/` | Equivalence verification system: shared check types, library verification, emulation checks, coverage search, signed waivers, unit judgement, `verify`, and `selftest`. |
| `src/systems/verify/check_types/` | Shared per-function verification types, check budgets, and execution configuration. |
| `src/systems/verify/command/` | Unit verification command (`verify`), `--changed` selection, `--update` settlement, and reopening. |
| `src/systems/verify/command/changed_units.rs` | Git diff scanning and include-graph filtering for `verify --changed`. |
| `src/systems/verify/command/check_unit.rs` | Per-unit verification: checks default, custom, and MSVC-archive rows and formats result lines. |
| `src/systems/verify/command/custom_sources.rs` | Pre-compiles shared custom and vendor source files once per `verify` run. |
| `src/systems/verify/command/float_audit.rs` | Read-only bit-exact IEEE-754 & `/fp:precise` multiplayer float audit for SSE `equivalent` functions. |
| `src/systems/verify/command/reopen.rs` | Applies `verify --update` state promotions and safe source reopening to unit files. |
| `src/systems/verify/command/run.rs` | Top-level `verify` command loop: batch precompilation, parallel checking, timeout retry, and updates. |
| `src/systems/verify/command/settle.rs` | Decision rules for `verify --update` settlement and small text formatting helpers. |
| `src/systems/verify/command/source_block.rs` | Removes a function block or definition from a unit's C++ source when reopening a row. |
| `src/systems/verify/coverage_search/` | Coverage search engine that seeks seeds and overrides reaching uncovered branches. |
| `src/systems/verify/coverage_search/batch.rs` | Parallel wave evaluation of independent Phase 2 coverage-search candidates. |
| `src/systems/verify/coverage_search/call_writes.rs` | Overrides that make a stand-in call write memory the function reads afterwards: a field of a |
| `src/systems/verify/coverage_search/candidate_report.rs` | Debugging aid (`REBYTE_EXPLAIN_UNREACHED`): for each jump the search leaves open, what became |
| `src/systems/verify/coverage_search/concolic.rs` | Concolic frontier solver backed by `FastVM`'s traced instruction & dataflow log. |
| `src/systems/verify/coverage_search/explain.rs` | Debugging aid (`REBYTE_EXPLAIN_UNREACHED`): for each reached conditional branch that still |
| `src/systems/verify/coverage_search/last_stage.rs` | Last stage of the coverage search: overrides the stages before it do not make, tried for |
| `src/systems/verify/coverage_search/pointer_mutations.rs` | Self-referential (`base + disp`) and 8-byte pointer-pair mutations for Phase 2 coverage search. |
| `src/systems/verify/coverage_search/refill.rs` | The check that lets a guessed fill of a stack object run: our candidate's own run must show |
| `src/systems/verify/coverage_search/repairs.rs` | Breakthrough repair passes for faulting and hanging coverage-search runs. |
| `src/systems/verify/coverage_search/search.rs` | Coverage search driver: manages frontier entries, stages, and breakthrough repair. |
| `src/systems/verify/coverage_search/search_stages.rs` | Three-stage coverage search strategies: pointer bursts, frontier mutations, and random edits. |
| `src/systems/verify/coverage_search/switch_cases.rs` | Overrides that send a run through the other cases of a `switch` it passes. |
| `src/systems/verify/coverage_search/targeted_mutations.rs` | Traced-run driven branch, value, pointer, and vftable mutations for uncovered blocks. |
| `src/systems/verify/coverage_search/trial_inputs.rs` | The inputs of a run that a compare depends on, and how a number is put into one. |
| `src/systems/verify/coverage_search/trial_solver.rs` | Turning a branch by trial: how the two sides of its compare answer when one input changes. |
| `src/systems/verify/coverage_search/valid_seed_boost.rs` | Valid-seed boost pass for high-fault-rate functions that reached 100% instruction coverage |
| `src/systems/verify/coverage_search/way_back.rs` | The moves of the way search for one open jump: the inputs for the jump itself, and for a run |
| `src/systems/verify/coverage_search/way_mend.rs` | Mending a run that takes the open side of a jump and then faults. |
| `src/systems/verify/coverage_search/way_moves.rs` | What a game trace shows of an open jump, and the inputs made for one jump of one run. |
| `src/systems/verify/coverage_search/way_search.rs` | Each open jump on its own, and the way back to it. |
| `src/systems/verify/emulation_check/` | Differential 5,000-seed emulation checks, verdict caching, and divergence reporting. |
| `src/systems/verify/emulation_check/divergence/build.rs` | Structured [`Divergence`] construction from traced orig and recomp runs. |
| `src/systems/verify/emulation_check/divergence/` | Divergence tracing, structured diff building, and feedback formatting. |
| `src/systems/verify/emulation_check/divergence/call_lines.rs` | Call formatting, argument comparison, and memory-write window extraction for divergence diagnostics. |
| `src/systems/verify/emulation_check/divergence/checkpoints.rs` | Aligns trace-only `FastVM` [`RegionCheckpoint`] and [`HangHotLoop`] records between `orig` |
| `src/systems/verify/emulation_check/divergence/replay.rs` | Single-seed traced replay for divergence diagnosis. |
| `src/systems/verify/emulation_check/divergence/text.rs` | Markdown rendering of [`Divergence`] diagnostics for model feedback. |
| `src/systems/verify/emulation_check/divergence/value_format.rs` | Value formatting and symbol lookup helpers for divergence diagnostics. |
| `src/systems/verify/emulation_check/runner/` | Core emulation-check execution: linking, cache keys, seeded loops, diffing, and reports. |
| `src/systems/verify/emulation_check/runner/cache_key.rs` | Unified checker source digest and per-function verdict cache fingerprinting. |
| `src/systems/verify/emulation_check/runner/check.rs` | Top-level equivalence check entry point: links recomp, reads cache, runs emulation, stores verdict. |
| `src/systems/verify/emulation_check/runner/coverage_tracker.rs` | Tracks reached orig instructions across emulation runs. |
| `src/systems/verify/emulation_check/runner/digest_sources.rs` | Exhaustive list of non-test checker source files hashed into `checker_digest`. |
| `src/systems/verify/emulation_check/runner/emulation_threads.rs` | Shared emulation-thread runner and active check tracking. |
| `src/systems/verify/emulation_check/runner/float_bank.rs` | Deterministic 256-seed IEEE-754 corner-case bank for strict floating-point audits. |
| `src/systems/verify/emulation_check/runner/orig_cache.rs` | Process-wide bounded cache of deterministic `orig` emulation runs keyed by full execution context. |
| `src/systems/verify/emulation_check/runner/report.rs` | Check options, targets, progress callbacks, reports, and divergence summaries. |
| `src/systems/verify/emulation_check/runner/run_accumulator.rs` | Aggregates per-seed outcomes into coverage counts, status totals, and first-difference reports. |
| `src/systems/verify/emulation_check/runner/run_diff.rs` | Per-run result comparison between orig and recomp executions. |
| `src/systems/verify/emulation_check/runner/seed_eval.rs` | Single-seed execution outcome evaluation for orig and recomp. |
| `src/systems/verify/emulation_check/runner/seed_loop.rs` | Work-stealing seeded emulation loop and coverage-search escalation. |
| `src/systems/verify/emulation_check/runner/seed_trace.rs` | Debugging aid (`REBYTE_TRACE_CALLS`): what the two runs of each seed of one function did. |
| `src/systems/verify/emulation_check/runner/verdict_record.rs` | Conversion between in-memory [`Report`] summaries and database [`rebyte_storage::VerdictRecord`] rows. |
| `src/systems/verify/library_check/` | Shared library verification primitives: COFF `.lib` archive parsing, library COFF |
| `src/systems/verify/library_check/archive.rs` | COFF `.lib` archive parser, process-wide archive cache, and pinned MSVC `.lib` resolution. |
| `src/systems/verify/library_check/compare_function.rs` | Byte and relocation comparison of a single library COFF function against orig code. |
| `src/systems/verify/library_check/known_rows.rs` | Loads known `library` rows and resolves proven `(symbol -> orig_va)` bindings for vendor objects. |
| `src/systems/verify/library_check/verify_msvc_row.rs` | Verifies a single unit row backed by a pinned `msvc:<lib>#<member>` archive member. |
| `src/systems/verify/library_check/vftable.rs` | Orig vftable address lookup, MSVC mangled vftable-to-class matching, and EH funclet detection. |
| `src/systems/verify/non_code/` | Non-code COFF verification: vtables, globals/`.rdata`, and `.pdata`/`.xdata` unwind checks. |
| `src/systems/verify/non_code/globals.rs` | Initialized `DAT_14...` / `PTR_14...` global and `.rdata` constant verification against `OrigImage`. |
| `src/systems/verify/non_code/unwind.rs` | PE64/COFF `.pdata` and `.xdata` unwind metadata cross-check against `OrigImage`. |
| `src/systems/verify/non_code/vtables.rs` | Vftable layout, slot-target, and RTTI Complete Object Locator verification for compiled COFFs. |
| `src/systems/verify/objdiff/` | Exports Win64 COFF `.obj` pairs (`target.obj` + optional `base.obj`) and `objdiff.json` |
| `src/systems/verify/search_cases/` | End-to-end cases for the last stage of the coverage search: small functions the stages |
| `src/systems/verify/selftest/` | Plants the known bugs recorded as `bug.add` operations and requires the checker to report `differs` for each. |
| `src/systems/verify/service/` | Composable [`Verifier`] service trait with [`LocalVerifier`] and [`CachedPeerVerifier`]. |
| `src/systems/verify/service/cache_io.rs` | Verdict serialization, COFF header validation, and atomic blob I/O helpers for |
| `src/systems/verify/service/local.rs` | Local [`Verifier`] implementation delegating directly to MSVC compilation and local |
| `src/systems/verify/service/peer_cached.rs` | Portable `.obj` + verdict cache decorator [`CachedPeerVerifier`] over any inner [`Verifier`]. |
| `src/systems/verify/unit_check/` | Compiles one unit and decides each function's verdict and recorded state. |
| `src/systems/verify/unit_check/attempt_feedback.rs` | Formats failure feedback for build errors, missing exported symbols, and emulation divergences. |
| `src/systems/verify/unit_check/compile.rs` | Compiles a unit source file with the pinned MSVC compiler and loads its COFF object. |
| `src/systems/verify/unit_check/function_identity.rs` | Computes content identities for compiled functions so unchanged siblings skip re-checking. |
| `src/systems/verify/unit_check/object_check.rs` | Evaluates compiled functions in a COFF object via byte comparison, parallel emulation, and waivers. |
| `src/systems/verify/unit_check/seed_diagnosis.rs` | Replays a single seed against a compiled object to inspect a divergence in detail. |
| `src/systems/verify/unit_check/shadow_tu.rs` | Minimal single-function Shadow TU generator for fast trial compilation of large units. |
| `src/systems/verify/unit_check/siblings.rs` | Shared baseline-identity initialization and settled-sibling regression verification. |
| `src/systems/verify/unit_check/source_check.rs` | Compiles a unit source file and checks its functions in one entry point. |
| `src/systems/verify/unit_check/state_rules.rs` | Rules that map function verdicts to recorded unit states and parse waiver cells. |
| `src/systems/verify/waiver/` | Signed ledger of unreachable instructions (`waiver.sign` operations) and the `waive` commands. |
| `src/systems/verify/waiver/commands/` | CLI `waive` subcommands (`inspect`, `list`, `revoke`, and `sign`). |
| `src/systems/verify/waiver/commands/inspect.rs` | Implements `waive inspect`: displays disassembly around unreached instructions of `review` functions. |
| `src/systems/verify/waiver/commands/list.rs` | Implements `waive list`: prints signed waivers and audits unit files for unsigned waivers. |
| `src/systems/verify/waiver/commands/revoke.rs` | Implements `waive revoke`: removes a signed waiver and downgrades `equivalent` rows when needed. |
| `src/systems/verify/waiver/commands/sign.rs` | Implements `waive sign`: verifies unreached instructions, writes a signed waiver, and settles. |
| `src/systems/verify/waiver/ledger/` | Loads, formats, and records signed waivers (`waiver.sign`/`waiver.revoke` operations). |
| `src/systems/verify/waiver/ledger/signed_check.rs` | Validates that every missed instruction of a `not-covered` report is covered by a signed waiver. |
| `src/systems/workstation_setup/` | Prepares a clone: `.rebyte/` layout, game/export discovery, pin checks, and machine config. |
| `src/systems/workstation_setup/kuna_setup.rs` | Mandatory Kuna decompiler provisioning for `rebyte setup`. |
| `src/systems/workstation_setup/migrate.rs` | One-time migration of legacy `.workstation/` toolchains and machine-local config files into |

## crates/rebyte_core

| Path | Purpose |
| --- | --- |
| `src/lib.rs` | Shared ECS resources, typed domain models, local daemon IPC, and read-only UI data index. |
| `src/daemon_ipc/` | Cross-platform NDJSON local IPC protocol, transport, lock/discovery, and thin client |
| `src/daemon_ipc/client/` | Thin IPC client for headless `rebyte daemon`: auto-start, handshake, streaming jobs, |
| `src/daemon_ipc/client/blocking.rs` | Synchronous client bridge and blocking `cache_refresh` submission for freshness guards. |
| `src/daemon_ipc/client/connect.rs` | Connection establishment and `hello`/`welcome` handshake with optional auto-start. |
| `src/daemon_ipc/client/requests.rs` | Streaming job submission, 3x2 control requests, resume with changed parameters, paused |
| `src/daemon_ipc/client/spawn_daemon.rs` | Headless daemon auto-start under `daemon.start.lock` (systemd user scope on Linux, shell |
| `src/daemon_ipc/wire/` | NDJSON wire protocol messages, framed local transport, lock/socket paths, and OS advisory locks. |
| `src/daemon_ipc/wire/daemon_files.rs` | Daemon socket, lock, log, and pipe paths plus running-executable build identity. |
| `src/daemon_ipc/wire/daemon_lock.rs` | Exclusive daemon instance lock (`daemon.lock`) and startup coordination lock (`daemon.start.lock`). |
| `src/daemon_ipc/wire/protocol.rs` | NDJSON wire protocol between thin clients / `rebyte ui` and headless `rebyte daemon`. |
| `src/daemon_ipc/wire/transport.rs` | Cross-platform local IPC stream and listener abstraction: |
| `src/domain/` | Typed reconstruction domain models (`units`), `.cpp` function section parsing |
| `src/domain/source_hash/` | Source hash of a reconstructed function: the key its verdicts are recorded under in the |
| `src/domain/source_sections/` | Splits reconstructed unit `.cpp` files into per-function `// ---- 0x<hex>` sections. |
| `src/domain/units/` | Classes (units) and their functions as cached in `rebyte.db`, and area queries. |
| `src/domain/units/areas.rs` | Area classification, area listing, and claim-based engine-area filtering backed by the |
| `src/domain/units/load.rs` | Unit loading, persistence, and lookup by area, class name, or stem in `rebyte.db`. |
| `src/domain/units/model.rs` | In-memory class and function-row types (`UnitFile`, `UnitFunction`) and DB conversion. |
| `src/error.rs` | Shared error type for `rebyte_core` and `rebyte_ui` operations. |
| `src/resources/` | Shared runtime resources: `CoreContext`, centralized `config`, cached `Workspace`, |
| `src/resources/config/` | Centralized process environment (`EnvConfig`), unified `.rebyte/config/config.json` |
| `src/resources/config/env.rs` | Single centralized reader for all `REBYTE_*` and provider API-key environment variables. |
| `src/resources/config/legacy.rs` | Sole compatibility reader for legacy machine-local `.workstation/` files |
| `src/resources/config/pipeline.rs` | Machine-local model ladders (`.rebyte/config/pipeline.json`): the serde data |
| `src/resources/config/secrets.rs` | Central API-key discovery and deduplication from environment variables, |
| `src/resources/config/workstation.rs` | Unified machine-local configuration (`.rebyte/config/config.json`). |
| `src/resources/context/` | Lightweight [`CoreContext`] bundling a cached [`Workspace`] and [`DbContext`] for ECS systems. |
| `src/resources/db_access/` | Process-wide and scoped [`DbContext`] storage configuration (`--db`, `--export-db`, |
| `src/resources/db_access/context.rs` | Scoped and process-wide [`DbContext`] state: CLI overrides, sole [`WriterHandle`] routing, |
| `src/resources/db_access/freshness.rs` | Single-open read-only freshness guards for [`DbContext`]: a checkout's cached rows are |
| `src/resources/db_access/log_cache.rs` | Per-checkout cache of the operation log. |
| `src/resources/db_access/log_record.rs` | Recording edited cache rows of a checkout as signed operations in the log. |
| `src/resources/db_access/migrate.rs` | Non-destructive, lock-serialized one-time migration of legacy SQLite databases |
| `src/resources/db_access/source_tree.rs` | Snapshot of file sizes and modification times under `engine/` for source-hash caching. |
| `src/resources/job_context/` | Scoped per-job execution context for multi-worktree execution inside headless `rebyte daemon`. |
| `src/resources/job_context/job_log.rs` | Per-job log file (`.rebyte/logs/job-<id>.log`): every line a job emits, with a |
| `src/resources/number_text/` | Numeric formatting, hex parsing, exact `round_even`, and UTF-8 `head`/`tail` helpers. |
| `src/resources/process_group/` | Safe cross-platform process-group spawning and batch termination (zero `unsafe`). |
| `src/resources/project/` | Typed project configuration (stored in the operation log), per-root cached loader, and |
| `src/resources/project/keys.rs` | The typed keys of the project configuration. Each key is one field of [`ProjectConfig`], |
| `src/resources/project/loader.rs` | Per-root cached loader of the project configuration from the operation log in `rebyte.db`. |
| `src/resources/project/schema.rs` | Typed project configuration, stored in the operation log as one `config.set` per field |
| `src/resources/size_bands/` | Size-band definitions, compound sweep groups, and contributor cost estimation |
| `src/resources/workspace/` | Repository root discovery, cached [`Workspace`] metadata, worktree checkout paths, |
| `src/resources/workspace/checkouts.rs` | Main checkout discovery, worktree session naming, and `.worktrees/` checkout resolution. |
| `src/resources/workspace/files.rs` | File hashing, path canonicalization, line-ending normalization, and `PATH` lookup. |
| `src/resources/workspace/machine_paths.rs` | Machine-local `<main>/.rebyte/` directory paths, toolchain paths, database paths, |
| `src/resources/workspace/owner.rs` | Single contributor owner lookup from `REBYTE_OWNER` or `.rebyte/config/config.json`. |
| `src/resources/workspace/pins.rs` | SHA-256 pins of the external inputs every clone must have byte for byte (the game executable, |
| `src/resources/workspace/root.rs` | Repository root discovery from the active job context, cached working directory, or executable. |
| `src/resources/workspace/tracked_paths.rs` | Git-tracked `/engine/` and `/documentation/` path helpers. |
| `src/ui_data/` | Read-only SQLite unit/call index, incremental synchronization, and zero-disk progress snapshots |
| `src/ui_data/index/` | Independently versioned unit (`UnitIndex`) and call (`CallIndex`) indexes joined in [`UiIndex`]. |
| `src/ui_data/index/call_index.rs` | Independently versioned in-memory model-call history index (`CallIndex`). |
| `src/ui_data/index/call_row.rs` | Typed model-call records converted from `rebyte.db` (`rebyte_storage::CallRecord`). |
| `src/ui_data/index/unit_index.rs` | Independently versioned in-memory unit and function index (`UnitIndex`) built from |
| `src/ui_data/snapshot/` | Daemon-driven live activity models and zero-disk-walk progress snapshot calculation. |
| `src/ui_data/snapshot/live_status.rs` | Live worker status entries and pure activity models driven by `rebyte daemon`'s `subscribe` stream. |
| `src/ui_data/snapshot/progress_snapshot.rs` | Zero-disk-walk progress snapshot math reading directly from [`UiIndex`] and [`LiveStatus`]. |
| `src/ui_data/sync/` | Checkout path resolution, persistent read-only SQLite index sync, and live daemon subscription. |
| `src/ui_data/sync/checkout_paths.rs` | Repository and `.rebyte/` checkout paths for UI data, resolved through `workspace`. |
| `src/ui_data/sync/index_sync.rs` | Persistent read-only SQLite synchronization (`IndexSync`) gated by `PRAGMA data_version` |
| `src/ui_data/sync/live_subscription.rs` | Live `rebyte daemon` `subscribe` stream driving `rebyte ui` and `rebyte watch` updates |

## crates/rebyte_peer

| Path | Purpose |
| --- | --- |
| `src/lib.rs` | `rebyte_peer`: sends the signed operation log between contributors over iroh, and runs the |
| `src/cache/` | Native `iroh` multi-ALPN P2P cache protocol (`b"rebyte/cache-blobs/1"`): |
| `src/cache/protocol.rs` | Postcard-framed wire protocol and integrity checks for `b"rebyte/cache-blobs/1"`. |
| `src/cache/store.rs` | `CacheStore` boundary, filesystem + `cache.obj_cache_index` store implementation, |
| `src/core/` | Core peer abstractions: operation-log access trait, machine-local `peer.json`, and join tickets. |
| `src/core/access.rs` | How the peer code reaches the local operation log, and the membership rules it applies. |
| `src/core/config.rs` | Machine-local peer settings in `.rebyte/config/peer.json` (never tracked). |
| `src/core/ticket.rs` | Invitation tickets: who invites whom, and how to reach the inviter. |
| `src/error.rs` | Error type of the peer crate. |
| `src/sync/` | Operation-log synchronization loops: per-peer sync sessions, daemon node, and one-shot CLI sync. |
| `src/sync/node.rs` | The daemon's long-lived peer node: accepts and dials members, pushes every new operation. |
| `src/sync/oneshot.rs` | Sync without a daemon: dial the members once, exchange what is missing, and exit. |
| `src/sync/session.rs` | One sync session: both sides swap version vectors, then each streams what the other lacks. |
| `src/transport/` | Iroh networking transport: length-prefixed postcard wire framing, endpoint setup, and embedded relay. |
| `src/transport/endpoint.rs` | The iroh endpoint: this machine's peer key, the project's relay, no n0 services. |
| `src/transport/relay.rs` | The iroh relay server, run inside `rebyte` (`rebyte relay`, or the daemon's `serve_relay`). |
| `src/transport/wire.rs` | Frames on a sync stream: a little-endian `u32` length, then one postcard-encoded `Msg`. |

## crates/rebyte_storage

| Path | Purpose |
| --- | --- |
| `src/lib.rs` | Standardized 4-DB SQLite runtime storage (`state.db`, `telemetry.db`, `cache.db`, and |
| `src/components/` | Scoped per-table SQLite component handles and their colocated row types. |
| `src/components/caches/` | Shared workstation cache tables (`verdicts`, `embeddings`, `corpus_features`, `skipped_addrs`, `undname`, `gemini_quota`, `compiler_insights`, the `c2_*` compiler-trace tables). |
| `src/components/caches/c2_cache.rs` | Scoped handle for the disposable compiler-trace tables: `cache.c2_symbols` (public `c2.pdb` |
| `src/components/caches/canonical_signatures.rs` | Scoped handle for `cache.canonical_signatures`: single authoritative C++ declarations |
| `src/components/caches/compiler_insights.rs` | Scoped handle for `cache.compiler_insights`: strictly ephemeral mined MSVC 14.43 |
| `src/components/caches/corpus_features.rs` | Scoped handle (`CorpusFeatures`) for verified C++ structural features in `corpus_features`. |
| `src/components/caches/embeddings.rs` | Scoped handle (`Embeddings`) for packed little-endian `f32` embedding storage, |
| `src/components/caches/gemini_quota.rs` | Scoped handle (`GeminiQuota`) for shared workstation cache operations on `gemini_quota`. |
| `src/components/caches/kuna_cache.rs` | Scoped handle for `cache.kuna_cache`: disposable Kuna PE64 decompilation cache keyed by |
| `src/components/caches/obj_cache_index.rs` | Scoped handle for `cache.obj_cache_index`: strictly ephemeral portable `.obj` and verdict |
| `src/components/caches/skipped_addrs.rs` | Scoped handle (`SkippedAddrs`) for shared workstation cache operations on `skipped_addrs`. |
| `src/components/caches/undname.rs` | Scoped handle (`Undname`) for shared workstation cache operations on `undname`. |
| `src/components/caches/verdicts.rs` | Scoped handle (`Verdicts`) for shared workstation cache operations on `verdicts`. |
| `src/components/caches/work_queue.rs` | Scoped handle for the strictly ephemeral `cache.work_queue` table (global call-graph |
| `src/components/history/` | Permanent history tables (`jobs` and `calls`), their row types, and the call texts in the |
| `src/components/history/call_stage.rs` | Harness stage recorded in `calls.level`, with its stored string forms and display labels. |
| `src/components/history/calls.rs` | Scoped handle (`Calls`) for permanent history operations on the `calls` table. |
| `src/components/history/jobs.rs` | Scoped handle (`Jobs`) for permanent history operations on the `jobs` table. |
| `src/components/history/traces.rs` | Call texts in the attached `trace` schema (`trace.db`): `trace_blobs` holds each distinct |
| `src/components/ledgers/` | Log-derived contributor ledger tables (`claims` and `waivers`) and their row types. |
| `src/components/ledgers/claims.rs` | Scoped handle (`Claims`) for branch-scoped `claims` table operations. |
| `src/components/ledgers/waivers.rs` | Scoped handle (`Waivers`) for branch-scoped `waivers` table operations. |
| `src/components/units/` | Scoped handle (`Units`) and colocated row/UI projection types for `units` and `functions`. |
| `src/components/units/read.rs` | Read and projection queries for the scoped [`Units`] handle (`units` and `functions`). |
| `src/components/units/record.rs` | Row types and state enum for the `units` and `functions` tables. |
| `src/components/units/write.rs` | Write operations for the scoped [`Units`] handle (`units` and `functions`). |
| `src/core/` | Core SQLite database engine, schema management and hex helpers. |
| `src/core/database/` | SQLite connection wrapper, split-DB paths/migration, metadata accessors, worktree registry, |
| `src/core/database/analysis_migration.rs` | Lossless migration from legacy v1 `ghidra.db` to v2 read-only `analysis.db` |
| `src/core/database/cache_state.rs` | Bookkeeping of the per-checkout caches derived from the operation log: the stamps the cache |
| `src/core/database/db.rs` | Direct SQLite connection wrapper (`Database`) managing the split runtime databases |
| `src/core/database/meta.rs` | Scoped `meta` key/value handle and typed runtime settings stored in `rebyte.db`. |
| `src/core/database/migration.rs` | Non-destructive lossless migration from legacy single-file `rebyte.db` (+ `trace.db`) and |
| `src/core/database/paths.rs` | Cross-platform SQLite path helpers, read-only URI builder, and `VACUUM INTO` snapshot helper. |
| `src/core/database/trace_attach.rs` | Call-trace attachment helpers on [`Database`]. |
| `src/core/database/worktrees.rs` | Scoped `worktrees` handle and row type for registered worktree sessions and cleanup. |
| `src/core/database/writer.rs` | Dedicated single-writer thread handle (`WriterHandle`) owning the read-write connection. |
| `src/core/hex/` | Canonical hex address formatting and parsing, and the JSON address lists stored in `rebyte.db`. |
| `src/core/schema/` | SQLite DDL schemas for the 4-DB split (`state.db`, `telemetry.db`, `cache.db`, and read-only |
| `src/core/schema/ghidra_tables.rs` | SQLite table and index DDL for the read-only Ghidra & static-analysis database (`analysis.db`). |
| `src/core/schema/tables.rs` | SQLite table and index DDL for the split runtime databases: |
| `src/error.rs` | Error types for `rebyte_storage` (keeps `rusqlite::Error` internal to this crate). |
| `src/ghidra_db/build.rs` | Permanent Ghidra database builder (invoked by `rebyte setup`), keyed by its pin |
| `src/ghidra_db/` | Read-only Ghidra analysis database (`analysis.db`): builder, static miners, scoped query |
| `src/ghidra_db/classes.rs` | Ghidra database builders for `vtables`, `vtable_slots`, `rtti_classes`, and `rtti_tree`. |
| `src/ghidra_db/functions.rs` | Ghidra database builders for `functions`, `pseudo_c`, `callees`, and `data_references`. |
| `src/ghidra_db/mining_patterns.rs` | Deterministic pseudo-C pattern extractors for SQF command registrations (`sqf_commands`) |
| `src/ghidra_db/mining_pseudoc.rs` | Single-pass streaming pseudo-C static miners: |
| `src/ghidra_db/mining_queries.rs` | Read-only query methods on [`Ghidra`] for Phase 1B statically mined `analysis.db` tables |
| `src/ghidra_db/mining_rtti.rs` | Static RTTI miners: transitive inheritance closure (`rtti_inheritance`) and exact enclosing |
| `src/ghidra_db/mining_strings.rs` | Static string-table miner (`strings.tsv` -> `strings` + `string_refs`). |
| `src/ghidra_db/queries.rs` | Scoped read-only handle (`Ghidra`) for attached `ghidra.*` tables on [`Database`]. |
| `src/ghidra_db/rows.rs` | Typed row structs returned by read-only Ghidra database queries and builds. |
| `src/oplog/` | Signed operation log: the shared project data as a sequence of operations every peer applies |
| `src/oplog/apply.rs` | Deterministic apply rules: every peer applies the same operations in the same order and |
| `src/oplog/keys.rs` | Ed25519 peer keys: the signing identity of one contributor's `rebyte` install. |
| `src/oplog/op.rs` | Operation record, its typed body, hybrid logical clock and signing bytes. |
| `src/oplog/schema.rs` | Tables of the operation log: `ops` is kept forever, the `log_*` state tables are rebuilt from it. |
| `src/oplog/state.rs` | Reads of the state the operation log derives: members, claims, waivers, classes, verdicts, |
| `src/oplog/store.rs` | `OpLog` handle: append local operations, accept remote ones, and read the derived state. |

## crates/rebyte_ui

| Path | Purpose |
| --- | --- |
| `src/lib.rs` | Native Iced live progress dashboard for the a3-cpp reconstruction. |
| `src/panels/` | Dashboard layout: one window, no page scroll. Title bar and overview strip |
| `src/panels/inspector/` | Middle column: the selection in depth, behind a segmented control. |
| `src/panels/inspector/agents.rs` | Agents inspector tab: active and quiet worker cards grouped by area hue, plus recently finished units. |
| `src/panels/inspector/attempt_stages.rs` | Attempt-stage progress card displaying per-stage outcome dots for the selected function. |
| `src/panels/inspector/class_and_area.rs` | Inspector detail views for a selected class or area. |
| `src/panels/inspector/function.rs` | Function inspector tab: routes selection to function, class, or area detail |
| `src/panels/inspector/now_card.rs` | Current-status card for the selected function, showing active lane progress or settled outcome. |
| `src/panels/inspector/size_bands.rs` | Size-band inspector tabs showing per-band area progress and the full list of size bands. |
| `src/panels/layout/` | Top-level dashboard layout regions: overview header strip, area/class/function tree, and live work lanes. |
| `src/panels/layout/overview.rs` | Top overview strip showing project totals, active size band, live work lanes, and total spend. |
| `src/panels/layout/tree.rs` | Left column: a filter field and the area -> class -> function tree. Areas with |
| `src/panels/layout/work_lanes.rs` | Right column: live work lanes (Model, Compiler, Emulator) showing every |
| `src/panels/shared/` | Shared pure display formatters and stateless Iced widget builders for dashboard panels. |
| `src/panels/shared/format.rs` | Display formatting helpers for timestamps, integers, durations, dollar amounts, and model labels. |
| `src/panels/shared/widgets.rs` | Small shared visuals built from plain containers: segmented bars, dots, |
| `src/state/` | Dashboard state model, live-work projection, background data refresh, update transitions, |
| `src/state/live_work.rs` | Live work model joining daemon active units, compile status, and emulator |
| `src/state/model.rs` | Dashboard state model, pre-computed live view cache, message types, and initial window boot. |
| `src/state/refresh.rs` | Background snapshot computation, live-work and [`LiveViewCache`] projection, |
| `src/state/subscription.rs` | Iced subscriptions for live daemon updates, system theme changes, resize events, and tick timers. |
| `src/state/update.rs` | State transitions in response to UI interactions, background snapshot delivery, and subscriptions. |
| `src/theme/` | Color palettes, per-state sticky area hues, and Iced widget style builders. |
| `src/theme/hues.rs` | Per-state sticky area hue assignment ensuring concurrent live areas stay |
| `src/theme/palette.rs` | Color tokens and light/dark palettes for `rebyte_ui`. |
| `src/theme/styles.rs` | Iced widget style builders parameterized by the active color palette. |

## tools/rebyte_report

| Path | Purpose |
| --- | --- |
| `src/main.rs` | Standalone repository status SVG report generator (`rebyte-report`). |
| `src/report/` | Manifest consistency checks, bucket counting, and status SVG generation orchestration. |
| `src/report/checks.rs` | Structural consistency checks between the unit classes and the project configuration. |
| `src/report/counts.rs` | Per-area function and byte counts by reconstruction state. |
| `src/report/generate.rs` | Command body for `rebyte-report`, validating counts and writing the four status SVGs. |
| `src/svg/` | Draws the README's four status SVGs (`status-badges.svg`, `status-checklist.svg`, |
| `src/svg/badges.rs` | Draws the summary badges header (`status-badges.svg`). |
| `src/svg/checklist.rs` | Draws the layered engine-area checklist (`status-checklist.svg`). |
| `src/svg/libraries.rs` | Draws the Track L libraries status image (`status-libraries.svg`). |
| `src/svg/primitives.rs` | Shared SVG drawing primitives, text escaping, and formatting helpers. |
| `src/svg/style.rs` | Palette colours and column coordinates shared by all four status SVGs. |
| `src/svg/treemap.rs` | Draws the squarified function-level treemap (`status-treemap.svg`). |

## tools/xtask

| Path | Purpose |
| --- | --- |
| `src/main.rs` | Repository maintenance runner (`cargo xtask`). |
| `src/code_map/` | Generates and verifies `/documentation/architecture/code_map.md` and `/documentation/architecture/symbols/*.md`. |
| `src/code_map/render.rs` | Renders deterministic `/documentation/architecture/code_map.md` and `/documentation/architecture/symbols/*.md` files. |
| `src/code_map/scan.rs` | Scans workspace crates for module `//!` purpose lines and non-test Rust symbol declarations. |
| `src/commands/` | Repository maintenance command implementations and self-contained process/path helpers. |
| `src/commands/git_hook.rs` | `cargo xtask install-hooks`: installs the repository `pre-commit` and `prepare-commit-msg` |
| `src/commands/package_ui.rs` | `cargo xtask package [ui]`: sequentially builds and stages `rebyte`, `rebyte-report`, |
| `src/commands/process.rs` | Child process execution helpers for `xtask`. |
| `src/commands/repo_paths.rs` | Minimal repository-root and workstation path helpers for `xtask`. |
| `src/laws/` | Static architectural, hygiene, dependency-firewall, and documentation |
| `src/laws/cargo_manifest.rs` | Minimal focused Cargo.toml parser for workspace and crate manifests. |
| `src/laws/central_env_config.rs` | `central-env-config` law: forbids direct `std::env::var` / `var_os` reads outside |
| `src/laws/crate_anatomy.rs` | `crate-anatomy` law: workspace inheritance, feature gates, and crate README enforcement. |
| `src/laws/crate_discovery.rs` | Workspace crate discovery under `crates/` and `tools/`. |
| `src/laws/crate_tiers.rs` | `crate-tiers` law: flat boundary metadata, `#![forbid(unsafe_code)]`, and dependency firewalls. |
| `src/laws/dependency_firewalls.rs` | Dependency firewalls and workspace-wide banned-crate checks. |
| `src/laws/doc_links.rs` | `doc-links` law: validates repository markdown links, heading anchors, naming, and CLI citations. |
| `src/laws/file_length.rs` | `file-length` law: enforces line limits on Rust source files (500 prod / 1000 test). |
| `src/laws/folder_readme.rs` | `folder-readme` law: ensures every crate root and qualifying `src/` area folder has a `README.md`. |
| `src/laws/history_residue.rs` | `history-residue` law: detects retired stage and legacy-tool references in live source and docs. |
| `src/laws/module_layout.rs` | Enforces the single-form and branch-vs-leaf module layout rules: |
| `src/laws/no_duplicate_tooling.rs` | `no-duplicate-tooling` law: keeps helper scripts under `scripts/` and out of Rust crates and tools. |
| `src/laws/no_loose_state_files.rs` | `no-loose-state-files` law: forbids re-introducing `roadmap.md` scraping or ad-hoc |
| `src/laws/no_tracked_data_files.rs` | `no-tracked-data-files` law: no tracked `*.json`, `*.jsonl` or `*.tsv` file anywhere. Project |
| `src/laws/test_file_reachability.rs` | `test-file-reachability` law: verifies every unit and integration test file is wired into its crate. |

## Symbol Files

- [`rebyte_cli.md`](/documentation/architecture/symbols/rebyte_cli.md) (96 declarations)
- [`rebyte_core.md`](/documentation/architecture/symbols/rebyte_core.md) (621 declarations)
- [`rebyte_daemon.md`](/documentation/architecture/symbols/rebyte_daemon.md) (92 declarations)
- [`rebyte_engines.md`](/documentation/architecture/symbols/rebyte_engines.md) (0 declarations)
- [`rebyte_engines_binary.md`](/documentation/architecture/symbols/rebyte_engines_binary.md) (385 declarations)
- [`rebyte_engines_c2trace.md`](/documentation/architecture/symbols/rebyte_engines_c2trace.md) (129 declarations)
- [`rebyte_engines_emulator.md`](/documentation/architecture/symbols/rebyte_engines_emulator.md) (342 declarations)
- [`rebyte_engines_ghidra_data.md`](/documentation/architecture/symbols/rebyte_engines_ghidra_data.md) (111 declarations)
- [`rebyte_engines_kuna.md`](/documentation/architecture/symbols/rebyte_engines_kuna.md) (47 declarations)
- [`rebyte_engines_llm.md`](/documentation/architecture/symbols/rebyte_engines_llm.md) (509 declarations)
- [`rebyte_engines_msvc.md`](/documentation/architecture/symbols/rebyte_engines_msvc.md) (109 declarations)
- [`rebyte_peer.md`](/documentation/architecture/symbols/rebyte_peer.md) (106 declarations)
- [`rebyte_report.md`](/documentation/architecture/symbols/rebyte_report.md) (41 declarations)
- [`rebyte_root.md`](/documentation/architecture/symbols/rebyte_root.md) (8 declarations)
- [`rebyte_runtime.md`](/documentation/architecture/symbols/rebyte_runtime.md) (119 declarations)
- [`rebyte_storage.md`](/documentation/architecture/symbols/rebyte_storage.md) (562 declarations)
- [`rebyte_systems.md`](/documentation/architecture/symbols/rebyte_systems.md) (0 declarations)
- [`rebyte_systems_agent_session.md`](/documentation/architecture/symbols/rebyte_systems_agent_session.md) (45 declarations)
- [`rebyte_systems_band_sweep.md`](/documentation/architecture/symbols/rebyte_systems_band_sweep.md) (16 declarations)
- [`rebyte_systems_c2_tools.md`](/documentation/architecture/symbols/rebyte_systems_c2_tools.md) (163 declarations)
- [`rebyte_systems_call_debug.md`](/documentation/architecture/symbols/rebyte_systems_call_debug.md) (35 declarations)
- [`rebyte_systems_call_graph.md`](/documentation/architecture/symbols/rebyte_systems_call_graph.md) (15 declarations)
- [`rebyte_systems_claims.md`](/documentation/architecture/symbols/rebyte_systems_claims.md) (25 declarations)
- [`rebyte_systems_doctor.md`](/documentation/architecture/symbols/rebyte_systems_doctor.md) (14 declarations)
- [`rebyte_systems_function_diff.md`](/documentation/architecture/symbols/rebyte_systems_function_diff.md) (126 declarations)
- [`rebyte_systems_insights.md`](/documentation/architecture/symbols/rebyte_systems_insights.md) (18 declarations)
- [`rebyte_systems_library_match.md`](/documentation/architecture/symbols/rebyte_systems_library_match.md) (15 declarations)
- [`rebyte_systems_llm_dry_run.md`](/documentation/architecture/symbols/rebyte_systems_llm_dry_run.md) (19 declarations)
- [`rebyte_systems_model_loop.md`](/documentation/architecture/symbols/rebyte_systems_model_loop.md) (189 declarations)
- [`rebyte_systems_pattern_generator.md`](/documentation/architecture/symbols/rebyte_systems_pattern_generator.md) (214 declarations)
- [`rebyte_systems_peer_sync.md`](/documentation/architecture/symbols/rebyte_systems_peer_sync.md) (61 declarations)
- [`rebyte_systems_row_split.md`](/documentation/architecture/symbols/rebyte_systems_row_split.md) (9 declarations)
- [`rebyte_systems_selection.md`](/documentation/architecture/symbols/rebyte_systems_selection.md) (18 declarations)
- [`rebyte_systems_session.md`](/documentation/architecture/symbols/rebyte_systems_session.md) (28 declarations)
- [`rebyte_systems_status.md`](/documentation/architecture/symbols/rebyte_systems_status.md) (12 declarations)
- [`rebyte_systems_trial.md`](/documentation/architecture/symbols/rebyte_systems_trial.md) (23 declarations)
- [`rebyte_systems_verify.md`](/documentation/architecture/symbols/rebyte_systems_verify.md) (473 declarations)
- [`rebyte_systems_workstation_setup.md`](/documentation/architecture/symbols/rebyte_systems_workstation_setup.md) (15 declarations)
- [`rebyte_ui.md`](/documentation/architecture/symbols/rebyte_ui.md) (150 declarations)
- [`xtask.md`](/documentation/architecture/symbols/xtask.md) (120 declarations)
