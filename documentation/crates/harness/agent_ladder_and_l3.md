# Agent Ladder, L0 Generators, and L3 Loop

**Status:** live

Code generation orchestration lives in `engines/llm/` and `systems/{pattern_generator,model_loop,agent_session,band_sweep}/` inside [rebyte](/crates/rebyte/README.md).

## Escalation Flow

1. **Header synthesis (`engines/llm/header_synthesis/`):** Before attempting functions of an unbuilt class, synthesizes a starting class header from Ghidra RTTI, vtable slot tables, and field-offset analysis, validating compilation with MSVC 14.43 (falling back to model-driven header synthesis in `llm_fallback.rs` when needed).
2. **L0 deterministic generation and L0.5 clones (`systems/pattern_generator/`):** Recognizes common small function shapes directly from decoded machine instructions (`patterns/`) and matches normalized structural CFGs against verified functions elsewhere in `/engine/src/` (`clones/`) before spending any LLM tokens.
3. **L1 and L2 model loop (`systems/model_loop/`, `engines/llm/{prompts,providers}/`):** Dispatches dependency-ordered waves (`dependency_layers`) through the steps of a typed ladder (`--ladder NAME` from `.rebyte/config/pipeline.json`, or `--model` for one model) across `claude`, `agy`, `muse`, `muse-api`, or `gemini-api`. On build errors or `differs` verdicts, feeds normalized assembly diffs and `Divergence` diagnostics into retry prompts.
4. **L3 interactive agent (`systems/agent_session/`):** Equips the model with bounded inspection and checker tools (`disasm`, `data`, `read_file` restricted strictly under `/engine/include/` and `/engine/src/`, `pseudo`, `check`, `diagnose_seed`) for functions failing L2 or larger `>= 1,000` B targets.
5. **Phased sweeps (`systems/band_sweep/`):** Orchestrates `[min_bytes, max_bytes)` size bands across all non-library engine areas while skipping `library`, `deferred`, and other contributors' claimed ranges in the log.
