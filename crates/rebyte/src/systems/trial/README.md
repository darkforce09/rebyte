# trial

Read-only fixed-dataset A/B benchmark harness (`rebyte trial`) for comparing prompt context providers, Kuna vs Ghidra pseudo-C, Kuna COFF `.obj` retry diffs, examples, arity census, and models on identical immutable target snapshots without mutating `/engine/` or the signed operation log.

## Modules

- `mod.rs`: `TrialArgs` clap definition and top-level `run` entrypoint.
- `spec.rs`: Variant specification parser (`name=pseudoc:...,obj_diff:...,examples:...,arity:...,model:...,tries:...`) and deterministic target list loading (`--fn`, `--suite`, stratified `--sample`).
- `runner.rs`: Isolated parallel trial execution per variant under `.rebyte/trials/ab-<ts>/`.
- `report.rs`: Metric aggregation (`pass@1`, `pass@N`, `match_pct`, `no-build%`, cache hit%, tokens, wall time) and Markdown/stdout table formatting.
