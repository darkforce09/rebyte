# `systems/verify/non_code`

Read-only verification of non-code COFF artifacts emitted by MSVC alongside reconstructed functions (`rebyte verify --non-code [area|Class ...]`).

## Owns

- `mod.rs` — `NonCodeReport`, `NonCodeFinding`, `NonCodeOptions`, per-unit COFF inspection (`inspect_object`), and parallel multi-unit runner (`run`, `run_on_units`).
- `vtables.rs` — inspects compiled `??_7...@@6B...` vftable symbols, slot counts, slot relocations, and RTTI Complete Object Locator (`??_R4...`) presence against `analysis.db` (`vtables` / `vtable_slots`) and `OrigImage`.
- `globals.rs` — verifies initialized `DAT_14...` / `PTR_14...` global definitions (exact relocated pointer targets and non-relocated bytes) and read-only `.rdata` constants (`??_C@`, `__real@`, `__xmm@`) against `OrigImage`.
- `unwind.rs` — cross-checks compiled `.pdata`/`.xdata` `UNWIND_INFO` records (prolog/frame presence, `UNW_FLAG_EHANDLER`/`UNW_FLAG_UHANDLER` parity, stack allocation sanity) against `OrigImage`'s PE64 `.pdata` `RUNTIME_FUNCTION` table.
- `tests.rs` — unit tests covering matching and planted-mismatch vtables, globals/`.rdata`, and `.pdata`/`.xdata` unwind metadata.
