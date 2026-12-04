# function_diff

Read-only diff of one rebuilt function against the game, built for large functions (1–30 KB) where a byte-at-offset comparison stops saying anything after the first size change. It backs `rebyte diff <fn|audit|kuna> <0x14…>` and the agent `audit` tool.

## How it works

1. `target.rs` loads both sides: the game's bytes (size bounded by `.pdata` and the next function) and the compiled object. The object is compiled now from the unit's source (`msvc::compile_unit`, same flags and include order as the verifier, cached by content), from `--source` or the global `--worktree`, or read from `--obj`. Nothing is written to the databases and nothing is emulated.
2. `decoded.rs` decodes both sides with iced-x86 and resolves every call target, rip-relative operand and stack slot by meaning: the game side from absolute addresses, the object side from its relocations (`FUN_`/`DAT_` names, literal bytes). Instruction bytes are kept with displacement and branch fields masked, so equal code compares equal wherever it sits.
3. `calls.rs` aligns the two call sequences (longest common subsequence; a symbol without a game address matches softly).
4. `regions.rs` cuts both sides at aligned calls: about one region per 1,700 B by default, `--regions N`, `--regions calls` (one per call gap), or `--ranges` (each game-offset range starts at its first aligned call). Regions start at the same call on both sides, so each one compares on its own.
5. `analysis.rs` computes per-region bytes, instructions, calls, opcode deltas and the fuzzy match (the checker's `classified_diff` per region, summed), plus lockstep positions for side-by-side windows.
6. `frame.rs` reads the prologue (pushes, frame pointer, stack allocation, XMM save order) and distinct stack slots; `constants.rs` counts read-only constants loaded by SSE instructions, by value.
7. `report.rs` builds the serialisable reports (`--json`), `render.rs` the text; `kuna_view.rs` decompiles both sides with Kuna and diffs the normalised pseudo-C per call-anchored segment (`engines/kuna/semantic_diff.rs`), caching the object's pseudo-C under `.rebyte/cache/kuna_diff/` by SHA-256.

## Boundaries

- Lives outside `engines/binary/` on purpose: files there feed the checker digest, so adding analysis code there would invalidate every cached verdict.
- Uses `byte_compare::compare` unchanged for the exact byte numbers; never decides a verdict.
- Instruction counts are true instruction counts; regions and constants are shift-invariant, exact byte match is not.
