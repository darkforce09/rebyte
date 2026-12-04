# verify

Equivalence verification system that decides whether rebuilt functions behave identically to `arma3_x64.exe`. Every other system trusts this verdict: a function leaves the `open` state only when verification accepts it.

## Structure

- **check_types/**: Shared verification config (`CheckConfig`, `RUNS`, `SECONDS`, `TIME_BUDGET`) and per-function outcome type (`FunctionCheck`), kept below `library_check/`, `systems/library_match/`, and `unit_check/`.
- **library_check/**: COFF `.lib` archive parsing, library COFF byte/relocation comparison, vftable symbol matching, cached `library`-row symbol resolution, and pinned `msvc:<lib>#<member>` verification.
- **non_code/**: Read-only verification of non-code COFF artifacts (`rebyte verify --non-code`): vftable slot/RTTI layout, initialized `DAT_14...`/`PTR_14...` globals and `.rdata` constants, and `.pdata`/`.xdata` unwind metadata.
- **emulation_check/**: Differential 5,000-seed emulation loop (plus optional bit-exact IEEE-754 strict-float corner bank), verdict cache fingerprinting (`runner/`), structured first-divergence diagnosis (`divergence/`), and `tests/`.
- **coverage_search/**: Coverage-guided input mutation search that steers runs toward unreached orig basic blocks.
- **waiver/**: Signed unreachable-instruction ledger and validation (`ledger/`, `waiver.sign`/`waiver.revoke` operations in the log) plus `rebyte waive` subcommands (`commands/`).
- **unit_check/**: Compiles one unit, runs byte comparison + emulation + signed waiver checks, computes sibling content identities, maps verdicts to states, and formats failure feedback (`attempt_feedback.rs`).
- **service/**: Composable `Verifier` service trait (`LocalVerifier` + portable `.obj`/verdict `CachedPeerVerifier` decorator backed by `cache.obj_cache_index` and optional P2P blob fetchers).
- **command/**: `rebyte verify` batch command, `--changed` filtering by edited sources, headers and checker code (`changed_units.rs`), `review` settlement, and `--reopen` source-block removal.
- **selftest/**: Plants known wrong edits from the `bug.add` operations in the log and requires `differs` for every one (`rebyte verify --selftest`).

## Rules when changing this folder

- Run `rebyte verify --selftest`. Every planted bug must be rejected.
- Any edit to `emulation_check/` or `coverage_search/` changes `DIGEST_SOURCES`, invalidating cached verdicts on the next `rebyte verify`.
- Unreached code is `review`, never `equivalent`, unless every missed instruction carries a matching signed waiver in the log.
- Coverage is measured over every instruction of the game's function except bytes that provably never execute: `nop`/`int3` padding and `jmp`s directly after an unconditional `jmp`/`ret` that no direct branch targets (none in a function with an indirect jump). These need no waiver.
- A function is checked over its real code size (`disasm::code_size`), which completes a recorded size that stops mid-code.
