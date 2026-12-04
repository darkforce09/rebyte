# 4-Worktree Scheduler Measurements & Thresholds

**Status:** live

Empirical Phase 0 baseline measurements for the global scheduler and Linux `systemd` cgroup limits.

## 1. Test Environment & Hardware Profile

Measured on Sam's primary Linux workstation on `2026-11-24` using the Rust `1.100.0` release `rebyte` binary:

| Property | Measured Value |
|---|---|
| Host OS / Container | `bazzite` Linux host, `agents` distrobox (shared PID namespace with host; `systemd-run --user --scope` verified) |
| CPU | Intel Core i7-14700K (20 physical cores / 28 hardware threads) |
| Physical RAM (`MemTotal`) | `31,841 MiB` (31.1 GiB) |
| Swap | `15,920 MiB` (15.5 GiB) `/dev/zram0` compressed-RAM swap (no disk swap — swap usage consumes physical RAM and CPU) |
| Idle Desktop Baseline (10 s) | `MemAvailable` median `20,520 MiB` (`20,487–20,552 MiB`), `MemUsed` `11,321 MiB` (`AnonPages` `8,705 MiB`, `Slab` `2,301 MiB`, `Cached` `16,463 MiB`, `SwapUsed` `0 MiB`), CPU busy `6.1%`, `load1` `3.44`, PSI `memory` `0.00 / 0.00`, PSI `cpu` `0.00` |

### Uncoordinated Per-Process Defaults (Pre-Phase 3 Baseline)

Without a central scheduler, each `rebyte` process enforces its own local limits independently:

- `CompileLimiter` (`/crates/foundation/msvc_compiler/src/compiler/limiter.rs`): `6` concurrent Wine `cl.exe` permits per `rebyte` process (`24` across 4 worktrees), and `compile_batch_cached` launches `cl.exe /MP8` per single permit (`36` concurrent `cl.exe` processes across 4 worktrees).
- `EmuLimiter` (`/crates/verification/equivalence_checker/src/verdict/runner.rs`): `(cpus / 4).max(2)` = `7` concurrent emulations per `rebyte` process (`28` across 4 worktrees).
- `SEED_POOL`: `available_parallelism()` = `28` Rayon threads per `rebyte` process (`112` seed threads across 4 worktrees), plus outer verification threads (`--jobs 6`).

---

## 2. 4-Worktree Workload & Sampling Methodology

- **Worktrees:** 4 detached temporary worktrees staged at `HEAD` under `.worktrees/phase0-bench-{1..4}` and removed immediately after capture.
- **Workload:** 4 concurrent `rebyte verify --seconds 15 <area>` invocations with default uncoordinated concurrency (`--jobs 6 --compile-jobs 6`), targeting four balanced medium areas (`~602` `.cpp` files and `~970` `equivalent`/`review` functions combined):
  1. `audio` (165 `.cpp`, 328 `equivalent`, 31 `review`)
  2. `config` (151 `.cpp`, 238 `equivalent`, 96 `review`)
  3. `files` (149 `.cpp`, 136 `equivalent`, 17 `review`)
  4. `animation` (137 `.cpp`, 112 `equivalent`, 12 `review`)
- **Cache isolation:** `.workstation/cache/objs` and `.workstation/cache/verdicts-rs` were moved aside during the 180-second run (and unconditionally restored afterwards) so all 4 worktrees exercised real uncached `cl.exe` compilation under Wine and real uncached Unicorn/Rayon emulation.
- **Sampling cadence:** 1.0-second drift-free sampling via a temporary script under `.workstation/` capturing `/proc/meminfo`, `/proc/pressure/{memory,cpu,io}`, `/proc/loadavg`, `/proc/stat`, live `compile-status` / `emu-status` counts, and mutually exclusive per-process-group RSS, counts, and thread totals (`10 s` baseline + `180 s` workload + `10 s` cooldown).
- **Caller CLI footprint (zero-token baseline):** Measured separately via cold `--version` peak RSS (`claude` `22 MiB`, `agy` `172 MiB`, `muse` `12 MiB`). Active LLM CLI sessions during `rebyte run` typically consume `~150–400 MiB` per concurrent call.

---

## 3. Measured 4-Worktree Resource Profile

### System Memory, PSI & CPU

| Metric | Baseline (10 s) | Workload Median | Workload p95 | Workload Peak / Min |
|---|---:|---:|---:|---:|
| `MemAvailable` | `20,520 MiB` | `13,516 MiB` | `16,867 MiB` | **`11,939 MiB` min** (`-8,582 MiB`) |
| `MemUsed` (`Total - Avail`) | `11,321 MiB` | `18,325 MiB` | `19,537 MiB` | **`19,903 MiB` max** |
| `AnonPages` | `8,705 MiB` | `15,763 MiB` | `16,834 MiB` | **`16,968 MiB` max** (`+8,263 MiB`) |
| `Slab` | `2,301 MiB` | `2,266 MiB` | `2,288 MiB` | `2,318 MiB` max |
| `Cached` | `16,463 MiB` | `10,578 MiB` | `12,132 MiB` | `9,602 MiB` min (`-6,861 MiB`) |
| `SwapUsed` (`/dev/zram0`) | `0.00 MiB` | `0.54 MiB` | `0.54 MiB` | `0.54 MiB` max |
| `PSI memory` `some` / `full` (`avg10`) | `0.00 / 0.00` | `0.00 / 0.00` | `0.16 / 0.16` | `0.36 / 0.36` (`98 ms` total stall) |
| `PSI cpu` `some` (`avg10`) | `0.00` | `10.28%` | `12.50%` | **`12.68%`** (`17.4 s` stall / 180 s) |
| `PSI io` `some` / `full` (`avg10`) | `18.71 / 17.06` | `0.11 / 0.03` | `9.98 / 5.93` | `14.47 / 11.57` (`3.25 s` / `1.64 s` stall) |
| CPU busy (`user` / `sys` / `iowait`) | `6.1%` (`3.6` / `2.4` / `0.0`) | `69.4%` (`41.1` / `27.5` / `0.0`) | `73.0%` (`48.9` / `35.1` / `3.3`) | `74.9%` (`52.9%` / **`37.2%` sys** / `26.7%`) |
| `load1` / runnable tasks | `3.44` / `2` | `57.35` / `23` | `69.62` / `35` | **`70.21`** / **`47` runnable** |

### Per-Process-Group Counts, RSS & Threads

| Process Group | Workload Median (Count / RSS / Threads) | Workload Peak (Count / RSS / Threads) | Peak Single-Process RSS |
|---|---|---|---|
| `rebyte` | `4` / `7,048 MiB` / `364 t` | `4` / **`8,344 MiB`** / `364 t` | **`2,505 MiB`** |
| `cl.exe` (Wine) | `0` / `0 MiB` / `0 t` *(compile phase `t=11–12 s`)* | **`36`** / **`2,061 MiB`** / `128 t` | `64.5 MiB` |
| `wineserver` | `1` / `11.5 MiB` / `1 t` | `1` / `11.5 MiB` / `1 t` | `11.5 MiB` |
| `wine` helpers & wrappers | `6` / `88.9 MiB` / `45 t` | `7` / **`238.2 MiB`** / `57 t` | `150.8 MiB` |
| `rebyte`-descendant wrappers/callers | `0` / `0 MiB` / `0 t` | `8` / `21.8 MiB` / `39 t` | `3.7 MiB` |
| **`workload_total`** | `11` / `7,147 MiB` / `410 t` | **`56`** / **`8,445 MiB`** / **`461 t`** | — |

### Key Timeline Transitions

1. **Compile burst (`t = 11–12 s`):** All 4 worktrees entered `compile_batch_cached` simultaneously (`compile_status = 4`). Each `/MP8` batch spawned `1` driver + `8` worker `cl.exe` processes (`36` simultaneous `cl.exe` processes, `2,061 MiB` RSS, `128` threads) plus `238 MiB` Wine wrappers and `11.5 MiB` `wineserver` (`461` total workload threads).
2. **Emulation allocation cliff (`t = 13–14 s`):** Entering emulation (`emu_status = 24`) jumped `rebyte` RSS from `46 MiB` to `5,726 MiB` in 1 second (`+5.68 GiB`), evicting page cache and producing the run's brief `PSI memory` blip (`0.36%` `some`/`full` `avg10`, `0.54 MiB` zram).
3. **Sustained 4-worktree emulation plateau (`t = 14–135 s`):** `rebyte` RSS climbed to `8,344 MiB` (`2,505 MiB` max single process, `~348 MiB` per active emulation slot), `load1` reached `70.21` with `47` runnable tasks, kernel `sys` CPU hit `37.2%` while total CPU capped at `74.9%`, and `PSI cpu some avg10` held at `10.3–12.7%`.
4. **2-worktree step-down (`t = 136–190 s`):** Once `files` and `animation` exited (dropping active emulations from `24` to `12` and `rebyte` threads from `364` to `184`), `rebyte` RSS halved (`8,344 MiB` → `3,754–4,173 MiB`), `MemAvailable` recovered `+4.3 GiB`, and `PSI cpu some avg10` dropped 5× (`12.7%` → `2.6%`).
5. **Cooldown (`t = 190–200 s`):** Stopping workers returned `MemAvailable` immediately to `20,774 MiB`, leaving only persistent `wineserver` (`11.5 MiB`, 1 thread) and 6 idle Wine background services (`88.9 MiB`, 45 threads).

---

## 4. Observed Bottleneck Analysis

1. **Primary bottleneck — Uncoordinated Unicorn/Rayon emulation oversubscription:** Running 4 independent `rebyte` processes created 4 separate `28`-thread `SEED_POOL`s plus `24` concurrent emulations (`364` `rebyte` threads). Instead of reaching 100% useful user CPU, the system spent up to **`37.2%` of total CPU in kernel `sys` time** (futex contention, `mmap`/page-fault churn, and QEMU translation-block flushes), drove `load1` to `70.2`, stalled CPU scheduling (`PSI cpu` `12.7%`), and consumed `8.34 GiB` of anonymous RAM (`~348 MiB` per active emulation).
2. **Secondary bottleneck — `/MP8` compile multiplication on single-threaded `wineserver`:** `compile_batch_cached` currently acquires a single `CompileLimiter` permit for a `cl.exe /MP8` batch (`9` `cl.exe` processes per permit), multiplying 4 worktrees into `36` simultaneous `cl.exe` processes (`2.06 GiB`) all serializing through one single-threaded `wineserver` process. During `rebyte run`, compile bursts overlap with both Unicorn emulation and concurrent LLM caller CLIs (`~2.5–5.0 GiB` across 4 worktrees).

---

## 5. Confirmed Phase 3 Scheduler & `systemd` Thresholds

Confirmed by Sam for Phase 3 (`rebyte daemon` global scheduler + Linux `systemd-run --user --scope`):

| Parameter | Confirmed Default | Rationale |
|---|---|---|
| `max_compile_slots` | **`6`** (global; `/MP<N>` capped to available global slots and acquires `N` permits) | Preserves full single-worktree compile speed (matches today's `DEFAULT_COMPILE_JOBS_LINUX = 6`), caps global `cl.exe` + Wine RSS to `~0.5–0.8 GiB`, and prevents 36-process `/MP` storms on single-threaded `wineserver`. |
| `max_emu_slots` | **`4`** (global) + 1 shared `SEED_POOL` of **`14` threads** (`(cpus / 2).clamp(4, 16)`) | Gives 1 concurrent emulation slot per active worktree across 4 sessions, cuts emulation RAM from `~8.3 GiB` to `~1.5–2.0 GiB`, keeps `load1 < 28`, and eliminates `37%` kernel `sys` thrashing and desktop `PSI cpu` stalls. |
| `min_free_mem_mb` | **`4096` MiB** (`4.0 GiB`) | Keeps ~13% of 31.1 GiB RAM available so page cache stays healthy and `/dev/zram0` compression does not thrash desktop responsiveness. |
| `/proc/pressure/memory` backoff (`avg10`) | **Soft:** `some >= 5.0` or `full >= 1.0`<br>**Hard:** `some >= 15.0` or `full >= 5.0`<br>**Resume:** `MemAvailable >= 4608 MiB`, `some < 2.0`, and `full < 0.5` | Healthy workload stayed at `0.00–0.36` (`avg10`), so `5% / 1%` triggers early backoff on real zram reclaim without false positives. |
| Linux `systemd` `MemoryHigh` | **`12G`** (`12,288 MiB`) | Fits expected Phase 3 peak (`~2.5 GiB` `rebyte daemon`/emu + `~0.8 GiB` Wine/`cl.exe` + `~3–5 GiB` concurrent caller CLIs = `~6–8.5 GiB`) with headroom while throttling only `rebyte daemon` if usage spikes. |
| Linux `systemd` `MemoryMax` | **`16G`** (`16,384 MiB`) | Hard OS ceiling (~51% of 31.1 GiB RAM): guarantees runaway memory is OOM-killed inside `a3-app-<hash>.scope` (and recovered as `paused` jobs on restart) rather than freezing the host desktop. |

---

## 6. Post-Refactor Performance Follow-Up Notes

The restructure prioritizes standardization and machine stability first; once Phases 1–4 are complete, the Phase 0 telemetry points directly to four high-leverage performance optimization tracks to revisit:

1. **Eliminate the `27–37%` kernel `sys` overhead inside Unicorn emulation:**
   - Even at `12` concurrent emulations (`t = 139–190 s`), `sys` CPU stayed at `32–37%` while total CPU plateaued at `60–72%`. Profile `rebyte verify` with `perf` / flamegraphs to isolate whether the `sys` time comes from Unicorn `uc_open`/`uc_mem_map`/`uc_close` `mmap`/`munmap` churn, QEMU `ctl_flush_tb()` lock contention, or Rayon task granularity, and evaluate pooling/reusing Unicorn `Uc` instances across seeds and functions.
2. **Reduce per-emulation RSS (`~348 MiB` per active slot):**
   - Measure what occupies the `~1.5–2.5 GiB` per `rebyte` process during verification (duplicated `arma3_x64.exe` mappings per Unicorn instance, per-seed buffer allocations, or QEMU TCG code-cache size). Sharing read-only code/rodata segments across Unicorn engines or tuning TCG cache size could allow raising `max_emu_slots` above `4` without increasing memory pressure.
3. **Permit-aware `/MP` batching and `wineserver` scaling:**
   - Measure single-threaded `wineserver` throughput vs. `cl.exe` concurrency (`4` vs. `6` vs. `8` global slots) and compare single-process `/MP<N>` against `N` individual `cl.exe` calls so compile batching saturates CPU without spawning `36` processes.
4. **Adaptive scheduler tuning after consolidation into `rebyte daemon`:**
   - Re-run this exact 1-second telemetry harness once `rebyte daemon` owns the single shared game image, single shared `SEED_POOL`, and global `CompileLimiter`/`EmuLimiter` (Phase 3+) to verify actual steady-state RSS, `sys%`, and wall-clock throughput on `audio`, `config`, `files`, and `animation`, and tune `max_compile_slots`, `max_emu_slots`, and `SEED_POOL` thread counts upward if headroom allows.
