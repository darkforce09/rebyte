# Daily Reconstruction

**Status:** live

**Audience / Trigger:** Contributors claiming, generating, verifying, splitting, waiving, and merging engine areas.

## Claim and Isolate an Area

1. Check free areas/byte bands and claim your target range (claims are `claim.add` operations in the log, the single source of truth):
   ```bash
   rebyte claim list
   rebyte claim free --min-bytes 0 --max-bytes 1000 --target-functions 6000
   rebyte claim add <area1> [<area2> ...] --min-bytes 0 --max-bytes 1000
   ```
   `rebyte run` and `rebyte sweep` skip any `(area, byte_size)` owned by another contributor relative to the active owner in `.rebyte/config/config.json` (or `REBYTE_OWNER`).
2. When working in parallel with another session, use a linked worktree (it shares the main checkout's `.rebyte/`):
   ```bash
   git worktree add .worktrees/<area> -b <area>
   cd .worktrees/<area>
   ```

## Reconstruct and Monitor

- Run deterministic L0 shape/clone passes first, then unattended LLM passes:
  ```bash
  rebyte generate <area> --jobs 4
  rebyte run <area> --jobs 4 --ladder claude --hours 8 --token-budget 20000000 --commit
  ```
- `--ladder NAME` picks a ladder from this machine's `.rebyte/config/pipeline.json` (`rebyte llm list` names them; the default is its `default_ladder`; the compiled default ladders apply when the file is missing): `claude`, `claude-fast`, `claude-turbo`, `agy`, `agy-claude`, `agy-fast`, `agy-turbo`, `muse`, `muse-api`, `gemini-api`. `--model PROVIDER/MODEL[:EFFORT] [--tries N]` runs one model at every size instead. `gemini-api` reads keys from `GEMINI_API_KEY`, `GOOGLE_API_KEY`, `META_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, or `secrets` in `.rebyte/config/config.json`. `rebyte llm ladder --ladder NAME --size N` prints the steps a function of N bytes gets; `rebyte llm ladder set FILE`, `set --default NAME` and `reset` change this machine's ladders. `rebyte llm ping PROVIDER/MODEL[:EFFORT]` makes one tiny real call and prints the reply, tokens, latency and cost, to check a provider or model is wired before a run.
- Monitor live progress from another shell:
  ```bash
  rebyte ui
  rebyte watch --once
  ```
- **Agent-driven sessions (e.g., Antigravity):** Start `rebyte daemon` as a persistent background daemon task (`IsDaemon: true`) before submitting `--detach` jobs (stopping any stale auto-started daemon first). Short-lived agent commands tear down their per-command network/runtime environment on exit; an auto-started daemon left behind by an exited command will fail new `agy` model-catalog lookups until restarted as a persistent daemon task.
- Choose functions the same way for `rebyte run`, `rebyte agent` and `rebyte llm prompt`: names (areas, `all-engine`, classes), or `--fn 0x14...` (repeatable; the unit is found from the address, and the state and size filters are off unless given). Narrow with `--state open,parked,review` (default `open`), `--band ID` or `--min-bytes N --max-bytes N` (defaults: `run` under 1000 B, `agent` 1000 B and up), and `--limit N`. `run` also takes `--from-step N` (start at the Nth step of those that apply to a function's size) and `--agent | --no-agent`. One function on one model:
  ```bash
  rebyte run --fn 0x14... --model claude/sonnet:low --tries 2
  ```
- Pause cleanly at any time with `rebyte pause` (or end the job with `rebyte stop`): active workers finish their current try, accepted units are exported under `/engine/`, and the job stops. `--now` kills the running model and compiler processes instead of waiting. `rebyte resume` continues paused jobs; `rebyte resume --job ID --jobs N --ladder NAME` continues one with another worker count or ladder. `rebyte jobs` lists jobs; `rebyte jobs show ID` prints one job's parameters, its progress (calls, accepted, outcomes) and what each worker is on.
- Every job writes `.rebyte/logs/job-<id>.log`; `rebyte logs <id> --follow` tails it (`--debug` adds provider pacing, retries and pool trips). `rebyte inspect history 0x14...` lists every attempt on one function, `rebyte inspect call <id> --prompt` prints exactly what a call sent, and `rebyte inspect tuning --by provider,model,effort --job <id>` compares pass rates, attempts and cost. `rebyte debug prune --older-than 30` drops old call texts from `telemetry.db` (the `calls` rows stay).
- Consecutive failed model calls (the profile's `outage_after_failures`, two for every model today) pause that model's quota group (for `agy`, its Claude and Gemini models separately) in daemon memory. The count is shared by every job on the group. Runs on that group stop starting tries until `rebyte pools clear <group>` clears it; `rebyte pools` lists paused groups and why. A profile's `max_concurrent` caps that group's calls in flight across all jobs (every model is unbounded today).
- Stage switches live in the ladder, not the environment: `pattern.enabled` and `pattern.clones` (the pattern stage and clone propagation), `checks.auto_repair`, `checks.synth_header` and `checks.shadow_tu`, `staged_waves` (first step across every unit before the later steps), and a step's `samples` (2 to 4 models for parallel best-of-N first tries). Copy a ladder in `.rebyte/config/pipeline.json`, change the switch, and load it with `rebyte llm ladder set FILE` to try it.

## Verify, Split, and Waive

1. Re-verify the worked area (or changed units only via `rebyte verify --changed`):
   ```bash
   RAYON_NUM_THREADS=4 rebyte --compile-jobs 4 verify --jobs 4 <area>
   ```
2. Settle slow `review` or `differs` functions uncontended:
   ```bash
   rebyte verify <area> --seconds 1800 --jobs 3 --update
   ```
   Use `--update --reopen 0x14...` when an accepted function fails uncontended verification or breaks a sibling build and needs re-opening cleanly.
3. Extract tail blocks whose bytes extend past the next recipe row (`review` instructions past `ret`):
   ```bash
   rebyte split <area> --dry-run
   rebyte split <area>
   ```
4. Inspect remaining `review` instructions and record human-reviewed waivers (`waiver.sign` operations in the log):
   ```bash
   rebyte waive inspect <Class> --only 0x14...
   rebyte waive sign <Class> 0x14... --reason "<why unreachable>"
   rebyte waive list
   ```
5. Put a new type shared by several areas in a sibling header under `/engine/include/engine/`. Editing an existing shared header re-opens every unit that includes it, so re-run `rebyte verify` on those areas afterwards.

## Finishing

If you used a worktree, merge it into `main` and remove it (`git worktree remove .worktrees/<area>`, then delete the branch). The `pre-commit` hook redraws the status pictures.
