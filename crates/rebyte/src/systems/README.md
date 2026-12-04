# systems

Workflow systems that orchestrate `engines/`, `runtime/`, `rebyte_core`, and `rebyte_storage` to verify, match, generate, reconstruct, claim, sweep, and report progress across all 68,013 functions.

## Subsystems

- **verify/**: Equivalence verification stack — shared check types (`check_types/`), library COFF verification (`library_check/`), 5,000-seed differential emulation (`emulation_check/`), coverage-guided seed search (`coverage_search/`), signed waiver ledger and commands (`waiver/`), per-unit compilation/verdict judgement (`unit_check/`), `rebyte verify` orchestration (`command/`), and planted-bug verification (`selftest/`).
- **library_match/**: Matches open functions against pinned MSVC archives and vendored libraries (`rebyte library`).
- **row_split/**: Repairs function unit rows whose byte range spans multiple functions (`rebyte split`).
- **pattern_generator/**: Zero-token deterministic machine-code pattern recognisers and structural clone propagation (`rebyte generate`).
- **selection/**: Shared target selection (`Selection`, `FunctionFilter`, `Picked`) resolving areas, classes, explicit `--fn` addresses, states, size bands, and limits for `run`, `agent`, and `llm prompt`.
- **session/**: Unified LLM turn driver, seamless same-model `WarmCarry` escalation state, and shared pre-compile / read-only inspection guards used by `model_loop` and `agent_session`.
- **agent_session/**: Multi-turn tool-using agent loop for difficult functions (`rebyte agent`).
- **model_loop/**: Escalating write-compile-check-retry pipeline across serial and intra-unit parallel runners (`rebyte run`).
- **llm_dry_run/**: Builds the exact first-turn prompt and request of a model call for one function, manages machine-local ladders, and renders catalog/profile views (`rebyte llm`).
- **call_debug/**: Read-only `rebyte inspect` queries (`stats`, `unit`, `fn`, `verdict`, `claims`, `waivers`, `worktrees`, `similar`, `calls`, `call`, `history`, `tuning`), job logs (`rebyte logs`), and trace pruning (`rebyte debug`).
- **band_sweep/**: Phased size-band sweep orchestration (`rebyte sweep`).
- **claims/**: Area and byte-band ownership claims (`rebyte claim`).
- **function_diff/**: Read-only diff of one rebuilt function against the game: exact and fuzzy match, call-anchored regions, structural audit (calls, frame, opcodes, read-only constants), and Kuna-vs-Kuna pseudo-C diff (`rebyte diff`, agent `audit` tool).
- **doctor/**: Workstation and repository health checks covering mandatory Kuna, MSVC, 4-DB split, daemon build ID, and `--fix-stale` review reconciliation (`rebyte doctor`).
- **insights/**: Mined MSVC 14.43 failure-to-fix cookbook over local telemetry (`rebyte inspect insights`) backed by disposable `cache.compiler_insights` and opt-in prompt context injection.
- **peer_sync/**: Connects a checkout to `rebyte_peer` (log access, peer key, `peer.json`, daemon node, exit sync) and implements `rebyte peer`, `rebyte relay`, and `rebyte data`.
- **status/**: Fixed-width CLI progress tables (`rebyte status`).
- **trial/**: Read-only fixed-dataset A/B benchmark harness comparing context providers, Kuna vs Ghidra pseudo-C, `.obj` diff, and models (`rebyte trial`).
- **workstation_setup/**: Local clone preparation, target/export discovery, SHA-256 pin verification, mandatory Kuna staging, `.rebyte/config/config.json` persistence, and `analysis.db` building (`rebyte setup`).
