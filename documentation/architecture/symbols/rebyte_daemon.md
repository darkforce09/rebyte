# Symbols — `rebyte_daemon`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/daemon/job_kinds/mod.rs` | 28 | `struct` | `ExecOutcome` | `pub` | Outcome returned from executing a single job body inside the daemon. |
| `crates/rebyte/src/daemon/job_kinds/mod.rs` | 36 | `fn` | `ok` | `pub` | Constructs a successful or exit-code-bearing job outcome with a human-readable summary. |
| `crates/rebyte/src/daemon/job_kinds/mod.rs` | 45 | `fn` | `err` | `pub` | Constructs a failed job outcome with an error message. |
| `crates/rebyte/src/daemon/job_kinds/mod.rs` | 56 | `fn` | `is_fast_or_readonly_kind` | `pub` | Returns `true` if `kind` + `params` is strictly read-only and safe to run immediately |
| `crates/rebyte/src/daemon/job_kinds/mod.rs` | 71 | `fn` | `execute_job` | `pub` | Dispatches one persistent job inside the active `job_context::with_job` scope. |
| `crates/rebyte/src/daemon/job_kinds/mod.rs` | 83 | `fn` | `execute_inner` | `private` |  |
| `crates/rebyte/src/daemon/job_kinds/param_change.rs` | 11 | `fn` | `changed_params` | `pub` | `params` of a job of `kind` with `jobs` and `ladder` set where given, checked by decoding |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 10 | `struct` | `VerifyParams` | `pub(super)` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 37 | `fn` | `default_verify_jobs` | `private` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 41 | `fn` | `default_max_bytes` | `private` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 46 | `struct` | `LibraryParams` | `pub(super)` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 72 | `fn` | `default_lib_min` | `private` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 76 | `fn` | `default_emu_secs` | `private` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 80 | `fn` | `default_emu_max` | `private` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 84 | `fn` | `default_eight` | `private` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 89 | `struct` | `GenerateParams` | `pub(super)` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 101 | `fn` | `default_generate_max` | `private` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 106 | `struct` | `SplitParams` | `pub(super)` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 113 | `struct` | `WaiveParams` | `pub(super)` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 134 | `struct` | `ClaimParams` | `pub(super)` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 153 | `struct` | `EmbedBackfillParams` | `pub(super)` |  |
| `crates/rebyte/src/daemon/job_kinds/params.rs` | 165 | `struct` | `WorktreeRemoveParams` | `pub(super)` |  |
| `crates/rebyte/src/daemon/job_kinds/test_hold.rs` | 17 | `struct` | `TestHoldParams` | `private` |  |
| `crates/rebyte/src/daemon/job_kinds/test_hold.rs` | 32 | `fn` | `default_hold_steps` | `private` |  |
| `crates/rebyte/src/daemon/job_kinds/test_hold.rs` | 36 | `fn` | `default_hold_ms` | `private` |  |
| `crates/rebyte/src/daemon/job_kinds/test_hold.rs` | 42 | `fn` | `run_test_hold` | `pub(super)` | Runs the deterministic test-only hold job used to verify pause/resume/cancel, child-group |
| `crates/rebyte/src/daemon/jobs/control.rs` | 16 | `fn` | `apply_control` | `pub` | Applies 3-scope (`Job`, `Worktree`, `All`) x 2-speed (`Graceful`, `Now`) job control. |
| `crates/rebyte/src/daemon/jobs/control.rs` | 134 | `fn` | `resume_job` | `pub` | Resumes paused job `id` after setting its worker count and ladder where given. |
| `crates/rebyte/src/daemon/jobs/control.rs` | 173 | `fn` | `apply_stop_to_queued_or_running` | `private` |  |
| `crates/rebyte/src/daemon/jobs/control.rs` | 268 | `fn` | `begin_shutdown` | `pub` | Marks the manager as shutting down, stops launching/running workers, and transitions all |
| `crates/rebyte/src/daemon/jobs/crash_recovery.rs` | 15 | `fn` | `reconcile_on_startup` | `pub` | Runs startup crash reconciliation before accepting IPC clients: |
| `crates/rebyte/src/daemon/jobs/dispatch.rs` | 15 | `fn` | `run_dispatcher` | `pub` | Background Tokio loop dispatching queued jobs fairly across worktree sessions. |
| `crates/rebyte/src/daemon/jobs/dispatch.rs` | 45 | `fn` | `dispatch_ready_jobs` | `pub(super)` |  |
| `crates/rebyte/src/daemon/jobs/git_head.rs` | 7 | `fn` | `read_git_head_summary` | `pub` | Resolves `(branch, commit_sha)` from `checkout/.git`, returning empty strings if unavailable. |
| `crates/rebyte/src/daemon/jobs/git_head.rs` | 32 | `fn` | `resolve_git_dir` | `private` |  |
| `crates/rebyte/src/daemon/jobs/git_head.rs` | 52 | `fn` | `resolve_common_dir` | `private` |  |
| `crates/rebyte/src/daemon/jobs/git_head.rs` | 65 | `fn` | `resolve_ref_sha` | `private` |  |
| `crates/rebyte/src/daemon/jobs/git_head.rs` | 90 | `fn` | `read_loose_ref` | `private` |  |
| `crates/rebyte/src/daemon/jobs/git_head.rs` | 102 | `fn` | `normalize_container_mount_path` | `pub(super)` | Normalizes cross-container Linux mount aliases (`/run/host/`, `/var/home/` <-> `/home/`, |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 35 | `enum` | `JobPhase` | `pub(super)` | Explicit lifecycle phase for an in-memory tracked job inside [`JobStateTable`]. |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 48 | `fn` | `is_worker_active` | `pub(super)` | Returns `true` when this job currently holds a launching or running worker slot. |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 54 | `struct` | `InFlightJob` | `pub(super)` | Active in-memory tracking for a job currently queued, launching, or executing. |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 62 | `struct` | `JobStateTable` | `pub(super)` |  |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 70 | `enum` | `RoDbState` | `private` |  |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 78 | `fn` | `escalate_pending_stop` | `pub(super)` | Escalates a pending stop recorded during `JobPhase::Launching` (`Now` over `Graceful`, |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 106 | `fn` | `extra_worktree_for_job` | `pub(super)` | Extracts an auxiliary worktree locked by a job (e.g., `target_worktree` for `worktree_remove`). |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 119 | `struct` | `JobManager` | `pub` | Manages persistent `jobs`, fair session dispatch, streaming channels, and 3x2 controls. |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 135 | `fn` | `new` | `pub` | Creates a new job manager bound to the main checkout, database paths/writer, scheduler, |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 163 | `fn` | `app_pid` | `pub` | Returns the OS process ID of the running daemon. |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 168 | `fn` | `scheduler` | `pub` | Returns the shared process-wide resource scheduler. |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 173 | `fn` | `writer` | `pub` | Returns the SQLite writer handle used for persistent job and worktree updates. |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 179 | `fn` | `close_ro_db` | `pub` | Drops the lazily opened read-only SQLite connection and blocks further RO opens so |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 185 | `fn` | `has_running_workers` | `pub` | Returns `true` if any worker thread is currently launching or running in memory. |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 194 | `fn` | `is_shutting_down` | `pub` | Returns `true` once daemon shutdown has been initiated. |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 201 | `fn` | `try_begin_idle_shutdown` | `pub` | Atomically verifies that the daemon has zero queued/launching/running jobs and, if idle, |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 229 | `fn` | `notify_status` | `pub(super)` |  |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 234 | `fn` | `read_db` | `pub(super)` |  |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 254 | `fn` | `remove_in_flight` | `pub(super)` |  |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 259 | `fn` | `remove_launching_reservation` | `pub(super)` |  |
| `crates/rebyte/src/daemon/jobs/mod.rs` | 269 | `fn` | `emit_and_remove_in_flight` | `pub(super)` |  |
| `crates/rebyte/src/daemon/jobs/queue.rs` | 20 | `fn` | `submit_job` | `pub` | Enqueues a new persistent job (`state = 'queued'`) and returns `(job_id, rx)` for |
| `crates/rebyte/src/daemon/jobs/queue.rs` | 122 | `fn` | `job_counts` | `pub` | Counts `(running, queued, paused)` jobs currently in `rebyte.db` via read-only `idx_jobs_active`. |
| `crates/rebyte/src/daemon/jobs/queue.rs` | 130 | `fn` | `is_idle` | `pub` | Returns `true` if zero `running` and zero `queued` jobs exist (`paused` does not block idle). |
| `crates/rebyte/src/daemon/jobs/queue.rs` | 136 | `fn` | `job_summaries` | `pub` | Builds bounded job summaries for `status_event` broadcasts (all active + up to 20 recent terminal). |
| `crates/rebyte/src/daemon/jobs/sessions.rs` | 15 | `fn` | `register_session` | `pub` | Registers a worktree session in `rebyte.db` after validating checkout resolution. |
| `crates/rebyte/src/daemon/jobs/sessions.rs` | 35 | `fn` | `list_sessions` | `pub` | Lists known session worktree names from `rebyte.db` via the read-only connection. |
| `crates/rebyte/src/daemon/jobs/worker.rs` | 33 | `fn` | `send_in_step` | `private` | Sends one event to a job's receivers without overrunning them. |
| `crates/rebyte/src/daemon/jobs/worker.rs` | 55 | `fn` | `panic_payload_message` | `private` |  |
| `crates/rebyte/src/daemon/jobs/worker.rs` | 67 | `struct` | `WorkerCleanupGuard` | `private` | RAII safety net guaranteeing that an unexpected unwind inside the worker thread still records |
| `crates/rebyte/src/daemon/jobs/worker.rs` | 76 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/daemon/jobs/worker.rs` | 118 | `fn` | `record_build_id` | `private` | Stores the SHA-256 of this daemon's binary on job `job_id`, so its calls map to the |
| `crates/rebyte/src/daemon/jobs/worker.rs` | 127 | `fn` | `spawn_job_worker` | `pub(super)` |  |
| `crates/rebyte/src/daemon/server/client_session.rs` | 16 | `fn` | `handle_client` | `pub(super)` | Serves one connected IPC client from the initial `hello` handshake until disconnect or shutdown. |
| `crates/rebyte/src/daemon/server/client_session.rs` | 373 | `fn` | `handle_build_id_mismatch` | `private` |  |
| `crates/rebyte/src/daemon/server/client_session.rs` | 422 | `fn` | `send_pong` | `private` |  |
| `crates/rebyte/src/daemon/server/client_session.rs` | 438 | `fn` | `send_control_reply` | `private` |  |
| `crates/rebyte/src/daemon/server/client_session.rs` | 461 | `fn` | `cancel_attached_job_graceful` | `private` |  |
| `crates/rebyte/src/daemon/server/client_session.rs` | 474 | `fn` | `pool_list` | `private` | The paused quota groups after clearing `clear` (its pause and its failure count). |
| `crates/rebyte/src/daemon/server/mod.rs` | 25 | `struct` | `DaemonOptions` | `pub` | Configuration for running the headless background daemon. |
| `crates/rebyte/src/daemon/server/mod.rs` | 35 | `struct` | `ServerState` | `pub(super)` | Shared state passed to background server tasks and per-client session handlers. |
| `crates/rebyte/src/daemon/server/mod.rs` | 50 | `fn` | `build_status_event` | `pub(super)` |  |
| `crates/rebyte/src/daemon/server/mod.rs` | 80 | `fn` | `is_idle_async` | `pub(super)` |  |
| `crates/rebyte/src/daemon/server/mod.rs` | 87 | `fn` | `effective_idle_timeout_secs` | `pub(super)` |  |
| `crates/rebyte/src/daemon/server/mod.rs` | 95 | `fn` | `trigger_shutdown` | `pub(super)` |  |
| `crates/rebyte/src/daemon/server/mod.rs` | 102 | `fn` | `wait_for_shutdown` | `pub(super)` |  |
| `crates/rebyte/src/daemon/server/mod.rs` | 111 | `fn` | `run_daemon` | `pub` | Runs the long-lived headless daemon until explicit shutdown, signal, or auto-started idle exit. |
| `crates/rebyte/src/daemon/server/mod.rs` | 200 | `fn` | `serve_loop` | `private` |  |
| `crates/rebyte/src/daemon/server/mod.rs` | 363 | `fn` | `wait_shutdown_signal` | `private` |  |
| `crates/rebyte/src/daemon/server/mod.rs` | 386 | `struct` | `ActiveClientGuard` | `pub(super)` | Decrements the active-client counter when a client session exits. |
| `crates/rebyte/src/daemon/server/mod.rs` | 388 | `fn` | `drop` | `private` |  |
| `crates/rebyte/src/daemon/server/mod.rs` | 394 | `struct` | `SubscriberGuard` | `pub(super)` | Decrements the live-subscriber counter when a `subscribe` stream closes. |
| `crates/rebyte/src/daemon/server/mod.rs` | 396 | `fn` | `drop` | `private` |  |
