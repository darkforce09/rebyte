# `systems/verify/objdiff`

Exports standalone Win64 COFF `.obj` pairs (`target.obj` synthesized from the game executable + `base.obj` compiled from the unit's current `.cpp`, when available) alongside an `objdiff.json` project file for interactive side-by-side inspection in [`objdiff`](https://github.com/encounter/objdiff).

## Owns
- `export_objdiff()` — resolves a target function address, compiles the current unit `.cpp` if present to pair exact COFF symbol names and compute instruction-level `match_pct`, writes `target.obj`, optional `base.obj`, and `objdiff.json` into `--out DIR` (default `.rebyte/tmp/objdiff/<addr>/`).
