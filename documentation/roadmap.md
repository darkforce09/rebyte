# Roadmap

**Status:** live

The reconstruction plan, area claim list, library queue, and open engineering items. Steps advance only when prerequisites are checked off; experiment outcomes decide function states rather than skipping verification gates.

## Fixed Decisions

- **Target:** `arma3_x64.exe` 2.22.0.154103 and its shared Ghidra export, pinned by `pin.set` operations in the log.
- **Scope:** all 68,013 functions (68,012 initial rows plus split blocks), third-party libraries included.
- **Compiler:** MSVC 14.43 (`cl` 19.43.34810), flags `/O2 /GS- /fp:fast` unless a unit recipe overrides them.
- **Accepted:** `identical` (exact code bytes) or `equivalent` (5,000 agreeing emulator runs with every instruction reached, or all unreached instructions covered by a signed waiver in the log).
- **States:** `open` -> `identical`, `equivalent`, `generated` (deterministic generator, checked like any other), `library` (vendor or CRT code compiled identically or verified in emulation), `review` (all completed runs agreed with unreached instructions or time budget cutoff), `parked` (exhausted retry budget; best attempt kept). Finished means zero `open`, `review`, or `parked` rows.
- **Ladder:** L0 deterministic shape/clone generator; L1 fast small-model pass (under 256 bytes); L2 stronger model with divergence diagnostics fed back; L3 interactive tool-loop agent with checker runs for L2 failures and functions >= 1,000 bytes; otherwise `parked`. Inside a unit, callees precede callers, then smallest byte size first.

## Phase F: Foundation (Serial)

- [x] **F1** Repository skeleton.
- [x] **F2** Unified compiler wrapper and analysis toolchain for Wine and Windows using MSVC 14.43 `undname.exe` and Capstone (no LLVM/binutils dependencies).
- [x] **F3** `rebyte setup` with SHA-256 pin validation; clean setup and `rebyte verify` passing on Linux.
- [x] **F4** Class and function inventory recorded in the log and summarized by `rebyte status`.
- [x] **F5** `SuppressCache` and `LightReflector` imported cleanly as initial baseline classes.
- [x] **F6** Runbooks, roadmap, project guide (`CLAUDE.md`), and READMEs established.
- [x] **F7** Checker self-test (`bug.add` operations in the log) and workspace test suite verified.
- [ ] **F8** Repository milestones synced on GitHub with co-contributors.
- [x] **F9** Windows parity confirmed on `rebyte setup`, `rebyte verify`, and `rebyte verify --selftest`.
- [ ] **F10** Retire external pilot directory `a3-rust/.workstation/matching/` when Sam clears it.

## Parallel Execution Tracks

**M3**, **M7**, **S2**, and **S4** were validated on Linux prior to F9 and confirmed across both platforms.

### Track M: Verification and Method

- [x] **M1** Divergence diagnostics: failing entry arguments, memory context, call trace, and first differing call, write, return value, or fault.
- [x] **M2** Level L3 interactive agent loop (`rebyte agent` / `rebyte run --agent`).
- [x] **M3** Callee-first wave ordering from internal unit call graphs.
- [x] **M4** Coverage-guided seeding and signed waivers turning unreachable branches from `review` to `equivalent`.
- [x] **M5** Large-function benchmark (`SuppressCache`, `LightReflector`, and ten 1–10 kB functions) recorded below.
- [x] **M6** Indirect call-site and virtual signature verification from MSVC `.debug$S`/`.debug$T` CodeView records.
- [x] **M7** Deterministic and LLM header synthesis at exact field offsets before function generation (`this + offset` casts rejected).
- [ ] **M8** Re-run `SuppressCache` and `LightReflector` under M7 headers.

### Track P: Production Reconstruction

Phased size-band sweeps (`p1`, `sub25`, `25-50`, `50-100`, `100-150`, `150-256`, `256-500`, `500-1000`) are driven by `rebyte sweep` (see [Phased Sweeps Runbook](/documentation/runbooks/phased_sweeps.md)).

- [x] **P1** Pilot areas: `hovercraftx` (8/8 `< 1,000` B) and `thingx` (12/12 `< 1,000` B) verified on `main`; `uav` finished (`< 1,000` B).
- [ ] **P2** Phased sweeps across all 71 non-library engine areas (`/documentation/runbooks/phased_sweeps.md`) and claimed area batches.
- [ ] **P3** Second pass over finished areas for functions `>= 1,000` bytes using L2 and L3.

### Track G: Deterministic Generators

- [x] **G1** Level L0 pattern recognizers and structural clone matcher for constants, getters, setters, forwarders, constructors, destructors, RTTI, and thunks at zero token cost (`rebyte generate`).

### Track L: Third-Party Libraries

- [ ] **compiler objects** Microsoft C runtime matching (`rebyte library <area> --msvc`).
- [ ] **public source** Public-source vendor libraries built with MSVC 14.43 (`rebyte library <area> --source-dir ...`).
- [ ] **no source** Closed-source libraries worked as ordinary areas under Track P2.

### Track S: Scale and Tooling

- [x] **S1** Incremental change-filtered verification (`rebyte verify --changed`) while keeping full `rebyte verify` as merge gate.
- [x] **S2** Concurrent unit workers (`rebyte run --jobs N`) as daemon jobs controlled by `rebyte stop`, `rebyte pause` and `rebyte resume`, with `--hours` / `--token-budget` / `--commit`.
- [x] **S3** Automated status SVGs (`rebyte-report documentation/status`) validated locally and via git hooks.
- [x] **S4** Free function grouping (`free_<address>`, up to 12 functions per unit) across 38,657 non-class functions.
- [x] **S5** Speculative intra-unit wave execution (`--unit-jobs M`) with serial callee-ordered commits.
- [x] **S6** Unified root Rust workspace (`/crates/`), Iced native dashboard (`rebyte ui`), `rebyte split` row splitting, and static law validation (`cargo xtask check all`).
- [x] **S7** Typed model catalog, `Provider` trait, `pipeline` ladders in `.rebyte/config/pipeline.json`, per-call records with texts in `telemetry.db`, and function selection by `--fn`.
- [ ] **S8** Wire the ladder's `checks.shadow_tu` and delete `REBYTE_NO_SHADOW_TU` (read in `systems/verify/unit_check/shadow_tu.rs`; needs `rebyte verify --selftest`).
- [ ] **S9** Store the checker's own digest per call instead of the newest cached verdict's (re-export the digest function from `systems/verify/`; needs `rebyte verify --selftest`).
- [ ] **S10** Read `Tuning.rate_limits`: move the gemini-api per-model limits out of `gemini_api/` into its model table.
- [ ] **S11** Make `claude` honour `system_placement`, or drop the field from its table.
- [ ] **S12** Set real `max_concurrent` values per quota group once `rebyte inspect tuning` shows where calls collide (enforced today, `Unbounded` everywhere).
- [ ] **S13** Exercise best-of-N per-sample call rows with a real ladder step that has `samples` (written, never run).
- [ ] **S14** Give the remaining job kinds (verify, library, generate, claim, …) one shared clap/daemon args struct like `run`, `agent` and `sweep`.
- [ ] **S15** Move the remaining provider literals into `Tuning`: the 2000-character stderr clips (`providers/shared/reply.rs`), and the gemini brief guard, system folding and token estimate (`gemini_api/`).
- [ ] **S16** A `replay` command (re-check a saved reply without a model call); the `trial` command (several models on the same functions, nothing accepted) exists.
- [x] **S17** Project data in a signed operation log inside `state.db`, synced peer to peer over iroh with the relay inside `rebyte`; commits carry a `Rebyte-Data:` trailer and no data file is tracked.
- [ ] **S18** Run the two-machine test ([runbook](/documentation/runbooks/peer_sync_two_machines.md)).

## Phase E: Completion

- [ ] **E1** Clear remaining `review` rows via extended coverage seeding or signed waivers.
- [ ] **E2** Re-run `parked` rows once stronger passes or shared headers land.
- [ ] **E3** Naming pass from RTTI, strings, and script tables, re-verifying every rename.

## Large-function test (M5)

Run 2026-11-21 with `rebyte run --caller claude --agent --agent-budget 30 --jobs 4` (`opus` / `claude-opus-5-5` for both L2 and L3; 8 L2 tries, capped at 30 L3 checker runs). Two fresh classes (`CoverVars`, `EPERagDoll`) synthesized headers deterministically (0 tokens). All 12 functions were subsequently verified with `rebyte verify` (**73 functions checked across all 12 units, 0 broken**, every M5 function `stopped="all runs done"`).

| Bucket | Area / Unit | Address | Bytes | Solved at | L2 tries | L3 turns (checks) | Prompt tokens (in+cache) | Output tokens | Cost (USD) | Final state | Runs / Coverage (missed) | Identical B |
|---|---|---|---:|---|---:|---|---:|---:|---:|---|---|---:|
| Pilot | `ai-brain` / `SuppressCache` | `0x1413ad520` | 2,912 | L3 | 8 | 8 (5) | 1,390,387 | 182,381 | $6.23 | `review` | 3,751 / 94.8% (32) | 370 / 2,577 |
| Pilot | `render` / `LightReflector` | `0x1410a6140` | 3,042 | L2 | 6 | 0 (0) | 399,126 | 34,838 | $1.45 | `review` | 5,554 / 37.9% (492) | 641 / 2,546 |
| Fresh 1–3 kB | `hovercraftx` / `HovercraftEPEType` | `0x140df3b80` | 1,363 | L2 | 2 | 0 (0) | 72,645 | 13,480 | $0.61 | `review` | 1,645 / 89.8% (35) | 174 / 1,232 |
| Fresh 1–3 kB | `uav` / `free_14078bc90` | `0x14078bc90` | 1,573 | L2 | 3 | 0 (0) | 83,612 | 9,629 | $0.46 | `review` | 5,258 / 98.0% (5) | 207 / 1,241 |
| Fresh 1–3 kB | `thingx` / `ThingEPE` | `0x140f15000` | 1,609 | L3 | 8 | 4 (2) | 823,786 | 95,512 | $3.46 | `review` | 3,658 / 98.1% (7) | 238 / 2,047 |
| Fresh 1–3 kB | `files` / `FileServerST` | `0x1403b3440` | 1,950 | L2 | 3 | 0 (0) | 138,287 | 28,007 | $1.05 | `review` | 2,955 / 67.3% (155) | 222 / 1,885 |
| Fresh 1–3 kB | `navigation` / `CoverVars` | `0x140e51000` | 2,084 | L2 | 6 | 0 (0) | 247,259 | 22,629 | $0.94 | `review` | 5,525 / 82.7% (87) | 497 / 1,841 |
| Fresh 1–3 kB | `audio` / `SoundSystemOAL` | `0x1409541f0` | 2,149 | L2 | 5 | 0 (0) | 322,787 | 50,857 | $1.75 | `review` | 4,665 / 84.1% (85) | 393 / 2,025 |
| Fresh 1–3 kB | `ai-fsm` / `FSMScripted`\* | `0x141386f90` | 2,451 | L3 | 9\* | 20 (17) | 2,607,130 | 170,745 | $6.42 | `review` | 5,591 / 56.1% (282) | 404 / 2,029 |
| Fresh 3–10 kB | `scripting` / `GameDataHashMap` | `0x14083a340` | 3,917 | L3 | 8 | 17 (11) | 2,686,671 | 188,874 | $6.96 | `review` | 5,507 / 45.5% (520) | 775 / 3,928 |
| Fresh 3–10 kB | `physics` / `EPERagDoll` | `0x1415b54f0` | 4,811 | L2 | 3 | 0 (0) | 250,604 | 51,251 | $1.88 | `review` | 5,521 / 24.4% (928) | 900 / 4,458 |
| Fresh 3–10 kB | `hud` / `CStaticMapMain` | `0x141511a00` | 7,755 | L2 | 4 | 0 (0) | 503,597 | 96,496 | $3.32 | `review` | 932 / 72.5% (433) | 1,002 / 6,588 |
| **Total / Mean** | **12 functions** | | **35,616** | **8 L2, 4 L3** | **65** | **49 (35)** | **9,525,891** | **944,699** | **$34.55** | **12 `review`, 0 `parked`** | **mean 70.9% cov** | |

\* `FSMScripted` (`0x141386f90`) timed out at run 352 on L2 try 1 during the 4-way run and was stored as `review`; `rebyte verify` caught a divergence at run 385 (`review -> differs`), so it was reopened with `rebyte verify FSMScripted --update` and re-run solo (8 L2 tries + 20 L3 turns / 17 checks). The row totals include both the initial timed-out try (\$0.58, 15,785 output tokens) and the clean solo pass (\$5.84, 154,960 output tokens). Costs reflect summed session totals from `session_cost_usd`.

**Findings & P3 forecast:**

- **Pass rate & L3 efficacy:** **12 / 12 (100%)** agreed across all completed emulator runs with **0 `parked`** and **0 sibling regressions**. **8 / 12 (67%)** passed in L2 alone (mean 4.0 tries, \$1.43/fn, range \$0.46–\$3.32). All **4 / 4 (100%)** L2 failures passed in L3 using 2–17 of the 30-check budget (mean \$5.77/fn, range \$3.46–\$6.96).
- **Coverage bottleneck (`review`, not `equivalent`):** Large functions frequently land in `review` due to fixed stub returns, MSVC static-local init guards, and `RefCount` destructor branches; Track **E1** expands stubbed-return diversity before waiver review.
- **Verification gate:** Always run `rebyte verify` uncontended after parallel runs so timeout cutoffs cannot mask late divergences.
- **P3 forecast (`>= 1,000` B engine functions):** 5,033 open engine functions remain at `>= 1,000` B (plus 657 in library areas); fronting L2 with contributor models and escalating failures to L3 keeps large-function spend bounded.

## Claim list

This section is human-readable documentation. Active contributor claims are `claim.add` operations in the log (managed by `rebyte claim`), and canonical area layers/libraries are `areas.*` configuration (`rebyte config show`). `rebyte-report` renders the pictures in the [README](/README.md#reconstruction-status) from the log, failing if any area or library is missing.

### libraries

- [ ] `simul-weather` (2,675 functions, 397 kB)
- [ ] `lzo` (8 functions, 70 kB)
- [ ] `rtdynamics` (378 functions, 3 kB)

### base

- [ ] `shared` (6,196 functions, 2,996 kB): Sam
- [ ] `containers` (350 functions, 116 kB): Sam
- [ ] `memory` (793 functions, 675 kB): Sam
- [ ] `debug` (88 functions, 36 kB): Sam
- [ ] `jobs` (92 functions, 21 kB): Sam
- [ ] `unreached` (2,158 functions, 952 kB): Sam

### data

- [ ] `files` (879 functions, 367 kB)
- [ ] `config` (1,033 functions, 389 kB)
- [ ] `savegame` (920 functions, 484 kB)

### script

- [ ] `scripting` (6,643 functions, 3,217 kB)

### protocol

- [ ] `network` (8,417 functions, 2,090 kB)
- [ ] `steam` (290 functions, 66 kB)
- [ ] `statistics-lib` (241 functions, 53 kB)
- [ ] `battleye` (56 functions, 10 kB): deferred (Sam, 2026-11-16 — skipped in engine sweeps)

### assets

- [ ] `animation` (450 functions, 188 kB)

### devices

- [ ] `platform` (287 functions, 85 kB)
- [ ] `audio` (1,129 functions, 283 kB)
- [ ] `render` (3,544 functions, 1,618 kB)

### entity-base

- [ ] `environment` (89 functions, 28 kB)
- [ ] `damage` (93 functions, 27 kB)
- [ ] `physics` (753 functions, 274 kB)
- [ ] `sensors` (442 functions, 109 kB)
- [ ] `ammo` (438 functions, 152 kB)
- [ ] `entity` (872 functions, 256 kB)
- [ ] `effects` (494 functions, 192 kB)
- [ ] `weapons` (608 functions, 215 kB)
- [ ] `entityai` (627 functions, 283 kB)

### entity-families

- [x] `hovercraftx` (13 functions, 3 kB): Sam
- [ ] `targets` (110 functions, 24 kB): David
- [ ] `thing` (42 functions, 18 kB): David
- [x] `thingx` (19 functions, 3 kB): Sam
- [ ] `flag` (73 functions, 14 kB): David
- [x] `uav` (21 functions, 4 kB): Sam
- [ ] `airport` (76 functions, 18 kB): David
- [ ] `camera` (204 functions, 94 kB): David
- [ ] `shipx` (29 functions, 11 kB): David
- [ ] `paraglide` (67 functions, 25 kB): David
- [ ] `submarinex` (44 functions, 15 kB): David
- [ ] `logic` (97 functions, 31 kB): David
- [ ] `airplanex` (62 functions, 52 kB): David
- [ ] `carx` (102 functions, 37 kB): David
- [ ] `tankx` (41 functions, 23 kB): David
- [ ] `seagull` (75 functions, 33 kB): David
- [ ] `parachute` (76 functions, 22 kB): David
- [ ] `building` (166 functions, 49 kB): David
- [ ] `ship` (98 functions, 37 kB): David
- [ ] `helicopterx` (54 functions, 26 kB): David
- [ ] `tank` (103 functions, 48 kB): David
- [ ] `car` (190 functions, 100 kB): David
- [ ] `motorcycle` (87 functions, 25 kB): David
- [ ] `helicopterrtd` (236 functions, 67 kB)
- [ ] `tankorcar` (110 functions, 44 kB): David
- [ ] `airplane` (203 functions, 120 kB)
- [ ] `helicopter` (205 functions, 115 kB)
- [ ] `turrets` (392 functions, 184 kB)
- [ ] `transport` (1,097 functions, 488 kB)
- [ ] `soldier` (1,962 functions, 849 kB)
- [ ] `animal` (437 functions, 181 kB)

### ai

- [ ] `navigation` (289 functions, 137 kB)
- [ ] `ai-brain` (303 functions, 140 kB)
- [ ] `ai-group` (184 functions, 83 kB)
- [ ] `ai-fsm` (347 functions, 119 kB)
- [ ] `radio` (748 functions, 313 kB)

### world

- [ ] `world` (620 functions, 321 kB)
- [ ] `missions` (470 functions, 260 kB)

### ui

- [ ] `curator` (343 functions, 224 kB)
- [ ] `ui` (4,319 functions, 1,921 kB)
- [ ] `hud` (1,580 functions, 900 kB)
- [ ] `editor` (3,073 functions, 1,532 kB)

## Libraries

Track L vendor libraries: `compiler objects` matches the pinned compiler's objects, `public source` builds public source with MSVC 14.43, `no source` has no public source and is worked under P2. `rebyte-report` renders the library checklist in [README](/README.md#reconstruction-status) from the log.

- [ ] `cpp-runtime` (3,844 functions, 704 kB; compiler objects, the pinned compiler's own objects): Sam
- [ ] `clipper2` (36 functions, 15 kB; public source, built with the game's compiler): Sam
- [ ] `zlib` (81 functions, 26 kB; public source, built with the game's compiler): Sam
- [ ] `theora` (93 functions, 40 kB; public source, built with the game's compiler): Sam
- [ ] `speex` (131 functions, 86 kB; public source, built with the game's compiler): Sam
- [ ] `opus` (185 functions, 146 kB; public source, built with the game's compiler): Sam
- [ ] `vorbis` (203 functions, 130 kB; public source, built with the game's compiler): Sam
- [ ] `regex-boost` (314 functions, 169 kB; public source, built with the game's compiler): Sam
- [ ] `physx-sdk` (952 functions, 517 kB; public source, built with the game's compiler): Sam
- [ ] `freeimage` (1,719 functions, 615 kB; public source, built with the game's compiler): Sam
- [ ] `openssl-aes` (17 functions, 54 kB; no source, worked as an ordinary area)
- [ ] `miniupnpc` (33 functions, 14 kB; no source, worked as an ordinary area)
- [ ] `xapobase` (47 functions, 8 kB; no source, worked as an ordinary area)
- [ ] `botan` (547 functions, 244 kB; no source, worked as an ordinary area)
