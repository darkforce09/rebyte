# kuna

Mandatory managed Kuna decompiler engine (`.rebyte/tools/kuna/`), pinned to commit `f512b4210`.

## Modules

- `mod.rs`: `require_kuna()`, `require_kuna_for()`, and `cache.kuna_cache`-backed PE64 decompilation (`decompile_targets_cached`).
- `assertions.rs`: Pure-C `--assert @FILE` builder combining `analysis.db` serialization fields and `cache.canonical_signatures` verified callees (enforcing callee bounds before `prototype` and never emitting `function` ranges for `--addr` targets).
- `runner.rs`: `KunaRunner` trait and `SubprocessKunaRunner` executing Kuna with repository-contained `KUNA_SPECS` and `XDG_CACHE_HOME`/`LOCALAPPDATA` paths.
- `obj_diff.rs`: Native COFF `.obj` decompilation and compact structural C diff (`format_kuna_obj_diff`, `diff_trial_obj`) fed into retry prompts on `differs`/`not-covered` attempts.
