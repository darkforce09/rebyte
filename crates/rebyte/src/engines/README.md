# engines

Reusable domain engines that provide compilation, binary analysis, CPU emulation, Ghidra metadata queries, and LLM transport/prompt primitives. Engines depend only on `runtime/`, `rebyte_core`, `rebyte_storage`, and lower engines — never on `systems/`, `daemon/`, or `cli/`.

## Subsystems

- **msvc/**: Pinned MSVC 14.43 invocation (native Windows or sharded Wine), PCH and object caching, micro-batch coalescing, `undname` demangling, and compiler diagnostic hints.
- **binary/**: Read-only PE/COFF parsing, relocation linking (`recomp_link/` via `VftableLookup`), byte comparison, Win64 ABI signatures, CodeView call-site extraction, and Capstone x86-64 disassembly.
- **emulator/**: Hybrid x86-64 single-function execution engine: pure-Rust `fast_vm/` with lazy Unicorn fallback (`core/`, `hooks/`, `seeded_values/`).
- **ghidra_data/**: Read-only Ghidra SQLite queries for pseudo-C, class layouts, vtable indexes (`vtable_index.rs`), call graphs, field tables, call-site arity census, verified callee 1-line summaries, and synthetic-function filters.
- **kuna/**: Mandatory managed Kuna decompiler engine (`.rebyte/tools/kuna/`): PE64 decompilation with live pure-C `--assert @FILE` propagation (cached in `cache.kuna_cache`) and native COFF `.obj` structural diffing on retries.
- **llm/**: Compiled model catalog (`catalog/`), provider adapters (`providers/`), prompt templates and compaction (`prompts/`), reply parsing and C++ fixups (`model_reply/`), header synthesis (`header_synthesis/`), few-shot retrieval (`example_retrieval/`), call logging (`call_log/`), stop rules (`stop_rules/`), and trial file persistence (`work_files/`).
