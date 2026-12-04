# insights

Mined MSVC 14.43 failure-to-fix cookbook system (`rebyte inspect insights`) backed by disposable `cache.compiler_insights` (`cache.db`, zero writes to `state.db::ops`).

## Modules

- `mod.rs`: Public entrypoint, CLI handler (`inspect_insights`), and read-only prompt-context loader (`load_prompt_insights`).
- `miner.rs`: Deterministic `(failed -> accepted)` transition miner over `telemetry.db::calls` + optional feedback traces.
- `prompt.rs`: Symptom-based relevance ranker (`select_relevant_insights`) and bounded prompt renderer (`format_insights_for_prompt`).
- `tests.rs`: Unit tests for transition clustering, support/confidence filtering, DB round-trips, relevance ranking, and prompt character budgeting.
