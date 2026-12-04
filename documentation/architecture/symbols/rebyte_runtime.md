# Symbols — `rebyte_runtime`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/runtime/git/mod.rs` | 10 | `fn` | `run_git` | `pub` | Runs `git <args>` in `root`, failing with a service error on non-zero exit. |
| `crates/rebyte/src/runtime/git/mod.rs` | 28 | `fn` | `has_changes` | `pub` | Returns `true` when `git status --porcelain -- <paths>` reports any staged, modified, or untracked change. |
| `crates/rebyte/src/runtime/git/mod.rs` | 55 | `fn` | `stage_paths` | `pub` | Stages `paths` with `git add -- <paths>`. |
| `crates/rebyte/src/runtime/git/mod.rs` | 77 | `fn` | `commit_only` | `pub` | Commits strictly `paths` via `git commit --only [-q] -m <message> -- <paths>`, leaving other staged files untouched. |
| `crates/rebyte/src/runtime/git/mod.rs` | 105 | `fn` | `push_head` | `pub` | Pushes `HEAD` to `origin`, returning the raw `git push` process exit code. |
| `crates/rebyte/src/runtime/quota_outage/mod.rs` | 14 | `fn` | `paused_pools_map` | `private` |  |
| `crates/rebyte/src/runtime/quota_outage/mod.rs` | 18 | `fn` | `failure_counts_map` | `private` |  |
| `crates/rebyte/src/runtime/quota_outage/mod.rs` | 23 | `fn` | `record_failure` | `pub` | Increments the consecutive-failure count for `quota_group` and returns the new total. |
| `crates/rebyte/src/runtime/quota_outage/mod.rs` | 33 | `fn` | `clear_failures` | `pub` | Resets the consecutive-failure count of one quota group, or of all when `None`. |
| `crates/rebyte/src/runtime/quota_outage/mod.rs` | 46 | `fn` | `failure_count` | `pub` | Consecutive failed calls recorded for `quota_group`. |
| `crates/rebyte/src/runtime/quota_outage/mod.rs` | 57 | `fn` | `trip_caller_pool_outage` | `pub` | Records a quota-group outage (the profile's `outage_after_failures` consecutive failures), halting |
| `crates/rebyte/src/runtime/quota_outage/mod.rs` | 69 | `fn` | `pool_outage_reason` | `pub` | Returns the outage reason if `pool` is currently paused, else `None`. |
| `crates/rebyte/src/runtime/quota_outage/mod.rs` | 81 | `fn` | `clear_caller_pool_outage` | `pub` | Clears one paused quota group (or all when `pool` is `None`), called by `rebyte pools clear`. |
| `crates/rebyte/src/runtime/quota_outage/mod.rs` | 95 | `fn` | `list_caller_pool_outages` | `pub` | Lists all currently paused quota groups (`(group, reason)`), sorted by name. |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 9 | `struct` | `WaitHandle` | `pub(super)` | Per-waiter baton wakeup handle allocated only when a caller enters the contended wait queue. |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 15 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 22 | `fn` | `notify` | `pub(super)` |  |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 30 | `fn` | `wait_timeout` | `pub(super)` | Waits up to `timeout` for a baton wakeup, consuming any pending notification. |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 45 | `struct` | `QueuedWaiter` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 52 | `struct` | `FairPool` | `pub(super)` | Round-robin fair permit pool across worktree sessions. |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 60 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 70 | `fn` | `has_no_waiters` | `pub(super)` | Returns `true` when zero callers are queued so an uncontended acquisition can skip allocation. |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 75 | `fn` | `take_uncontended` | `pub(super)` | Claims `slots` directly on the uncontended fast path without touching the wait queues. |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 79 | `fn` | `enqueue` | `pub(super)` |  |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 91 | `fn` | `remove_ticket` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 102 | `fn` | `cancel_ticket` | `pub(super)` | Removes a cancelled waiter and wakes the new round-robin head waiter. |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 107 | `fn` | `is_front` | `pub(super)` |  |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 118 | `fn` | `grant_front` | `pub(super)` | Pops `ticket` from the head of `worktree`'s queue and rotates `worktree` to the back |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 138 | `fn` | `release` | `pub(super)` |  |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 143 | `fn` | `wake_front` | `pub(super)` | Wakes only the exact round-robin head waiter, if any. |
| `crates/rebyte/src/runtime/slot_scheduler/fair_queue.rs` | 152 | `fn` | `wake_all` | `pub(super)` | Wakes every queued waiter in this pool (e.g., on `--now` stop or pause). |
| `crates/rebyte/src/runtime/slot_scheduler/global.rs` | 12 | `fn` | `slot` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/global.rs` | 17 | `fn` | `install_global` | `pub` | Installs the headless `rebyte daemon`'s global scheduler for all in-process engine calls. |
| `crates/rebyte/src/runtime/slot_scheduler/global.rs` | 23 | `fn` | `global` | `pub` | Returns the active global [`Scheduler`] (initializing a default instance for |
| `crates/rebyte/src/runtime/slot_scheduler/global.rs` | 36 | `fn` | `acquire_compile` | `pub` | Acquires `1..=requested` compile permit(s) for the current worktree context. |
| `crates/rebyte/src/runtime/slot_scheduler/global.rs` | 46 | `fn` | `acquire_emu` | `pub` | Acquires an emulator permit for the current worktree context. |
| `crates/rebyte/src/runtime/slot_scheduler/global.rs` | 52 | `fn` | `acquire_unicorn_fallback` | `pub` | Acquires an inner Unicorn fallback permit so bursts of unsupported opcodes stay RSS-bounded. |
| `crates/rebyte/src/runtime/slot_scheduler/global.rs` | 58 | `fn` | `update_emu_progress` | `pub` | Updates live seed progress for the active emulation slot at `address`. |
| `crates/rebyte/src/runtime/slot_scheduler/global.rs` | 63 | `fn` | `run_on_emulation_threads` | `pub` | Runs `f` on the global scheduler's shared emulation thread pool. |
| `crates/rebyte/src/runtime/slot_scheduler/global.rs` | 68 | `fn` | `record_agent_activity` | `pub` | Registers an active agent stage record in the global scheduler. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 49 | `fn` | `emulation_thread_count` | `pub` | Shared Rayon emulation thread count: `REBYTE_EMU_THREADS` override or `(cpus * 3 / 4).clamp(4, 24)` |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 61 | `struct` | `MemorySample` | `pub` | Raw Linux memory and PSI sample. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 71 | `enum` | `PressureLevel` | `pub` | Hysteresis-guarded pressure tier controlling scheduler slot admission. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 80 | `struct` | `MemoryGate` | `pub` | Stateful hysteresis admission evaluator fed by [`sample_system_memory`]. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 87 | `fn` | `new` | `pub` | Creates a new memory gate starting at [`PressureLevel::Normal`]. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 92 | `fn` | `level` | `pub` | Returns the current [`PressureLevel`]. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 97 | `fn` | `last_sample` | `pub` | Returns the most recent [`MemorySample`]. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 102 | `fn` | `is_backed_off` | `pub` | Returns `true` when memory pressure has backed off slot admission. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 107 | `fn` | `update` | `pub` | Updates the hysteresis state from a fresh sample and returns the new [`PressureLevel`]. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 154 | `fn` | `refresh_from_os` | `pub` | Refreshes from the OS (`/proc/meminfo` + `/proc/pressure/memory` on Linux). |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 162 | `fn` | `effective_slots` | `pub` | Effective slot cap under the current pressure level: |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 173 | `struct` | `MemorySampler` | `pub(super)` | Coordinates non-blocking single-flight `/proc` sampling outside the scheduler mutex. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 180 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 185 | `fn` | `try_begin_sample` | `pub(super)` | Claims the right to read `/proc` outside the scheduler lock when `ttl` has elapsed. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 198 | `fn` | `abort_sample` | `pub(super)` | Clears the in-flight sampling flag if sampling unwound before [`Self::finish_sample`]. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 204 | `fn` | `finish_sample` | `pub(super)` | Applies a fresh OS sample, resets the in-flight sampling flag, and reports whether |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 222 | `fn` | `effective_slots` | `pub(super)` |  |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 230 | `fn` | `last_sample` | `pub(super)` |  |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 234 | `fn` | `is_backed_off` | `pub(super)` |  |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 240 | `fn` | `parse_meminfo_available_mb` | `pub` | Parses `MemAvailable:` (in kB) from `/proc/meminfo` text into MiB. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 251 | `fn` | `parse_psi_memory` | `pub` | Parses `some avg10=...` and `full avg10=...` from `/proc/pressure/memory` text. |
| `crates/rebyte/src/runtime/slot_scheduler/memory_gate.rs` | 276 | `fn` | `sample_system_memory` | `pub` | Reads current system memory and PSI pressure on Linux (safe no-op on other platforms). |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 42 | `struct` | `SchedulerInner` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 52 | `struct` | `SamplingGuard` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 58 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 71 | `struct` | `Scheduler` | `pub` | Global scheduler shared across every worktree session inside `rebyte daemon`. |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 84 | `fn` | `new` | `pub` | Creates a scheduler with the given compile slot, emulator slot, and emulation thread caps. |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 102 | `fn` | `new_with_memory_gate` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 137 | `fn` | `with_default_limits` | `pub` | Creates the default scheduler configured with the default compile and emulation slot limits. |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 142 | `fn` | `with_compile_slots` | `pub` | Creates a scheduler with an optional explicit `--compile-jobs` slot override. |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 153 | `fn` | `set_change_hook` | `pub` | Registers a lightweight callback fired whenever live telemetry or slot usage changes. |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 160 | `fn` | `notify_change` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 172 | `fn` | `wake_all` | `pub` | Wakes all waiting permit acquisitions (e.g., when a job is cancelled with `--now`). |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 180 | `fn` | `max_compile_slots` | `pub` | Returns the configured maximum compile slots. |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 185 | `fn` | `max_emu_slots` | `pub` | Returns the configured maximum emulator slots. |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 189 | `fn` | `refresh_memory_if_stale` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 225 | `fn` | `acquire_pool_slots` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 293 | `fn` | `acquire_compile` | `pub` | Acquires `1..=requested` compile slots fairly across worktrees, respecting |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 337 | `fn` | `acquire_emu` | `pub` | Acquires one global emulator slot fairly across worktrees with memory/PSI admission. |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 378 | `fn` | `acquire_unicorn_fallback` | `pub` | Acquires one inner Unicorn fallback slot (bounded to [`MAX_UNICORN_SLOTS`]). |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 410 | `fn` | `update_emu_progress` | `pub` | Updates live seed progress for an active emulation slot in memory (replaces `emu-status/`). |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 429 | `fn` | `record_agent_activity` | `pub` | Registers an active ladder / L3 unit stage in memory for `status_event.agents`. |
| `crates/rebyte/src/runtime/slot_scheduler/mod.rs` | 463 | `fn` | `run_on_emulation_threads` | `pub` | Executes `f` on the single shared Rayon emulation thread pool, bridging via a scoped |
| `crates/rebyte/src/runtime/slot_scheduler/model_slots.rs` | 13 | `struct` | `Slots` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/model_slots.rs` | 18 | `fn` | `slots` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/model_slots.rs` | 25 | `struct` | `ModelCallPermit` | `pub` | One model call's slot in its quota group; dropping it frees the slot. |
| `crates/rebyte/src/runtime/slot_scheduler/model_slots.rs` | 30 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/model_slots.rs` | 49 | `fn` | `acquire_model_call` | `pub` | Takes a call slot of `group`, waiting while `cap` calls of the group are in flight (`None` |
| `crates/rebyte/src/runtime/slot_scheduler/model_slots.rs` | 87 | `fn` | `model_calls_in_flight` | `pub` | Model calls of `group` in flight now. |
| `crates/rebyte/src/runtime/slot_scheduler/permits.rs` | 10 | `struct` | `CompilePermit` | `pub` | Held global compile slot(s); releases automatically on drop. |
| `crates/rebyte/src/runtime/slot_scheduler/permits.rs` | 18 | `fn` | `slots` | `pub` | Returns the number of compile slots held by this permit. |
| `crates/rebyte/src/runtime/slot_scheduler/permits.rs` | 24 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/permits.rs` | 39 | `struct` | `EmuPermit` | `pub` | Held global emulator slot; releases automatically on drop. |
| `crates/rebyte/src/runtime/slot_scheduler/permits.rs` | 45 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/permits.rs` | 61 | `struct` | `UnicornFallbackPermit` | `pub` | Held inner Unicorn 2.1.5 fallback slot; bounds concurrent heavy QEMU instances across |
| `crates/rebyte/src/runtime/slot_scheduler/permits.rs` | 66 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/permits.rs` | 78 | `struct` | `AgentActivity` | `pub` | Held live agent activity record; updates stage in memory and removes on drop. |
| `crates/rebyte/src/runtime/slot_scheduler/permits.rs` | 85 | `fn` | `set_stage` | `pub` | Updates the active stage label and try counter for this live agent record. |
| `crates/rebyte/src/runtime/slot_scheduler/permits.rs` | 102 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/runtime/slot_scheduler/snapshot.rs` | 9 | `fn` | `snapshot` | `pub` | Captures a consistent snapshot of scheduler usage, memory/PSI, and live activity. |
| `crates/rebyte/src/runtime/test_support/mod.rs` | 10 | `fn` | `start_log` | `pub(crate)` | Opens `root`'s `rebyte.db`, starting its log with this checkout's key as owner `Sam`. |
| `crates/rebyte/src/runtime/test_support/mod.rs` | 24 | `fn` | `config` | `pub(crate)` | A configuration with `(key, text)` pairs set on top of the defaults. |
| `crates/rebyte/src/runtime/test_support/mod.rs` | 35 | `fn` | `log_config` | `pub(crate)` | Records `(key, text)` pairs as `config.set` operations in `root`'s `rebyte.db`. |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 16 | `enum` | `WorkerOutcome` | `pub` | Result of executing one work item in [`resilient_map`]. |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 27 | `struct` | `BatchLatch` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 33 | `fn` | `new` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 40 | `fn` | `complete_one` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 48 | `fn` | `wait` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 56 | `struct` | `BatchPermit` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 61 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 66 | `struct` | `PoolJob` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 71 | `struct` | `IdleWorker` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 76 | `struct` | `GlobalPool` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 83 | `fn` | `new` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 91 | `fn` | `dispatch` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 127 | `fn` | `worker_loop` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 201 | `fn` | `global_pool` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 206 | `fn` | `run_indices` | `private` |  |
| `crates/rebyte/src/runtime/worker_pool/mod.rs` | 280 | `fn` | `resilient_map` | `pub` | Applies `worker` to each job on a persistent pool of up to `workers` plain OS threads, |
