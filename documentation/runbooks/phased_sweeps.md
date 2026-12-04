# Phased Sweeps

**Status:** live

**Audience / Trigger:** Executing Track P1 (`uav` `< 1,000` B) or Track P2 size-band sweeps (`[min_bytes, max_bytes)`) across the 71 included engine areas using `rebyte sweep`.

## Scope and Size Bands

Out of 86 areas of classes in the log (source under `/engine/src/`):

- **71 engine areas (`all-engine`)**: included in phased size-band sweeps.
- **14 vendor/CRT areas**: skipped in sweeps (`botan`, `clipper2`, `cpp-runtime`, `freeimage`, `miniupnpc`, `openssl-aes`, `opus`, `physx-sdk`, `regex-boost`, `speex`, `theora`, `vorbis`, `xapobase`, `zlib`); worked via `rebyte library` or explicit claims.
- **1 deferred area (`battleye`)**: skipped in sweeps per `/documentation/roadmap.md`.

Canonical phases executed in strict ascending `[min_bytes, max_bytes)` bands: `p1` (`uav < 1000`), `sub25`, `25-50`, `50-100`, `100-150`, `150-180`, `180-215`, `215-256`, `256-500`, `500-1000`, plus compound groups `p2-under50`, `p2-under150`, `150-256`, `p2-all`. Compiler stubs, thunks, and deleting destructors are skipped automatically and cached in `.rebyte/db/cache.db`.

## Procedure

1. Inspect live remaining counts and USD estimates:
   ```bash
   rebyte sweep list
   ```
2. Claim the target byte band atomically in the log before starting:
   ```bash
   rebyte claim add all-engine --min-bytes 0 --max-bytes 25 --note "sub25"
   ```
3. Create an isolated worktree and launch the phase (bounding `--jobs` and `--compile-jobs` within machine RAM/CPU headroom):
   ```bash
   git worktree add .worktrees/sub25 -b sub25
   cd .worktrees/sub25
   rebyte --compile-jobs 6 sweep sub25 --jobs 8 --ladder muse
   ```
   Without `--ladder` the sweep uses the `default_ladder` of `.rebyte/config/pipeline.json`; `--model PROVIDER/MODEL[:EFFORT]` runs one model instead.
   Monitor progress live in another terminal via `rebyte ui` or `rebyte watch`.
4. Pause safely with `rebyte pause` (the current try finishes and accepted units are exported); `rebyte resume` continues the same job where it stopped, and `rebyte resume --job ID --jobs N --ladder NAME` continues it with another worker count or ladder. `rebyte jobs show ID` prints the sweep's parameters, progress and workers; `rebyte pools` lists quota groups paused after failing calls and `rebyte pools clear <group>` unpauses one.
5. After `rebyte sweep` auto-commits modified areas and completes post-phase verification (`0 broken`), merge the worktree back into `main` and remove it.
