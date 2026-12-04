# Symbols — `rebyte_core`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte_core/src/daemon_ipc/client/blocking.rs` | 10 | `fn` | `client_runtime` | `private` |  |
| `crates/rebyte_core/src/daemon_ipc/client/blocking.rs` | 25 | `fn` | `block_on_client` | `pub` | Runs an async client future synchronously on a shared reusable Tokio runtime, safely bridging |
| `crates/rebyte_core/src/daemon_ipc/client/blocking.rs` | 44 | `fn` | `cache_refresh_blocking` | `pub` | Synchronous `cache_refresh` job submission used by the read-only freshness guard. |
| `crates/rebyte_core/src/daemon_ipc/client/connect.rs` | 16 | `fn` | `connect_or_start` | `pub` | Connects to headless `rebyte daemon` (auto-starting it if absent) and completes the `hello` |
| `crates/rebyte_core/src/daemon_ipc/client/connect.rs` | 93 | `fn` | `connect_existing` | `pub` | Connects to an already-running `rebyte daemon` WITHOUT auto-starting it (for `rebyte daemon status` / `stop`). |
| `crates/rebyte_core/src/daemon_ipc/client/mod.rs` | 33 | `struct` | `WelcomeInfo` | `pub` | Metadata returned in `welcome` after a successful `hello` handshake. |
| `crates/rebyte_core/src/daemon_ipc/client/mod.rs` | 41 | `struct` | `AppConnection` | `pub` | Active authenticated connection to headless `rebyte daemon`. |
| `crates/rebyte_core/src/daemon_ipc/client/mod.rs` | 49 | `struct` | `JobOutcome` | `pub` | Final outcome returned from [`submit_job_streaming`]. |
| `crates/rebyte_core/src/daemon_ipc/client/requests.rs` | 19 | `fn` | `submit_job_streaming` | `pub` | Submits a job to `rebyte daemon` and streams output/progress until completion (handling two-stage |
| `crates/rebyte_core/src/daemon_ipc/client/requests.rs` | 143 | `fn` | `send_control` | `pub` | Sends a 3-scope x 2-speed `control` request (`cancel`, `pause`, `resume`). |
| `crates/rebyte_core/src/daemon_ipc/client/requests.rs` | 171 | `fn` | `subscribe` | `pub` | Connects and subscribes to live `status_event` updates (`rebyte ui` and `rebyte watch`). |
| `crates/rebyte_core/src/daemon_ipc/client/requests.rs` | 206 | `fn` | `resume_job` | `pub` | Resumes paused job `job_id`, first setting its worker count and ladder where given. |
| `crates/rebyte_core/src/daemon_ipc/client/requests.rs` | 234 | `fn` | `pools` | `pub` | Paused quota groups of a running daemon after clearing `clear`, or `None` when no daemon |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 26 | `fn` | `resolve_app_exe` | `private` | Resolves the `rebyte` executable to spawn when auto-starting `rebyte daemon`. |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 34 | `fn` | `open_app_log_handles` | `private` |  |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 54 | `fn` | `spawn_direct` | `private` |  |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 68 | `fn` | `spawn_with_systemd_scope` | `private` |  |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 111 | `fn` | `spawn_with_systemd_scope` | `private` |  |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 130 | `fn` | `shell_launch_script` | `pub(crate)` | PowerShell script that starts `rebyte daemon --auto-started` through the Windows shell. |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 148 | `fn` | `spawn_with_shell_launcher` | `private` | Starts the daemon through the Windows shell so that it holds none of this process's handles. |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 173 | `fn` | `spawn_with_shell_launcher` | `private` |  |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 178 | `fn` | `agent_autostart_warning` | `pub(crate)` | Warning emitted when a short-lived agent shell auto-starts a background daemon. |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 187 | `fn` | `spawn_if_needed` | `private` | Spawns the daemon unless one already holds `daemon.lock`. The flag is `true` when the child |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 217 | `fn` | `reap_in_background` | `private` |  |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 225 | `fn` | `is_connect_retryable` | `pub(super)` |  |
| `crates/rebyte_core/src/daemon_ipc/client/spawn_daemon.rs` | 235 | `fn` | `connect_or_spawn_raw` | `pub(super)` |  |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_files.rs` | 17 | `struct` | `AppLockInfo` | `pub` | Metadata JSON stored inside `<main>/.rebyte/run/daemon.lock` while `rebyte daemon` holds the OS lock. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_files.rs` | 26 | `fn` | `app_sock_path_for` | `pub` | Returns `<main>/.rebyte/run/daemon.sock`. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_files.rs` | 31 | `fn` | `app_lock_path_for` | `pub` | Returns `<main>/.rebyte/run/daemon.lock`. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_files.rs` | 36 | `fn` | `legacy_rebyte_app_lock_path_for` | `pub` | Returns the legacy nested `<main>/.workstation/rebyte/run/daemon.lock` path checked before DB migration. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_files.rs` | 44 | `fn` | `legacy_app_lock_path_for` | `pub` | Returns the legacy flat `<main>/.workstation/daemon.lock` path checked before DB migration. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_files.rs` | 49 | `fn` | `app_start_lock_path_for` | `pub` | Returns `<main>/.rebyte/run/daemon.start.lock`. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_files.rs` | 54 | `fn` | `migrate_lock_path_for` | `pub` | Returns `<main>/.rebyte/run/migrate.lock` used to serialize one-time DB migration. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_files.rs` | 59 | `fn` | `app_log_path_for` | `pub` | Returns `<main>/.rebyte/logs/daemon.log`. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_files.rs` | 65 | `fn` | `app_unit_hash` | `pub` | Stable 16-hex-char identifier derived from the canonical `main_checkout` path |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_files.rs` | 74 | `fn` | `app_pipe_name_for` | `pub` | Windows named pipe path (`\\.\pipe\rebyte-daemon-<sha256_16_of_main_checkout>`). |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_files.rs` | 79 | `fn` | `boot_id` | `pub` | Linux kernel boot UUID (`/proc/sys/kernel/random/boot_id`), or empty on non-Linux hosts. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_files.rs` | 93 | `fn` | `current_exe_build_id` | `pub` | Cached SHA-256 hex digest of the running `rebyte` executable (`build_id` for `hello` handshake). |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_lock.rs` | 12 | `struct` | `AppLockGuard` | `pub` | Exclusive OS advisory lock held by the single running `rebyte daemon` instance (`daemon.lock`). |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_lock.rs` | 20 | `fn` | `try_acquire` | `pub` | Tries to acquire `<main>/.rebyte/run/daemon.lock` exclusively without blocking. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_lock.rs` | 58 | `fn` | `path` | `pub` | Returns the filesystem path to the locked `daemon.lock` file. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_lock.rs` | 64 | `fn` | `drop` | `private` |  |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_lock.rs` | 70 | `fn` | `is_app_lock_held` | `pub` | Returns `true` if another process currently holds an OS advisory lock on `daemon.lock`. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_lock.rs` | 85 | `fn` | `read_app_lock_info` | `pub` | Reads metadata JSON from `daemon.lock` if present and valid. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_lock.rs` | 92 | `struct` | `StartLockGuard` | `pub` | Blocking startup coordination lock (`daemon.start.lock`) held only while spawning/waiting |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_lock.rs` | 98 | `fn` | `acquire` | `pub` | Blocks until `<main>/.rebyte/run/daemon.start.lock` is acquired exclusively. |
| `crates/rebyte_core/src/daemon_ipc/wire/daemon_lock.rs` | 120 | `fn` | `drop` | `private` |  |
| `crates/rebyte_core/src/daemon_ipc/wire/protocol.rs` | 17 | `enum` | `ControlAction` | `pub` | Stop / pause / resume action sent via `control`. |
| `crates/rebyte_core/src/daemon_ipc/wire/protocol.rs` | 26 | `enum` | `ControlScope` | `pub` | Target scope for `control` (`job`, `worktree`, or `all`). |
| `crates/rebyte_core/src/daemon_ipc/wire/protocol.rs` | 35 | `enum` | `ControlSpeed` | `pub` | Cancellation / pause speed (`graceful` finishes current unit/step; `now` kills child groups). |
| `crates/rebyte_core/src/daemon_ipc/wire/protocol.rs` | 42 | `struct` | `SchedulerSnapshot` | `pub` | Global scheduler resource usage and Linux memory/PSI telemetry snapshot. |
| `crates/rebyte_core/src/daemon_ipc/wire/protocol.rs` | 55 | `struct` | `JobSummary` | `pub` | Compact summary of an active or recent job broadcast in `status_event`. |
| `crates/rebyte_core/src/daemon_ipc/wire/protocol.rs` | 69 | `struct` | `LiveCompile` | `pub` | Live compile slot entry broadcast in `status_event` (replaces `compile-status/*.json`). |
| `crates/rebyte_core/src/daemon_ipc/wire/protocol.rs` | 82 | `struct` | `LiveEmu` | `pub` | Live emulator slot entry broadcast in `status_event` (replaces `emu-status/*.json`). |
| `crates/rebyte_core/src/daemon_ipc/wire/protocol.rs` | 94 | `struct` | `LiveAgent` | `pub` | Live ladder / L3 agent activity entry broadcast in `status_event`. |
| `crates/rebyte_core/src/daemon_ipc/wire/protocol.rs` | 107 | `struct` | `PausedPool` | `pub` | Caller quota pool paused in daemon memory after repeated model-call failures. |
| `crates/rebyte_core/src/daemon_ipc/wire/protocol.rs` | 115 | `enum` | `ClientMsg` | `pub` | Messages sent from a client (`rebyte` CLI or `rebyte ui`) to headless `rebyte daemon`. |
| `crates/rebyte_core/src/daemon_ipc/wire/protocol.rs` | 164 | `enum` | `ServerMsg` | `pub` | Messages sent from headless `rebyte daemon` back to connected clients. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 26 | `enum` | `IpcEndpoint` | `pub` | Local endpoint address for one main checkout. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 35 | `fn` | `for_main_checkout` | `pub` | Builds the local IPC endpoint path or pipe name for `main_checkout`. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 47 | `fn` | `display_label` | `pub` | Formats the endpoint as a human-readable socket path or named-pipe string. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 58 | `struct` | `IpcListener` | `pub` | Platform IPC listener owned by headless `rebyte daemon`. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 71 | `fn` | `bind` | `pub` | Binds a local IPC listener at `endpoint`. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 113 | `fn` | `accept` | `pub` | Accepts the next incoming client connection. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 131 | `fn` | `cleanup` | `pub` | Removes the socket path on Unix when shutting down cleanly. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 140 | `enum` | `IpcStream` | `pub` | Connected bidirectional IPC byte stream. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 151 | `fn` | `connect` | `pub` | Connects to an active daemon IPC endpoint. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 179 | `fn` | `split_framed` | `pub` | Splits the stream into boxed line-oriented NDJSON reader and writer halves. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 219 | `struct` | `FrameReader` | `pub` | Buffered NDJSON line reader over any [`IpcStream`]. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 224 | `fn` | `parse_frame` | `private` |  |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 240 | `fn` | `read_msg` | `pub` | Reads and deserializes the next NDJSON frame, returning `Ok(None)` on clean EOF. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 244 | `fn` | `read_msg_bounded` | `private` |  |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 289 | `fn` | `clear_buf` | `private` |  |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 319 | `struct` | `FrameWriter` | `pub` | NDJSON line writer over any [`IpcStream`]. |
| `crates/rebyte_core/src/daemon_ipc/wire/transport.rs` | 325 | `fn` | `write_msg` | `pub` | Serializes `msg` as one NDJSON line and flushes it to the stream. |
| `crates/rebyte_core/src/domain/source_hash/mod.rs` | 23 | `fn` | `source_hash` | `pub` | Hash of `source` (relative to `engine_dir`, as stored in a unit row) and the project headers |
| `crates/rebyte_core/src/domain/source_hash/mod.rs` | 28 | `fn` | `hash_with_files` | `pub` | [`source_hash`] and the `engine/`-relative paths of the files it read. |
| `crates/rebyte_core/src/domain/source_hash/mod.rs` | 69 | `struct` | `Include` | `private` | An `#include` target and whether it was quoted. |
| `crates/rebyte_core/src/domain/source_hash/mod.rs` | 74 | `fn` | `includes` | `private` |  |
| `crates/rebyte_core/src/domain/source_hash/mod.rs` | 100 | `fn` | `resolve` | `private` |  |
| `crates/rebyte_core/src/domain/source_hash/mod.rs` | 116 | `fn` | `normalize` | `private` | Removes `.` and `..` components without touching the file system. |
| `crates/rebyte_core/src/domain/source_hash/mod.rs` | 130 | `fn` | `engine_relative` | `private` |  |
| `crates/rebyte_core/src/domain/source_sections/mod.rs` | 4 | `fn` | `parse_cpp_sections` | `pub` | Parses `// ---- 0x<hex>` function sections from a unit `.cpp` source file. |
| `crates/rebyte_core/src/domain/source_sections/mod.rs` | 42 | `fn` | `has_defined_section` | `pub` | Returns `true` if `text` contains a non-empty `// ---- 0x<hex>` section for `addr` |
| `crates/rebyte_core/src/domain/source_sections/mod.rs` | 62 | `fn` | `default_source_has_function` | `pub` | Returns whether a unit's default `.cpp` source (`src/<area>/<stem>.cpp`) defines `addr`. |
| `crates/rebyte_core/src/domain/source_sections/mod.rs` | 76 | `fn` | `parse_section_marker` | `private` | Parses a `// ---- 0x<hex>` section marker line, returning its address. |
| `crates/rebyte_core/src/domain/source_sections/mod.rs` | 83 | `fn` | `strip_leading_section_headers` | `pub` | Strips any leading blank lines and `// ---- 0x<hex>` section banner lines from `code`, |
| `crates/rebyte_core/src/domain/source_sections/mod.rs` | 106 | `fn` | `upsert_cpp_section` | `pub` | Inserts or replaces the `// ---- 0x<addr>` section in `source` with `code`. |
| `crates/rebyte_core/src/domain/units/areas.rs` | 13 | `fn` | `library_areas` | `pub` | Returns sorted Track L third-party library area names from the active checkout's the project configuration. |
| `crates/rebyte_core/src/domain/units/areas.rs` | 18 | `fn` | `library_areas_for` | `pub` | Returns sorted Track L third-party library area names from `root`'s project configuration. |
| `crates/rebyte_core/src/domain/units/areas.rs` | 23 | `fn` | `deferred_areas` | `pub` | Returns explicitly deferred area names from the active checkout's the project configuration. |
| `crates/rebyte_core/src/domain/units/areas.rs` | 28 | `fn` | `deferred_areas_for` | `pub` | Returns explicitly deferred area names from `root`'s project configuration. |
| `crates/rebyte_core/src/domain/units/areas.rs` | 33 | `fn` | `skip_sweep_areas` | `pub` | Returns the set of library and deferred areas skipped by engine sweeps (active checkout). |
| `crates/rebyte_core/src/domain/units/areas.rs` | 38 | `fn` | `skip_sweep_areas_for` | `pub` | Returns the set of library and deferred areas skipped by engine sweeps for `root`. |
| `crates/rebyte_core/src/domain/units/areas.rs` | 43 | `fn` | `areas` | `pub` | Sorted list of all areas for the active worktree from freshness-checked `rebyte.db`. |
| `crates/rebyte_core/src/domain/units/areas.rs` | 51 | `fn` | `blocked_areas_from_claims` | `pub` | Filters `claims` (`rebyte.db` `claims`) to areas deferred or held at |
| `crates/rebyte_core/src/domain/units/areas.rs` | 74 | `fn` | `blocked_areas` | `pub` | Areas deferred or claimed at area level by someone other than `owner`, read from `rebyte.db`. |
| `crates/rebyte_core/src/domain/units/areas.rs` | 90 | `fn` | `engine_areas` | `pub` | Returns active engine areas from `rebyte.db`, excluding skipped and blocked areas. |
| `crates/rebyte_core/src/domain/units/areas.rs` | 109 | `fn` | `engine_areas_filtered` | `pub` | Filters `all` areas to exclude `skip` and `blocked`. |
| `crates/rebyte_core/src/domain/units/load.rs` | 11 | `fn` | `units` | `pub` | Loads all units (or one `area`) for the active worktree from freshness-checked `rebyte.db`. |
| `crates/rebyte_core/src/domain/units/load.rs` | 19 | `fn` | `load_unit` | `pub` | Loads one unit by `(area, stem)` from freshness-checked `rebyte.db`. |
| `crates/rebyte_core/src/domain/units/load.rs` | 30 | `fn` | `find` | `pub` | Loads units by area name, `all-engine` alias, class name, or file stem (from freshness-checked `rebyte.db`). |
| `crates/rebyte_core/src/domain/units/load.rs` | 49 | `fn` | `save_unit` | `pub` | Writes `unit` into the checkout's cached rows via `ctx` and marks it `dirty_export = 1`, |
| `crates/rebyte_core/src/domain/units/load.rs` | 56 | `fn` | `save_unit_in_db` | `pub` | Persists `unit` into an explicit `Database` handle (test seam and batched writers). |
| `crates/rebyte_core/src/domain/units/model.rs` | 14 | `struct` | `UnitFunction` | `pub` | One function entry inside a unit file. |
| `crates/rebyte_core/src/domain/units/model.rs` | 25 | `fn` | `default` | `private` |  |
| `crates/rebyte_core/src/domain/units/model.rs` | 40 | `fn` | `new` | `pub` | Constructs a new function entry with empty source, symbol, flags, and waiver. |
| `crates/rebyte_core/src/domain/units/model.rs` | 50 | `fn` | `to_storage_row` | `pub` | Converts this entry into a typed storage [`FunctionRow`], sorting and deduplicating waivers. |
| `crates/rebyte_core/src/domain/units/model.rs` | 67 | `fn` | `from_storage_row` | `pub` | Converts a typed storage [`FunctionRow`] into a [`UnitFunction`]. |
| `crates/rebyte_core/src/domain/units/model.rs` | 83 | `struct` | `UnitFile` | `pub` | One unit: a class of the game, or a group of neighbouring free functions. `stem` names its |
| `crates/rebyte_core/src/domain/units/model.rs` | 92 | `fn` | `free` | `pub` | Returns `true` if this unit holds unowned functions (`free_<address>`). |
| `crates/rebyte_core/src/domain/units/model.rs` | 97 | `fn` | `sort_rows` | `pub` | Sorts `rows` in ascending order by function virtual address. |
| `crates/rebyte_core/src/domain/units/model.rs` | 102 | `fn` | `row` | `pub` | Finds an immutable function entry by address via binary search over address-sorted rows. |
| `crates/rebyte_core/src/domain/units/model.rs` | 110 | `fn` | `row_mut` | `pub` | Finds a mutable function entry by address via binary search over address-sorted rows. |
| `crates/rebyte_core/src/domain/units/model.rs` | 118 | `fn` | `to_unit_doc` | `pub` | Converts this unit into a sorted storage [`UnitDoc`]. |
| `crates/rebyte_core/src/domain/units/model.rs` | 131 | `fn` | `source_path` | `pub` | Returns the `.cpp` source path for this unit rooted at `root`. |
| `crates/rebyte_core/src/domain/units/model.rs` | 138 | `fn` | `header_path` | `pub` | Returns the `.h` header path for this unit rooted at `root`. |
| `crates/rebyte_core/src/domain/units/model.rs` | 146 | `fn` | `from_unit_doc` | `pub` | Converts a storage [`UnitDoc`] into an address-sorted [`UnitFile`]. |
| `crates/rebyte_core/src/error.rs` | 7 | `enum` | `Error` | `pub` | Unified error type for shared workspace, unit-file, daemon-IPC, and UI-data operations. |
| `crates/rebyte_core/src/resources/config/env.rs` | 7 | `struct` | `EnvConfig` | `pub` | Typed snapshot of all supported environment variables read across the workspace. |
| `crates/rebyte_core/src/resources/config/env.rs` | 65 | `fn` | `non_empty_trimmed` | `private` |  |
| `crates/rebyte_core/src/resources/config/env.rs` | 72 | `fn` | `non_empty` | `private` |  |
| `crates/rebyte_core/src/resources/config/env.rs` | 76 | `fn` | `non_empty_path` | `private` |  |
| `crates/rebyte_core/src/resources/config/env.rs` | 82 | `fn` | `presence_flag` | `private` |  |
| `crates/rebyte_core/src/resources/config/env.rs` | 86 | `fn` | `truthy_flag` | `private` |  |
| `crates/rebyte_core/src/resources/config/env.rs` | 94 | `fn` | `from_env` | `pub` | Reads all supported process environment variables once into a typed snapshot. |
| `crates/rebyte_core/src/resources/config/env.rs` | 138 | `fn` | `env` | `pub` | Convenience shortcut returning a fresh [`EnvConfig::from_env`] snapshot. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 31 | `struct` | `LegacyPaths` | `pub(super)` | Parsed contents of legacy `.workstation/paths.json`. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 36 | `fn` | `warn_once` | `private` |  |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 49 | `fn` | `sibling_workstation_for` | `pub(super)` | Derives the sibling `.workstation/` path for a `.rebyte/` directory (if `rebyte_dir` is named `.rebyte`). |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 60 | `fn` | `legacy_nested_config_file` | `pub(super)` | Returns the legacy nested `.workstation/rebyte/config/config.json` path inside `workstation`. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 68 | `fn` | `legacy_nested_pipeline_file` | `pub` | Returns the legacy nested `.workstation/rebyte/config/pipeline.json` path inside `workstation`. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 76 | `fn` | `legacy_nested_config_dir` | `pub` | Returns the legacy nested `.workstation/rebyte/config` directory inside `workstation`. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 81 | `fn` | `legacy_config_file` | `pub(super)` | Returns the legacy flat `.workstation/config.json` path inside `workstation`. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 86 | `fn` | `legacy_paths_file` | `pub(super)` | Returns the legacy `.workstation/paths.json` path inside `workstation`. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 91 | `fn` | `legacy_gemini_key_file` | `pub(super)` | Returns the legacy `.workstation/gemini_api_key.txt` path inside `workstation`. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 96 | `fn` | `warn_legacy_used` | `pub(super)` | Emits a one-time stderr note when a legacy config file actually supplied a fallback field. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 101 | `fn` | `read_legacy_nested_config` | `pub(super)` | Reads legacy nested `.workstation/rebyte/config/config.json` when present. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 118 | `fn` | `read_legacy_config` | `pub(super)` | Reads legacy flat `.workstation/config.json` when present. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 135 | `fn` | `read_legacy_paths` | `pub(super)` | Reads legacy `.workstation/paths.json` when present. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 166 | `fn` | `read_legacy_owner` | `pub(super)` | Reads legacy `.workstation/owner.txt` when present and non-empty. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 181 | `fn` | `read_legacy_gemini_key_text` | `pub(super)` | Reads legacy `.workstation/gemini_api_key.txt` raw text when present. |
| `crates/rebyte_core/src/resources/config/legacy.rs` | 196 | `fn` | `read_legacy_gemini_quota_json` | `pub` | Reads legacy `.workstation/work/gemini-quota.json` (or `.workstation/rebyte/work/gemini-quota.json`) |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 20 | `fn` | `pipeline_config_path_for` | `pub` | Returns `<main>/.rebyte/config/pipeline.json` for `repo_root`. |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 25 | `fn` | `load_pipeline` | `pub` | Loads the machine-local ladders of `repo_root`; `None` when the file does not exist. |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 38 | `fn` | `save_pipeline` | `pub` | Writes the machine-local ladders of `repo_root` as pretty JSON. |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 59 | `struct` | `PipelineConfig` | `pub` | Named ladders and the one a job uses when none is named. |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 69 | `struct` | `LadderSpec` | `pub` | Stages a function climbs through: pattern stage, class header, model steps, agent, checks. |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 82 | `fn` | `default_pseudoc_source` | `private` |  |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 86 | `fn` | `default_true` | `private` |  |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 93 | `struct` | `ContextSpec` | `pub` | Pluggable prompt context provider selection carried on a [`LadderSpec`]. |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 132 | `fn` | `default` | `private` |  |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 153 | `fn` | `t3_large_fn` | `pub` | Named Tier 3.1 large-function (`1 KB–40 KB`) context profile enabling region skeleton |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 168 | `struct` | `PatternStageSpec` | `pub` | Deterministic pattern stage that runs before any model call. |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 176 | `struct` | `HeaderStageSpec` | `pub` | Model and tries of the class-header writing stage. |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 185 | `struct` | `StepSpec` | `pub` | One model step: applies to functions of `min_bytes <= size < max_bytes` and optional |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 207 | `struct` | `AgentStageSpec` | `pub` | Tool-using agent session that takes over when every step failed. |
| `crates/rebyte_core/src/resources/config/pipeline.rs` | 216 | `struct` | `ChecksSpec` | `pub` | Candidate checks that run around every model reply. |
| `crates/rebyte_core/src/resources/config/secrets.rs` | 15 | `struct` | `CachedGeminiKeys` | `private` |  |
| `crates/rebyte_core/src/resources/config/secrets.rs` | 27 | `fn` | `file_stamp` | `private` |  |
| `crates/rebyte_core/src/resources/config/secrets.rs` | 33 | `fn` | `push_raw` | `private` |  |
| `crates/rebyte_core/src/resources/config/secrets.rs` | 45 | `fn` | `parse_key_list` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/config/secrets.rs` | 56 | `fn` | `gemini_api_keys` | `pub` | Discovers Google AI Studio API keys from `GEMINI_API_KEY`, `GOOGLE_API_KEY`, |
| `crates/rebyte_core/src/resources/config/secrets.rs` | 62 | `fn` | `gemini_api_keys_for` | `pub` | Discovers Gemini API keys for an explicit repository `repo_root`. |
| `crates/rebyte_core/src/resources/config/secrets.rs` | 67 | `fn` | `gemini_api_keys_in` | `private` |  |
| `crates/rebyte_core/src/resources/config/secrets.rs` | 119 | `fn` | `gemini_api_keys_from` | `pub` | Discovers and deduplicates Gemini API keys from explicit environment values and an optional key file. |
| `crates/rebyte_core/src/resources/config/secrets.rs` | 143 | `fn` | `muse_api_key` | `pub` | Resolves the Muse contributor Messages API key from `META_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, |
| `crates/rebyte_core/src/resources/config/secrets.rs` | 149 | `fn` | `muse_api_key_for` | `pub` | Resolves the Muse contributor Messages API key for an explicit repository `repo_root`. |
| `crates/rebyte_core/src/resources/config/secrets.rs` | 154 | `fn` | `muse_api_key_in` | `private` |  |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 16 | `fn` | `default_schema_version` | `private` |  |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 22 | `struct` | `WorkstationSecrets` | `pub` | Optional machine-local API credentials stored inside `.rebyte/config/config.json`. |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 31 | `fn` | `is_empty` | `pub` | Returns `true` when no machine-local API keys are stored. |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 45 | `struct` | `ToolchainConfig` | `pub` | Optional machine-local toolchain preferences persisted in `.rebyte/config/config.json` |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 59 | `fn` | `is_empty` | `pub` | Returns `true` when all toolchain settings are unset. |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 66 | `struct` | `WorkstationConfig` | `pub` | Machine-local settings persisted at `<main>/.rebyte/config/config.json`. |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 82 | `fn` | `default` | `private` |  |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 95 | `fn` | `effective_use_pch` | `pub` | Effective PCH toggle (`REBYTE_USE_PCH` env override, else `config.json` `toolchain.use_pch`). |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 106 | `fn` | `effective_no_shadow_tu` | `pub` | Effective shadow-TU disable toggle (`REBYTE_NO_SHADOW_TU` env override, else `config.json` `toolchain.no_shadow_tu`). |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 117 | `fn` | `effective_wine_shards` | `pub` | Effective Wine shard count (`REBYTE_WINE_SHARDS` env override, else `config.json` `toolchain.wine_shards`). |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 128 | `fn` | `workstation_config_path` | `pub` | Returns `<main>/.rebyte/config/config.json` for the active repository root. |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 133 | `fn` | `workstation_config_path_for` | `pub` | Returns `<main>/.rebyte/config/config.json` for `repo_root`. |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 140 | `fn` | `load_workstation` | `pub` | Loads `.rebyte/config/config.json` for `repo_root`, transparently falling back to legacy |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 147 | `fn` | `needs_fallback` | `private` |  |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 161 | `fn` | `merge_fallback` | `private` |  |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 207 | `fn` | `load_workstation_in` | `pub` | Loads `config/config.json` from `rebyte_dir` with non-destructive fallback to a sibling |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 212 | `fn` | `load_workstation_with_legacy` | `private` |  |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 271 | `fn` | `save_workstation` | `pub` | Writes `<main>/.rebyte/config/config.json` for `repo_root`, restricting mode to |
| `crates/rebyte_core/src/resources/config/workstation.rs` | 276 | `fn` | `save_workstation_in` | `pub` | Writes `config/config.json` inside `rebyte_dir`. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 18 | `struct` | `CoreContext` | `pub` | Lightweight runtime resource bundle pairing cached [`Workspace`], [`DbContext`], [`ProjectConfig`], and [`EnvConfig`]. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 27 | `fn` | `discover` | `pub` | Discovers the active [`Workspace`] and binds it to the process-wide [`DbContext`]. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 39 | `fn` | `for_root` | `pub` | Constructs a [`CoreContext`] for an explicit checkout root with the process-wide [`DbContext`]. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 51 | `fn` | `with` | `pub` | Constructs a [`CoreContext`] from an explicit [`Workspace`] and [`DbContext`]. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 62 | `fn` | `workspace` | `pub` | Returns the cached [`Workspace`] handle. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 67 | `fn` | `db` | `pub` | Returns the bound [`DbContext`] handle. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 72 | `fn` | `project` | `pub` | Returns the loaded [`ProjectConfig`] manifest for this checkout. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 77 | `fn` | `env` | `pub` | Returns the captured process [`EnvConfig`] snapshot. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 82 | `fn` | `root` | `pub` | Returns the canonical checkout root directory. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 87 | `fn` | `worktree` | `pub` | Returns the active worktree session name (respecting job context and DB overrides). |
| `crates/rebyte_core/src/resources/context/mod.rs` | 92 | `fn` | `db_path` | `pub` | Returns the active `rebyte.db` path (respecting `--db <PATH>` overrides). |
| `crates/rebyte_core/src/resources/context/mod.rs` | 97 | `fn` | `open_ro_fresh` | `pub` | Runs the freshness guard and returns a read-only `rebyte.db` connection. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 105 | `fn` | `ensure_fresh` | `pub` | Runs the read-only freshness guard for this checkout and returns any import summary. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 110 | `fn` | `write_db` | `pub` | Executes a serialized write closure against this checkout's `rebyte.db` and active worktree. |
| `crates/rebyte_core/src/resources/context/mod.rs` | 119 | `fn` | `open_ghidra_ro` | `pub` | Opens read-only standalone access to this checkout's Ghidra export database. |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 17 | `struct` | `StorageOverrides` | `pub` | CLI global overrides (`--db`, `--export-db`, `--worktree`) applied once at process startup. |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 27 | `struct` | `InstalledWriter` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 33 | `struct` | `DbContextInner` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 42 | `struct` | `DbContext` | `pub` | Cloneable database access handle holding storage overrides, optional sole [`WriterHandle`], |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 50 | `fn` | `global` | `pub` | Returns the process-wide shared [`DbContext`]. |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 63 | `fn` | `new` | `pub` | Creates an isolated [`DbContext`] with explicit [`StorageOverrides`] for ECS injection or tests. |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 74 | `fn` | `install_writer` | `pub` | Installs the sole `rebyte.db` [`WriterHandle`] inside headless `rebyte daemon`. |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 89 | `fn` | `clear_writer` | `pub` | Uninstalls the [`WriterHandle`] on graceful `rebyte daemon` shutdown. |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 99 | `fn` | `writer_for` | `pub` | Returns the installed sole [`WriterHandle`] if `db_path` matches the daemon's `rebyte.db`. |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 129 | `fn` | `init_overrides` | `pub` | Installs CLI storage overrides once (no-op if already initialized). |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 141 | `fn` | `is_standalone` | `pub` | Returns `true` when `--db <PATH>` was passed explicitly (isolated standalone mode). |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 150 | `fn` | `has_export_db_override` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 160 | `fn` | `ipc_freshness_enabled` | `pub` | Returns `true` when read-only freshness imports must route over IPC to headless `rebyte daemon`. |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 170 | `fn` | `db_path_for` | `pub` | Active `rebyte.db` path for `root` (respecting `--db <PATH>` override). |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 182 | `fn` | `export_db_path_for` | `pub` | Active `analysis.db` path for `root` (respecting `--export-db <PATH>` override). |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 200 | `fn` | `ensure_export_db_ready` | `pub` | Migrates legacy `ghidra.db` into `analysis.db` when `--export-db` is not overridden. |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 208 | `fn` | `worktree_for` | `pub` | Active worktree session name for `root` (active job context -> `--worktree` -> git worktree). |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 231 | `fn` | `standalone_lock_for` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 244 | `fn` | `write_db_at` | `pub` | Executes a write closure serially against `db_path` (with sibling `telemetry.db` and |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 259 | `fn` | `write_db` | `pub` | Executes a write closure against the active repository's `state.db` and returns its result. |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 273 | `fn` | `open_ghidra_ro` | `pub` | Opens read-only standalone access to the analysis database with a clear setup hint if absent. |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 285 | `fn` | `record_dirty_units` | `pub` | Records every edited (`dirty_export = 1`) class of the active worktree as operations. |
| `crates/rebyte_core/src/resources/db_access/context.rs` | 295 | `fn` | `canonical_lock_key` | `pub(super)` | Computes a stable canonical key even before `path` (or `.workstation/`) exists on disk, |
| `crates/rebyte_core/src/resources/db_access/freshness.rs` | 13 | `enum` | `QuickRoCheck` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/freshness.rs` | 18 | `fn` | `is_non_empty_file` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/db_access/freshness.rs` | 22 | `fn` | `try_ro_fresh` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/freshness.rs` | 41 | `fn` | `run_worktree_refresh` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/freshness.rs` | 63 | `fn` | `ensure_fresh_at` | `pub` | Read-only freshness guard: refreshes `worktree`'s cached rows from the operation log when |
| `crates/rebyte_core/src/resources/db_access/freshness.rs` | 97 | `fn` | `ensure_fresh` | `pub` | Freshness guard for the active repository root and configured overrides. |
| `crates/rebyte_core/src/resources/db_access/freshness.rs` | 109 | `fn` | `open_ro_fresh_at` | `pub` | Runs the freshness guard and returns a read-only connection to `db_path`, reusing the |
| `crates/rebyte_core/src/resources/db_access/freshness.rs` | 149 | `fn` | `open_ro_fresh` | `pub` | Runs the freshness guard and opens `rebyte.db` strictly read-only alongside its worktree name. |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 34 | `struct` | `RefreshSummary` | `pub` | What a [`refresh`] rewrote. |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 43 | `struct` | `StaleFunction` | `pub` | A function whose checked-out source has no verdict in the log. |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 50 | `fn` | `now_ms` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 57 | `fn` | `unit_key` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 61 | `fn` | `storage_err` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 65 | `fn` | `open_verdict` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 75 | `struct` | `Hasher` | `pub(super)` | Source hashes of a checkout, reusing remembered hashes whose files did not change. |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 86 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 96 | `fn` | `with_tree` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 120 | `fn` | `has_default_function` | `private` | Returns whether default unit source `source` on disk defines `address`, caching file reads. |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 131 | `fn` | `hash` | `pub(super)` | Hash of `source`, `None` when its `.cpp` is missing. With `remember`, a freshly computed |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 164 | `struct` | `Derived` | `pub(super)` | The rows the log gives a checkout. |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 171 | `fn` | `derive` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 302 | `fn` | `sort_claims` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 313 | `fn` | `sort_waivers` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 318 | `fn` | `log_waiver_records` | `pub(super)` | Waivers in the log as `waivers` rows; the date is the signing clock's UTC day. |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 338 | `fn` | `same_rows` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 349 | `fn` | `same_verdict` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 355 | `fn` | `is_current` | `pub` | True when the checkout's cached rows were built from the current log and sources. |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 368 | `fn` | `refresh` | `pub` | Rewrites the checkout's cached rows that differ from the log at its current sources. Classes |
| `crates/rebyte_core/src/resources/db_access/log_cache.rs` | 431 | `fn` | `stale_functions` | `pub` | Functions whose checked-out source has no verdict in the log, for `rebyte status`. |
| `crates/rebyte_core/src/resources/db_access/log_record.rs` | 16 | `fn` | `signer` | `private` | The signing key and a fresh clock for appending this checkout's operations. |
| `crates/rebyte_core/src/resources/db_access/log_record.rs` | 22 | `fn` | `record_dirty_units` | `pub` | Records the edited rows of every dirty class as `unit.create`/`unit.state` operations and |
| `crates/rebyte_core/src/resources/db_access/log_record.rs` | 95 | `fn` | `record_claims` | `pub` | Turns the difference between `wanted` and the log's claims into `claim.add`/`claim.drop` |
| `crates/rebyte_core/src/resources/db_access/log_record.rs` | 155 | `fn` | `record_waivers` | `pub` | Turns the difference between `wanted` and the log's waivers into `waiver.sign`/ |
| `crates/rebyte_core/src/resources/db_access/migrate.rs` | 21 | `struct` | `MigrateLockGuard` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/migrate.rs` | 26 | `fn` | `acquire` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/migrate.rs` | 51 | `fn` | `drop` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/migrate.rs` | 56 | `fn` | `note_once` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/migrate.rs` | 68 | `fn` | `ensure_no_legacy_daemon` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/migrate.rs` | 85 | `fn` | `first_existing_file` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/migrate.rs` | 94 | `fn` | `ensure_rebyte_db_migrated` | `pub` | Non-destructively migrates legacy `rebyte.db` (+ sibling `trace.db` when present) from |
| `crates/rebyte_core/src/resources/db_access/migrate.rs` | 142 | `fn` | `ensure_trace_db_migrated` | `pub` | Ensures legacy `trace.db` rows have been folded into `<main>/.rebyte/db/telemetry.db` via |
| `crates/rebyte_core/src/resources/db_access/migrate.rs` | 151 | `fn` | `ensure_export_db_migrated` | `pub` | Non-destructively migrates legacy `ghidra.db` (`.rebyte/db/ghidra.db`, |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 26 | `fn` | `install_writer` | `pub` | Installs the sole `rebyte.db` [`WriterHandle`] inside headless `rebyte daemon`. |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 31 | `fn` | `clear_writer` | `pub` | Uninstalls the process-wide [`WriterHandle`] on graceful `rebyte daemon` shutdown. |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 36 | `fn` | `writer_for` | `pub` | Returns the installed sole [`WriterHandle`] if `db_path` matches the daemon's `rebyte.db`. |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 41 | `fn` | `init_overrides` | `pub` | Installs CLI storage overrides once at process startup. |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 46 | `fn` | `is_standalone` | `pub` | Returns `true` when `--db <PATH>` was passed explicitly (isolated standalone mode). |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 51 | `fn` | `ipc_freshness_enabled` | `pub` | Returns `true` when read-only freshness imports must route over IPC to headless `rebyte daemon`. |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 56 | `fn` | `db_path_for` | `pub` | Active `rebyte.db` path for `root` (respecting `--db <PATH>` override). |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 61 | `fn` | `export_db_path_for` | `pub` | Active `analysis.db` path for `root` (respecting `--export-db <PATH>` override). |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 67 | `fn` | `ensure_export_db_ready` | `pub` | Ensures legacy `ghidra.db` has been migrated to `analysis.db` (unless `--export-db` is set) |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 72 | `fn` | `worktree_for` | `pub` | Active worktree session name for `root` (active job context -> `--worktree` -> git worktree). |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 77 | `fn` | `unix_now` | `pub` | Current Unix timestamp in seconds. |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 86 | `fn` | `write_db_at` | `pub` | Executes a write closure serially against `db_path`: routes through the sole installed |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 95 | `fn` | `write_db` | `pub` | Executes a write closure against the active repository's `rebyte.db` and returns its result. |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 105 | `fn` | `ensure_fresh_at` | `pub` | Read-only freshness guard: refreshes `worktree`'s cached rows from the operation log when |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 114 | `fn` | `ensure_fresh` | `pub` | Freshness guard for the active repository root and CLI overrides. |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 120 | `fn` | `open_ro_fresh_at` | `pub` | Runs the freshness guard and returns a read-only connection to `db_path`, reusing the |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 129 | `fn` | `open_ro_fresh` | `pub` | Runs the freshness guard, then opens `rebyte.db` strictly read-only. |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 134 | `fn` | `open_ghidra_ro` | `pub` | Opens read-only standalone access to the Ghidra export database with a clear setup hint if absent. |
| `crates/rebyte_core/src/resources/db_access/mod.rs` | 139 | `fn` | `record_dirty_units` | `pub` | Records every edited (`dirty_export = 1`) class of the active worktree as operations. |
| `crates/rebyte_core/src/resources/db_access/source_tree.rs` | 11 | `struct` | `SourceTree` | `pub(super)` | Size and modification time of every file under `engine/`, keyed by `engine/`-relative path. |
| `crates/rebyte_core/src/resources/db_access/source_tree.rs` | 20 | `fn` | `scan` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/db_access/source_tree.rs` | 65 | `fn` | `stamp` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/db_access/source_tree.rs` | 69 | `fn` | `unchanged` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/db_access/source_tree.rs` | 78 | `fn` | `mtime_nanos` | `private` |  |
| `crates/rebyte_core/src/resources/db_access/source_tree.rs` | 86 | `fn` | `hex` | `private` |  |
| `crates/rebyte_core/src/resources/job_context/job_log.rs` | 11 | `enum` | `LogLevel` | `pub` | Severity of a job log line. |
| `crates/rebyte_core/src/resources/job_context/job_log.rs` | 22 | `fn` | `tag` | `pub` | The level's fixed-width tag as written in the file. |
| `crates/rebyte_core/src/resources/job_context/job_log.rs` | 31 | `fn` | `of_line` | `pub` | The level a log line carries, read from its tag after the timestamp. |
| `crates/rebyte_core/src/resources/job_context/job_log.rs` | 40 | `struct` | `JobLog` | `pub` | An open, append-only job log file. |
| `crates/rebyte_core/src/resources/job_context/job_log.rs` | 46 | `fn` | `open` | `pub` | Opens (creating it and its folder) the log file at `path` for appending. |
| `crates/rebyte_core/src/resources/job_context/job_log.rs` | 58 | `fn` | `write` | `pub` | Appends `text`, one timestamped line per line of text; write errors are ignored so a |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 27 | `enum` | `StopMode` | `pub` | Fine-grained stop/pause mode recorded atomically on a running [`JobHandle`]. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 36 | `fn` | `from_u8` | `private` |  |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 47 | `fn` | `is_stopping` | `pub` | Returns `true` if either cancel or pause has been requested. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 52 | `fn` | `is_immediate` | `pub` | Returns `true` if immediate (`--now`) stop or pause was requested. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 57 | `fn` | `is_pause` | `pub` | Returns `true` if a pause (graceful or immediate) was requested. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 64 | `enum` | `JobEvent` | `pub` | Live events emitted from a running job to its attached IPC client(s). |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 76 | `struct` | `JobInner` | `private` |  |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 89 | `struct` | `JobHandle` | `pub` | Shared handle controlling one in-flight job inside `rebyte daemon`. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 95 | `fn` | `new` | `pub` | Creates a new [`JobHandle`] for an executing job and optional IPC event sender. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 117 | `fn` | `set_log_file` | `pub` | Opens the job's log file at `path`; every line the job emits is also appended there. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 126 | `fn` | `write_log` | `pub` | Appends `line` to the job's log file at `level` (no-op without a log file). |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 133 | `fn` | `job_id` | `pub` | Returns the persistent database ID for this job. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 138 | `fn` | `worktree` | `pub` | Returns the canonical worktree session name for this job. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 143 | `fn` | `checkout_root` | `pub` | Returns the checkout root directory bound to this job. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 148 | `fn` | `stop_mode` | `pub` | Reads the current atomic [`StopMode`]. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 153 | `fn` | `is_stop_requested` | `pub` | Returns `true` if stop or pause was requested on this job. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 158 | `fn` | `is_immediate_stop` | `pub` | Returns `true` if immediate (`--now`) stop or pause was requested on this job. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 163 | `fn` | `stop_reason` | `pub` | Returns the recorded reason string for a stop or pause request, if any. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 173 | `fn` | `request_stop` | `pub` | Requests graceful or immediate cancel/pause. Immediate (`Now`) escalates even if a |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 218 | `fn` | `register_child` | `pub` | Registers a child process group leader PID and kills it immediately if `--now` is active. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 238 | `fn` | `unregister_child` | `pub` | Removes a child process group leader PID once it has exited. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 248 | `fn` | `kill_all_children` | `pub` | Terminates every currently tracked child process group in a single batch. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 260 | `fn` | `send_log` | `pub` | Emits a line of log output (`"stdout"` or `"stderr"`) to attached IPC clients and the |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 273 | `fn` | `send_progress` | `pub` | Emits a structured progress update to attached IPC clients. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 286 | `struct` | `JobContext` | `pub` | Inheritable per-thread execution context installed on job worker threads. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 295 | `struct` | `StageSwitches` | `pub` | Pattern-stage and candidate-check switches of a ladder; a switch that is off disables its |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 321 | `fn` | `capture` | `pub` | Captures the calling thread's active execution context so spawned threads can inherit it. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 327 | `fn` | `with_context` | `pub` | Runs `f` with `ctx` installed as the thread-local execution context (restoring the previous |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 341 | `fn` | `with_job` | `pub` | Convenience wrapper installing a single [`JobHandle`] for the duration of `f`. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 353 | `fn` | `with_stage_switches` | `pub` | Runs `f` with `stages` installed on top of the calling thread's context; threads that |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 360 | `fn` | `stage_switches` | `pub` | Stage switches of the active thread; every stage is on outside a ladder run. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 370 | `fn` | `with_current_job` | `pub` | Borrows the active thread's [`JobHandle`] directly without cloning it. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 379 | `fn` | `current_job` | `pub` | Returns the active thread's [`JobHandle`], if running inside a daemon job. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 384 | `fn` | `current_root` | `pub` | Returns the active job's checkout root directory, if inside a daemon job. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 389 | `fn` | `current_worktree` | `pub` | Returns the active job's canonical worktree name, if inside a daemon job. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 394 | `fn` | `current_job_id` | `pub` | Returns the active job's database ID, if inside a daemon job. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 399 | `fn` | `is_stop_requested` | `pub` | Returns `true` if the active job has a pending stop or pause request. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 404 | `fn` | `is_immediate_stop` | `pub` | Returns `true` if the active job has an immediate (`--now`) stop or pause request. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 409 | `fn` | `stop_reason` | `pub` | Returns the active job's stop reason if stopping, else `None`. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 422 | `struct` | `TrackedChildGuard` | `pub` | RAII guard registering a child process group leader PID with the active [`JobHandle`] |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 429 | `fn` | `new` | `pub` | Registers `pid` with the active job context until this guard is dropped. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 439 | `fn` | `drop` | `private` |  |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 447 | `fn` | `emit_stdout` | `pub` | Emits one stdout line to the active job's IPC stream, or prints to process stdout when standalone. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 461 | `fn` | `emit_stderr` | `pub` | Emits one stderr line to the active job's IPC stream, or prints to process stderr when standalone. |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 476 | `fn` | `emit_debug` | `pub` | Writes one debug line (provider internals) to the active job's log file only; outside a |
| `crates/rebyte_core/src/resources/job_context/mod.rs` | 482 | `fn` | `emit_progress` | `pub` | Emits structured progress for the active job (no-op when standalone). |
| `crates/rebyte_core/src/resources/number_text/mod.rs` | 4 | `fn` | `commas` | `pub` | Formats an unsigned integer with ASCII thousands separators (`68012` -> `"68,012"`). |
| `crates/rebyte_core/src/resources/number_text/mod.rs` | 19 | `fn` | `float_repr` | `pub` | Python `repr` of an `f64`: shortest round-trip, `.0` on integral values, |
| `crates/rebyte_core/src/resources/number_text/mod.rs` | 45 | `fn` | `parse_hex` | `pub` | Parses a hexadecimal `u64` with optional whitespace, `0x`/`0X` prefix, |
| `crates/rebyte_core/src/resources/number_text/mod.rs` | 69 | `fn` | `round_even` | `pub` | Round-half-to-even on the exact decimal expansion (`round(x, places)` semantics). |
| `crates/rebyte_core/src/resources/number_text/mod.rs` | 90 | `fn` | `round_even_at_precision` | `private` |  |
| `crates/rebyte_core/src/resources/number_text/mod.rs` | 151 | `fn` | `head` | `pub` | Returns the prefix of `text` containing at most `keep` Unicode scalar values without allocating. |
| `crates/rebyte_core/src/resources/number_text/mod.rs` | 159 | `fn` | `tail` | `pub` | Returns the suffix of `text` containing at most `keep` Unicode scalar values without allocating. |
| `crates/rebyte_core/src/resources/process_group/mod.rs` | 10 | `fn` | `configure_process_group` | `pub` | Places a spawned command in its own process group on Unix so |
| `crates/rebyte_core/src/resources/process_group/mod.rs` | 23 | `fn` | `send_signal_to_group` | `private` |  |
| `crates/rebyte_core/src/resources/process_group/mod.rs` | 37 | `fn` | `kill_pgids` | `pub` | Kills a batch of process groups by leader PID/PGID without requiring ownership of `&mut Child`: |
| `crates/rebyte_core/src/resources/process_group/mod.rs` | 71 | `fn` | `kill_pgid` | `pub` | Kills a single process group by leader PID/PGID without requiring ownership of `&mut Child` |
| `crates/rebyte_core/src/resources/process_group/mod.rs` | 78 | `fn` | `kill_process_group` | `pub` | Kills a spawned process and its entire process group (on Unix via the OS |
| `crates/rebyte_core/src/resources/project/keys.rs` | 12 | `trait` | `ConfigValue` | `private` | A value type a configuration key can hold, with its command-line text form. |
| `crates/rebyte_core/src/resources/project/keys.rs` | 18 | `fn` | `from_text` | `private` |  |
| `crates/rebyte_core/src/resources/project/keys.rs` | 21 | `fn` | `to_text` | `private` |  |
| `crates/rebyte_core/src/resources/project/keys.rs` | 27 | `fn` | `from_text` | `private` |  |
| `crates/rebyte_core/src/resources/project/keys.rs` | 30 | `fn` | `to_text` | `private` |  |
| `crates/rebyte_core/src/resources/project/keys.rs` | 36 | `fn` | `from_text` | `private` |  |
| `crates/rebyte_core/src/resources/project/keys.rs` | 39 | `fn` | `to_text` | `private` |  |
| `crates/rebyte_core/src/resources/project/keys.rs` | 45 | `fn` | `from_text` | `private` |  |
| `crates/rebyte_core/src/resources/project/keys.rs` | 52 | `fn` | `to_text` | `private` |  |
| `crates/rebyte_core/src/resources/project/keys.rs` | 74 | `fn` | `encode` | `private` |  |
| `crates/rebyte_core/src/resources/project/keys.rs` | 78 | `fn` | `decode` | `private` |  |
| `crates/rebyte_core/src/resources/project/keys.rs` | 157 | `fn` | `parse` | `pub` | The key named `name`. |
| `crates/rebyte_core/src/resources/project/keys.rs` | 163 | `fn` | `build` | `pub` | Builds a configuration from stored `(key, value)` pairs on top of the defaults. Keys this |
| `crates/rebyte_core/src/resources/project/loader.rs` | 18 | `struct` | `CachedConfig` | `private` |  |
| `crates/rebyte_core/src/resources/project/loader.rs` | 23 | `fn` | `config_cache` | `private` |  |
| `crates/rebyte_core/src/resources/project/loader.rs` | 28 | `fn` | `file_stamp` | `private` |  |
| `crates/rebyte_core/src/resources/project/loader.rs` | 34 | `fn` | `db_stamp` | `private` |  |
| `crates/rebyte_core/src/resources/project/loader.rs` | 41 | `fn` | `clear_cache` | `pub` | Clears the process-wide configuration cache (primarily for tests). |
| `crates/rebyte_core/src/resources/project/loader.rs` | 49 | `fn` | `from_db` | `pub` | Reads the project configuration from the log in `db`. |
| `crates/rebyte_core/src/resources/project/loader.rs` | 55 | `fn` | `load_for` | `pub` | Loads and caches the project configuration of `root`'s `rebyte.db`. Without a database, or |
| `crates/rebyte_core/src/resources/project/loader.rs` | 96 | `fn` | `load_for_or_default` | `pub` | Loads `root`'s project configuration, falling back to the defaults on any error. |
| `crates/rebyte_core/src/resources/project/loader.rs` | 106 | `fn` | `set_thread_active` | `pub` | Makes [`active`] return `config` on the calling thread (`None` restores the checkout's |
| `crates/rebyte_core/src/resources/project/loader.rs` | 111 | `fn` | `active` | `pub` | Loads the active checkout's project configuration (the defaults if no repository is active). |
| `crates/rebyte_core/src/resources/project/schema.rs` | 18 | `struct` | `ProjectConfig` | `pub` | The project configuration, one field per `config.set` key. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 29 | `struct` | `ProjectMeta` | `pub` | Human-facing project identity metadata. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 34 | `fn` | `default_project_name` | `private` |  |
| `crates/rebyte_core/src/resources/project/schema.rs` | 39 | `fn` | `default` | `private` |  |
| `crates/rebyte_core/src/resources/project/schema.rs` | 49 | `struct` | `TargetConfig` | `pub` | Target executable layout and discovery metadata. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 58 | `fn` | `default` | `private` |  |
| `crates/rebyte_core/src/resources/project/schema.rs` | 71 | `struct` | `CompilerConfig` | `pub` | Default pinned compiler toolset and translation-unit flags. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 76 | `fn` | `default_toolset` | `private` |  |
| `crates/rebyte_core/src/resources/project/schema.rs` | 80 | `fn` | `default_flags` | `private` |  |
| `crates/rebyte_core/src/resources/project/schema.rs` | 85 | `fn` | `default` | `private` |  |
| `crates/rebyte_core/src/resources/project/schema.rs` | 95 | `struct` | `AreasConfig` | `pub` | Ordered area layers, third-party libraries, and deferred areas. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 104 | `struct` | `LayerSpec` | `pub` | One ordered engine dependency layer and its areas. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 111 | `enum` | `LibraryMethod` | `pub` | Matching strategy for a Track L third-party library area. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 122 | `fn` | `as_str` | `pub` | Returns the canonical human/SVG label for this library matching method. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 134 | `struct` | `LibrarySpec` | `pub` | One third-party library area entry. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 142 | `struct` | `SizeBand` | `pub` | One function-size band: id, scope (`all_engine` or explicit `areas`), `[min_bytes, max_bytes)`. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 154 | `fn` | `includes_area` | `pub` | Returns `true` when `area` belongs to this band given the active engine-area set. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 167 | `fn` | `includes_area_btree` | `pub` | Returns `true` when `area` belongs to this band given a `BTreeSet` of engine areas. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 179 | `struct` | `SizeBandGroup` | `pub` | One compound size-band group expanding to an ordered list of size-band ids. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 186 | `struct` | `SizeBandsConfig` | `pub` | Ordered size bands and compound sweep groups. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 193 | `struct` | `ReportConfig` | `pub` | Report/SVG caption strings configured per project. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 200 | `fn` | `library_areas` | `pub` | Returns sorted library area names in the configuration. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 212 | `fn` | `deferred_areas` | `pub` | Returns deferred area names in the configuration. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 217 | `fn` | `is_library_area` | `pub` | Returns `true` if `area` is declared as a third-party library area. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 222 | `fn` | `is_deferred_area` | `pub` | Returns `true` if `area` is declared as deferred. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 227 | `fn` | `skip_sweep_areas` | `pub` | Returns the combined set of library and deferred areas skipped by engine sweeps. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 237 | `fn` | `mem_alloc_hex_suffix` | `pub` | Returns the hex string without `0x` prefix for `target.mem_alloc_ptr`, if configured. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 242 | `fn` | `size_band` | `pub` | Looks up a configured size band by id. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 247 | `fn` | `size_band_sequence` | `pub` | Expands a size-band id or compound group id into an ordered sequence of band ids. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 261 | `fn` | `area_claim_owner` | `pub` | Returns the area-level claim owner (`"deferred"`, contributor name, or `None`) from `claims`. |
| `crates/rebyte_core/src/resources/project/schema.rs` | 275 | `fn` | `area_claim_label` | `pub` | Returns the display label (`"deferred"`, contributor name, or `""`) for status checklists. |
| `crates/rebyte_core/src/resources/size_bands/mod.rs` | 10 | `fn` | `size_bands` | `pub` | Returns the ordered size bands configured for the active checkout. |
| `crates/rebyte_core/src/resources/size_bands/mod.rs` | 15 | `fn` | `size_bands_for` | `pub` | Returns the ordered size bands configured for `root`. |
| `crates/rebyte_core/src/resources/size_bands/mod.rs` | 20 | `fn` | `size_band_ids` | `pub` | Returns the ordered size-band ids configured for the active checkout. |
| `crates/rebyte_core/src/resources/size_bands/mod.rs` | 30 | `fn` | `size_band_groups` | `pub` | Returns the compound sweep groups configured for the active checkout. |
| `crates/rebyte_core/src/resources/size_bands/mod.rs` | 35 | `fn` | `size_band` | `pub` | Finds a size-band definition by id configured for the active checkout. |
| `crates/rebyte_core/src/resources/size_bands/mod.rs` | 40 | `fn` | `sequence` | `pub` | Expands a size band or compound group target into the ordered list of size-band ids. |
| `crates/rebyte_core/src/resources/size_bands/mod.rs` | 45 | `fn` | `estimate_band_usd` | `pub` | Order-of-magnitude contributor-tier USD estimate for remaining open functions and headers. |
| `crates/rebyte_core/src/resources/workspace/checkouts.rs` | 13 | `struct` | `CheckoutMeta` | `private` |  |
| `crates/rebyte_core/src/resources/workspace/checkouts.rs` | 20 | `fn` | `checkout_cache` | `private` |  |
| `crates/rebyte_core/src/resources/workspace/checkouts.rs` | 24 | `fn` | `checkout_meta` | `private` |  |
| `crates/rebyte_core/src/resources/workspace/checkouts.rs` | 51 | `fn` | `compute_checkout_meta` | `private` | Computes `(CheckoutMeta, cacheable)` by reading `root/.git` at most once. |
| `crates/rebyte_core/src/resources/workspace/checkouts.rs` | 118 | `fn` | `main_checkout` | `pub` | Returns the main checkout for a repository root; linked worktrees share its `.rebyte/`. |
| `crates/rebyte_core/src/resources/workspace/checkouts.rs` | 123 | `fn` | `worktree_name_for` | `pub` | Returns the canonical worktree session name (`"main"` or linked worktree name) for `root`. |
| `crates/rebyte_core/src/resources/workspace/checkouts.rs` | 128 | `fn` | `resolve_worktree_checkout` | `pub` | Resolves `"main"` or a `.worktrees/<name>` checkout under `main_checkout`, failing closed if invalid. |
| `crates/rebyte_core/src/resources/workspace/checkouts.rs` | 156 | `fn` | `is_valid_worktree_segment` | `pub` | Returns `true` if `name` is a single safe path segment for `.worktrees/<name>`. |
| `crates/rebyte_core/src/resources/workspace/checkouts.rs` | 168 | `fn` | `normalize_container_mount_path` | `private` | Normalizes cross-container Linux mount aliases (`/run/host/`, `/var/home/` <-> `/home/`, |
| `crates/rebyte_core/src/resources/workspace/files.rs` | 11 | `fn` | `sha256_file` | `pub` | Streaming SHA-256 of a file, as lowercase hex. |
| `crates/rebyte_core/src/resources/workspace/files.rs` | 32 | `fn` | `hex_bytes` | `pub` | Lowercase hex for a byte string. |
| `crates/rebyte_core/src/resources/workspace/files.rs` | 43 | `fn` | `resolve_path` | `pub` | Resolves a path to its canonical plain form (stripping Windows `\\?\` verbatim prefixes). |
| `crates/rebyte_core/src/resources/workspace/files.rs` | 60 | `fn` | `plain_form` | `pub` | Strips Windows `\\?\` or `\\?\UNC\` verbatim prefixes so `cl.exe` can open the path. |
| `crates/rebyte_core/src/resources/workspace/files.rs` | 72 | `fn` | `read_text` | `pub` | Reads a text file and normalizes `\r\n` and `\r` line endings to `\n`. |
| `crates/rebyte_core/src/resources/workspace/files.rs` | 82 | `fn` | `unix_lines` | `pub` | Converts `\r\n` and lone `\r` into `\n`. |
| `crates/rebyte_core/src/resources/workspace/files.rs` | 91 | `fn` | `which` | `pub` | Finds an executable on `PATH`, if any. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 27 | `fn` | `rebyte_dir` | `pub` | Returns `<main>/.rebyte` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 32 | `fn` | `rebyte_dir_for` | `pub` | Returns `<main>/.rebyte` for an explicit repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 38 | `fn` | `legacy_workstation_for` | `pub` | Returns the legacy `<main>/.workstation` directory for an explicit repository root |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 43 | `fn` | `bin_dir_for` | `pub` | Returns `<main>/.rebyte/bin` (staged release binaries; never modified by `rebyte setup`). |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 48 | `fn` | `config_dir_for` | `pub` | Returns `<main>/.rebyte/config` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 53 | `fn` | `config_dir_in` | `pub` | Returns `<rebyte_dir>/config` for an explicit `.rebyte/` directory. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 58 | `fn` | `peer_key_path_for` | `pub` | Returns `<main>/.rebyte/config/peer.key`, this machine's operation-log signing key. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 64 | `fn` | `peer_config_path_for` | `pub` | Returns `<main>/.rebyte/config/peer.json`: the relay and addresses this machine syncs |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 69 | `fn` | `peer_status_path_for` | `pub` | Returns `<main>/.rebyte/run/peer_status.json`, written by the daemon's peer node. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 74 | `fn` | `config_path` | `pub` | Returns `<main>/.rebyte/config/config.json` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 79 | `fn` | `config_path_for` | `pub` | Returns `<main>/.rebyte/config/config.json` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 84 | `fn` | `config_path_in` | `pub` | Returns `<rebyte_dir>/config/config.json` for an explicit `.rebyte/` directory. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 89 | `fn` | `db_dir_for` | `pub` | Returns `<main>/.rebyte/db` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 94 | `fn` | `db_dir_in` | `pub` | Returns `<rebyte_dir>/db` for an explicit `.rebyte/` directory. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 99 | `fn` | `state_db_path_for` | `pub` | Returns the authoritative state SQLite database path (`<main>/.rebyte/db/state.db`). |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 104 | `fn` | `telemetry_db_path_for` | `pub` | Returns the local telemetry SQLite database path (`<main>/.rebyte/db/telemetry.db`). |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 109 | `fn` | `telemetry_db_path_beside` | `pub` | Returns the `telemetry.db` sibling paired with `db_path`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 114 | `fn` | `cache_db_path_for` | `pub` | Returns the disposable cache SQLite database path (`<main>/.rebyte/db/cache.db`). |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 119 | `fn` | `cache_db_path_beside` | `pub` | Returns the `cache.db` sibling paired with `db_path`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 124 | `fn` | `analysis_db_path_for` | `pub` | Returns the read-only binary/Ghidra analysis SQLite database path (`<main>/.rebyte/db/analysis.db`). |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 129 | `fn` | `rebyte_db_path` | `pub` | Returns the main SQLite database path (`<main>/.rebyte/db/state.db`). |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 134 | `fn` | `rebyte_db_path_for` | `pub` | Returns the main SQLite database path (`<main>/.rebyte/db/state.db`) for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 139 | `fn` | `export_db_path` | `pub` | Returns the read-only analysis SQLite database path (`<main>/.rebyte/db/analysis.db`). |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 144 | `fn` | `export_db_path_for` | `pub` | Returns the read-only analysis SQLite database path (`<main>/.rebyte/db/analysis.db`) for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 149 | `fn` | `trace_db_path_for` | `pub` | Returns the local telemetry/trace SQLite database path (`<main>/.rebyte/db/telemetry.db`) for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 154 | `fn` | `trace_db_path_beside` | `pub` | Returns the `telemetry.db` sibling that belongs to the state database at `db_path`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 159 | `fn` | `tools_dir` | `pub` | Returns `<main>/.rebyte/tools` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 164 | `fn` | `tools_dir_for` | `pub` | Returns `<main>/.rebyte/tools` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 169 | `fn` | `msvc_dir` | `pub` | Returns `<main>/.rebyte/tools/msvc` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 174 | `fn` | `msvc_dir_for` | `pub` | Returns `<main>/.rebyte/tools/msvc` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 179 | `fn` | `msvc_wine_dir_for` | `pub` | Returns `<main>/.rebyte/tools/msvc-wine` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 184 | `fn` | `wine_dir_for` | `pub` | Returns `<main>/.rebyte/tools/wine` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 189 | `fn` | `wine_default_prefix_in` | `pub` | Returns `<rebyte_dir>/tools/wine/default` for an explicit `.rebyte/` directory. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 194 | `fn` | `wine_default_prefix_for` | `pub` | Returns `<main>/.rebyte/tools/wine/default` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 199 | `fn` | `wine_shards_dir_for` | `pub` | Returns `<main>/.rebyte/tools/wine/shards` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 204 | `fn` | `ghidra_dir_for` | `pub` | Returns `<main>/.rebyte/tools/ghidra` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 209 | `fn` | `jdk_dir_for` | `pub` | Returns `<main>/.rebyte/tools/jdk` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 214 | `fn` | `kuna_dir_for` | `pub` | Returns `<main>/.rebyte/tools/kuna` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 219 | `fn` | `kuna_bin_for` | `pub` | Returns the managed Kuna binary path (`<main>/.rebyte/tools/kuna/kuna[.exe]`) for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 228 | `fn` | `kuna_specs_dir_for` | `pub` | Returns `<main>/.rebyte/tools/kuna/specs` (pre-compiled x86 SLEIGH `.sla` specs) for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 233 | `fn` | `kuna_commit_path_for` | `pub` | Returns `<main>/.rebyte/tools/kuna/.commit` (pinned commit stamp) for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 238 | `fn` | `kuna_cache_dir_for` | `pub` | Returns `<main>/.rebyte/cache/kuna` (Law 4 isolated `XDG_CACHE_HOME`/`LOCALAPPDATA`) for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 243 | `fn` | `job_log_path_for` | `pub` | Returns `<main>/.rebyte/logs/job-<id>.log`, the log file of job `job_id`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 248 | `fn` | `logs_dir` | `pub` | Returns `<main>/.rebyte/logs` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 253 | `fn` | `logs_dir_for` | `pub` | Returns `<main>/.rebyte/logs` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 258 | `fn` | `run_dir` | `pub` | Returns `<main>/.rebyte/run` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 263 | `fn` | `run_dir_for` | `pub` | Returns `<main>/.rebyte/run` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 268 | `fn` | `cache` | `pub` | Returns `<main>/.rebyte/cache` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 273 | `fn` | `cache_for` | `pub` | Returns `<main>/.rebyte/cache` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 278 | `fn` | `obj_cache_dir` | `pub` | Returns `<main>/.rebyte/cache/objs` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 283 | `fn` | `obj_cache_dir_for` | `pub` | Returns `<main>/.rebyte/cache/objs` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 288 | `fn` | `peer_obj_cache_dir` | `pub` | Returns `<main>/.rebyte/cache/peer_objs` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 293 | `fn` | `peer_obj_cache_dir_for` | `pub` | Returns `<main>/.rebyte/cache/peer_objs` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 298 | `fn` | `pch_cache_dir` | `pub` | Returns `<main>/.rebyte/cache/pch` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 303 | `fn` | `pch_cache_dir_for` | `pub` | Returns `<main>/.rebyte/cache/pch` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 308 | `fn` | `msvc_download_cache_dir_for` | `pub` | Returns `<main>/.rebyte/cache/msvc-download` (MSVC/WinSDK installer download cache). |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 313 | `fn` | `trials` | `pub` | Returns `<main>/.rebyte/trials` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 318 | `fn` | `trials_for` | `pub` | Returns `<main>/.rebyte/trials` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 334 | `fn` | `trial_stem_folder` | `pub` | Returns the folder name a unit's trials use below `.rebyte/trials/<area>`: `stem` itself, or |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 344 | `fn` | `unit_trials_in` | `pub` | Returns `<work>/<area>/<trial folder of stem>`, the folder holding every trial of one unit. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 349 | `fn` | `tmp` | `pub` | Returns `<main>/.rebyte/tmp` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 354 | `fn` | `tmp_for` | `pub` | Returns `<main>/.rebyte/tmp` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 359 | `fn` | `compile_tmp_dir` | `pub` | Returns `<main>/.rebyte/tmp/compile` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 364 | `fn` | `compile_tmp_dir_for` | `pub` | Returns `<main>/.rebyte/tmp/compile` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 369 | `fn` | `call_cwd_dir` | `pub` | Returns `<main>/.rebyte/tmp/call-cwd` (empty sandbox cwd for CLI LLM subprocesses). |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 374 | `fn` | `call_cwd_dir_for` | `pub` | Returns `<main>/.rebyte/tmp/call-cwd` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 379 | `fn` | `selftest_tmp_dir` | `pub` | Returns `<main>/.rebyte/tmp/selftest` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 384 | `fn` | `http_tmp_dir` | `pub` | Returns `<main>/.rebyte/tmp/http` for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 389 | `fn` | `http_tmp_dir_for` | `pub` | Returns `<main>/.rebyte/tmp/http` for `root`. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 394 | `fn` | `executable` | `pub` | Returns the target executable path from machine config for the active repository root. |
| `crates/rebyte_core/src/resources/workspace/machine_paths.rs` | 399 | `fn` | `executable_for` | `pub` | Returns the target executable path from machine config for `root`. |
| `crates/rebyte_core/src/resources/workspace/mod.rs` | 49 | `struct` | `WorkspaceInner` | `private` |  |
| `crates/rebyte_core/src/resources/workspace/mod.rs` | 60 | `struct` | `Workspace` | `pub` | Cheaply cloneable, pre-canonicalized handle to a checkout's repository and `.rebyte/` paths. |
| `crates/rebyte_core/src/resources/workspace/mod.rs` | 66 | `fn` | `discover` | `pub` | Discovers the active repository root (respecting any active job context) and caches its paths. |
| `crates/rebyte_core/src/resources/workspace/mod.rs` | 71 | `fn` | `for_root` | `pub` | Builds a cached [`Workspace`] for an explicit checkout root directory. |
| `crates/rebyte_core/src/resources/workspace/mod.rs` | 90 | `fn` | `root` | `pub` | Returns the canonical checkout root directory. |
| `crates/rebyte_core/src/resources/workspace/mod.rs` | 95 | `fn` | `main_checkout` | `pub` | Returns the canonical main checkout root directory (shared by linked worktrees). |
| `crates/rebyte_core/src/resources/workspace/mod.rs` | 100 | `fn` | `worktree` | `pub` | Returns the canonical worktree session name (`"main"` or linked worktree name). |
| `crates/rebyte_core/src/resources/workspace/mod.rs` | 105 | `fn` | `rebyte_dir` | `pub` | Returns the shared `.rebyte/` directory under the main checkout. |
| `crates/rebyte_core/src/resources/workspace/mod.rs` | 110 | `fn` | `engine_src` | `pub` | Returns `<checkout_root>/engine/src`. |
| `crates/rebyte_core/src/resources/workspace/mod.rs` | 115 | `fn` | `engine_include` | `pub` | Returns `<checkout_root>/engine/include`. |
| `crates/rebyte_core/src/resources/workspace/mod.rs` | 120 | `fn` | `owner` | `pub` | Returns the contributor owner (`REBYTE_OWNER`, or `<main>/.rebyte/config/config.json`). |
| `crates/rebyte_core/src/resources/workspace/owner.rs` | 8 | `fn` | `resolve_owner` | `private` |  |
| `crates/rebyte_core/src/resources/workspace/owner.rs` | 20 | `fn` | `owner_for_rebyte_dir` | `pub(super)` |  |
| `crates/rebyte_core/src/resources/workspace/owner.rs` | 28 | `fn` | `owner` | `pub` | Returns the contributor owner (`Sam`, `David`), from `REBYTE_OWNER` or `.rebyte/config/config.json`. |
| `crates/rebyte_core/src/resources/workspace/owner.rs` | 37 | `fn` | `owner_for` | `pub` | Returns the contributor owner for an explicit repository `root`. |
| `crates/rebyte_core/src/resources/workspace/owner.rs` | 45 | `fn` | `owner_in` | `pub` | Resolves the owner for an explicit `.rebyte/` folder and optional env override. |
| `crates/rebyte_core/src/resources/workspace/pins.rs` | 12 | `fn` | `pins_for` | `pub` | Pins of `root`'s project as `name -> digest`. |
| `crates/rebyte_core/src/resources/workspace/root.rs` | 11 | `fn` | `discover_from_env` | `private` |  |
| `crates/rebyte_core/src/resources/workspace/root.rs` | 29 | `fn` | `root` | `pub` | Returns the repository root: the active job's checkout root, or the cached nearest |
| `crates/rebyte_core/src/resources/workspace/root.rs` | 42 | `fn` | `find_root` | `pub` | Walks upward from `start` until an ancestor contains `.repository_root`. |
| `crates/rebyte_core/src/resources/workspace/tracked_paths.rs` | 6 | `fn` | `engine_dir` | `pub` | Returns `<root>/engine`. |
| `crates/rebyte_core/src/resources/workspace/tracked_paths.rs` | 11 | `fn` | `engine_src_dir` | `pub` | Returns `<root>/engine/src`. |
| `crates/rebyte_core/src/resources/workspace/tracked_paths.rs` | 16 | `fn` | `engine_include_dir` | `pub` | Returns `<root>/engine/include`. |
| `crates/rebyte_core/src/resources/workspace/tracked_paths.rs` | 21 | `fn` | `engine_shared_header` | `pub` | Returns `<root>/engine/include/engine/engine.h`. |
| `crates/rebyte_core/src/resources/workspace/tracked_paths.rs` | 27 | `fn` | `resolve_engine_path` | `pub` | Resolves a relative path stored in a unit row (`src/<area>/<Class>.cpp` or `engine/src/...`) |
| `crates/rebyte_core/src/resources/workspace/tracked_paths.rs` | 37 | `fn` | `documentation_dir` | `pub` | Returns `<root>/documentation`. |
| `crates/rebyte_core/src/ui_data/index/call_index.rs` | 11 | `struct` | `TryInfo` | `pub` | Single model-call attempt summary displayed in the function inspector. |
| `crates/rebyte_core/src/ui_data/index/call_index.rs` | 22 | `struct` | `CallIndex` | `pub` | Immutable index over `calls` rows with `O(1)` address and class-header lookup tables. |
| `crates/rebyte_core/src/ui_data/index/call_index.rs` | 35 | `fn` | `from_calls` | `pub` | Builds a [`CallIndex`] from chronologically ordered [`CallRow`] entries. |
| `crates/rebyte_core/src/ui_data/index/call_index.rs` | 63 | `fn` | `call_count` | `pub` | Returns the number of indexed call rows. |
| `crates/rebyte_core/src/ui_data/index/call_index.rs` | 68 | `fn` | `calls_total_lines` | `pub` | Returns the total number of call lines loaded from `rebyte.db`. |
| `crates/rebyte_core/src/ui_data/index/call_index.rs` | 73 | `fn` | `muse_usd` | `pub` | Returns cumulative USD cost for `*muse*` model calls. |
| `crates/rebyte_core/src/ui_data/index/call_index.rs` | 78 | `fn` | `last_calls` | `pub` | Returns the newest `n` call rows, oldest first. |
| `crates/rebyte_core/src/ui_data/index/call_index.rs` | 84 | `fn` | `all_calls` | `pub` | Returns all indexed call rows in chronological (`id ASC`) order. |
| `crates/rebyte_core/src/ui_data/index/call_index.rs` | 89 | `fn` | `calls_for` | `pub` | Returns recorded call attempts for `addr`, oldest first. |
| `crates/rebyte_core/src/ui_data/index/call_index.rs` | 112 | `fn` | `function_cost` | `pub` | Returns total USD cost across recorded calls for `addr`. |
| `crates/rebyte_core/src/ui_data/index/call_index.rs` | 125 | `fn` | `header_tries` | `pub` | Returns the number of recorded header-stage (`H`) attempts for `class_name` in `O(1)`. |
| `crates/rebyte_core/src/ui_data/index/call_index.rs` | 133 | `fn` | `tries_for_addr` | `pub` | Returns the number of recorded call rows for function `addr` in `O(1)`. |
| `crates/rebyte_core/src/ui_data/index/call_row.rs` | 9 | `struct` | `CallRow` | `pub` | Parsed model-call history row from `calls`. |
| `crates/rebyte_core/src/ui_data/index/call_row.rs` | 45 | `struct` | `RecentCall` | `pub` | Typed recent model-call entry exposed in snapshots and dashboard feeds. |
| `crates/rebyte_core/src/ui_data/index/call_row.rs` | 61 | `fn` | `from` | `private` |  |
| `crates/rebyte_core/src/ui_data/index/mod.rs` | 21 | `struct` | `UiIndex` | `pub` | Combined UI data index pairing independently versioned unit and call projections. |
| `crates/rebyte_core/src/ui_data/index/mod.rs` | 31 | `fn` | `recorded_tries` | `pub` | Call rows already logged for one ladder unit: the function's rows, or for |
| `crates/rebyte_core/src/ui_data/index/mod.rs` | 41 | `fn` | `area_costs` | `pub` | Returns total USD cost summed per area across all recorded calls with an indexed address. |
| `crates/rebyte_core/src/ui_data/index/mod.rs` | 59 | `fn` | `recent_calls` | `pub` | Returns up to `limit` newest call rows (newest first), resolving `(area, stem)` in `O(1)`. |
| `crates/rebyte_core/src/ui_data/index/mod.rs` | 89 | `fn` | `recent_done_units` | `pub` | Derives recently finalized non-open units purely from in-memory call history (zero disk |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 15 | `struct` | `IndexedRow` | `pub` | One function row stored compactly in sweep order. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 23 | `struct` | `FileMeta` | `private` |  |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 38 | `struct` | `UnitIndex` | `pub` | Immutable projection of all units and functions in sweep order, independent of call history. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 56 | `fn` | `from_storage` | `pub` | Builds a [`UnitIndex`] from a single-pass `rebyte_storage::UiUnitIndex` projection and |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 62 | `fn` | `from_storage_with_claims` | `pub` | Builds a [`UnitIndex`] from `ui`, scanning `.h` headers under `include_root`, and stores |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 87 | `fn` | `from_sorted_storage` | `private` |  |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 185 | `fn` | `claims` | `pub` | Borrows branch-scoped contributor claims loaded alongside this index. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 189 | `fn` | `find_file` | `private` |  |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 199 | `fn` | `area_id_of` | `pub(super)` | Returns the internal area index for `addr` in `O(1)`. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 205 | `fn` | `loc_of` | `pub(super)` | Returns `(area, stem, state)` for `addr` in `O(1)`. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 216 | `fn` | `diff_file_count` | `pub(crate)` | Counts unit files added, removed, or modified compared to `prev` in a sorted merge pass. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 248 | `fn` | `unit_rows` | `pub` | Every recipe row in sweep order (area, file, address order), borrowed. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 265 | `fn` | `unit_file_count` | `pub` | Returns the number of indexed unit files. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 270 | `fn` | `areas_overview` | `pub` | Returns a cloned list of per-area progress totals in sweep order. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 275 | `fn` | `areas` | `pub` | Borrows per-area progress totals in sweep order. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 280 | `fn` | `classes_in_area` | `pub` | Returns class progress summaries for all unit files in `area` (`O(files in area)`). |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 297 | `fn` | `functions_in_class` | `pub` | Returns address-sorted function summaries belonging to `(area, stem)` (`O(log F + rows)`). |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 312 | `fn` | `state_of` | `pub` | Returns the recipe state of one function in `(area, stem)` in `O(1)`, or `None`. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 323 | `fn` | `find_address` | `pub` | Resolves `(area, stem)` for `addr` in `O(1)`. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 330 | `fn` | `area_of` | `pub` | Resolves the owning area name for `addr` in `O(1)`. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 336 | `fn` | `class_name_of` | `pub` | Returns the display class name for `(area, stem)` in `O(log F)`. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 341 | `fn` | `header_count_in_area` | `pub` | Counts non-free units in `area` whose `.h` header exists on disk (`O(files in area)`). |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 353 | `fn` | `band_functions` | `pub` | Completed/review headline functions of `area` inside `[lo, hi)` (excluding skipped and |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 390 | `fn` | `scan_area_headers` | `private` |  |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 407 | `fn` | `normalize_ui_index` | `private` |  |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 433 | `fn` | `hex_contains` | `pub` | Returns `true` if the lowercase hex encoding of `addr` contains `needle_lower_hex`. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 457 | `struct` | `UnitRowRef` | `pub` | One recipe row in sweep order, borrowed from [`UnitIndex`]. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 470 | `struct` | `AreaOverview` | `pub` | Per-area function count totals in the UI tree. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 479 | `struct` | `ClassInfo` | `pub` | Per-class function count totals in the UI tree. |
| `crates/rebyte_core/src/ui_data/index/unit_index.rs` | 489 | `struct` | `FunctionInfo` | `pub` | Function summary entry displayed inside class and size-band views. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 13 | `enum` | `AttemptStep` | `pub` | Coarse stage within an active attempt derived from daemon live-agent reports. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 22 | `fn` | `parse` | `pub` | Parses a daemon live-agent stage string into an [`AttemptStep`]. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 34 | `struct` | `ActiveUnit` | `pub` | One unit currently being worked on by a live daemon agent. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 49 | `struct` | `DoneUnit` | `pub` | One unit recently finalized (non-open state) derived from in-memory call history. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 59 | `struct` | `CompileEntry` | `pub` | Active compiler invocation broadcast from the daemon. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 73 | `fn` | `from_live` | `pub` | Converts a daemon [`LiveCompile`] event into a [`CompileEntry`]. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 87 | `struct` | `SourceUnit` | `pub` | Parsed work-directory unit identity extracted from a compile source path. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 98 | `struct` | `EmuEntry` | `pub` | Active emulator verification run broadcast from the daemon. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 108 | `fn` | `from_live` | `pub` | Converts a daemon [`LiveEmu`] event into an [`EmuEntry`]. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 120 | `struct` | `LiveStatus` | `pub` | Live status payload pushed by `rebyte daemon` via `status_event` to `subscribe` clients. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 131 | `fn` | `from_event` | `pub` | Builds a sorted [`LiveStatus`] snapshot from one daemon `StatusEvent` payload. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 155 | `fn` | `stopped_banner` | `pub` | Formats a compact single-line summary of currently paused quota pools. |
| `crates/rebyte_core/src/ui_data/snapshot/live_status.rs` | 176 | `fn` | `source_unit` | `pub` | Reads `…/<area>/<stem>/<hex>/tryNN/<file>` out of a compile source path. |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 22 | `struct` | `Overall` | `pub` | Global function counts across all units by state bucket. |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 33 | `struct` | `PhaseStat` | `pub` | Progress counters and USD cost estimate for one size band. |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 52 | `struct` | `CallsSummary` | `pub` | Summary of total model calls, spend, and the most recent typed call rows. |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 60 | `struct` | `AreaStat` | `pub` | Progress summary for one area in the top-areas view. |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 71 | `struct` | `Snapshot` | `pub` | Complete JSON-serializable snapshot of reconstruction progress and live activity. |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 89 | `fn` | `count_phase_row` | `private` |  |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 124 | `fn` | `collect` | `pub` | Computes a full progress snapshot without live daemon overlay data. |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 129 | `fn` | `collect_with_live` | `pub` | Computes a full progress snapshot from `index`, `layout`, and optional live daemon status. |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 287 | `fn` | `apply_live` | `pub` | Applies an incremental `StatusEvent` live payload onto an existing [`Snapshot`] without |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 299 | `fn` | `active_from_live` | `private` |  |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 334 | `fn` | `sweep_engine_areas` | `private` |  |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 346 | `struct` | `BandAreaRow` | `pub` | Done and open function counts for one area inside a single size band. |
| `crates/rebyte_core/src/ui_data/snapshot/progress_snapshot.rs` | 353 | `fn` | `band_area_rows` | `pub` | Per-area done/open counts within `band` (ignoring skipped and `Parked` functions). |
| `crates/rebyte_core/src/ui_data/sync/checkout_paths.rs` | 9 | `struct` | `CheckoutPaths` | `pub` | Resolved checkout, database, and `.rebyte/` paths for a UI or watch session. |
| `crates/rebyte_core/src/ui_data/sync/checkout_paths.rs` | 25 | `fn` | `resolve` | `pub` | Resolves checkout paths for `repo` using its checkout and worktree session. |
| `crates/rebyte_core/src/ui_data/sync/checkout_paths.rs` | 30 | `fn` | `resolve_for_worktree` | `pub` | Resolves UI-data checkout paths for `repo`, optionally pinned to an explicit `worktree` session. |
| `crates/rebyte_core/src/ui_data/sync/index_sync.rs` | 13 | `struct` | `SyncReport` | `pub` | Summary of changes observed during one [`IndexSync`] refresh. |
| `crates/rebyte_core/src/ui_data/sync/index_sync.rs` | 25 | `struct` | `IndexSync` | `pub` | Persistent read-only index refresher backed by `rebyte.db`. |
| `crates/rebyte_core/src/ui_data/sync/index_sync.rs` | 39 | `fn` | `new` | `pub` | Creates an empty [`IndexSync`] ready for its first refresh. |
| `crates/rebyte_core/src/ui_data/sync/index_sync.rs` | 54 | `fn` | `sync_once` | `pub` | Brings the index up to date for the default checkout worktree. |
| `crates/rebyte_core/src/ui_data/sync/index_sync.rs` | 60 | `fn` | `sync_with` | `pub` | Brings the index up to date for the default checkout worktree, optionally skipping disk |
| `crates/rebyte_core/src/ui_data/sync/index_sync.rs` | 69 | `fn` | `sync_with_worktree` | `pub` | Brings the index up to date for an optional explicit `worktree_override`. |
| `crates/rebyte_core/src/ui_data/sync/index_sync.rs` | 224 | `fn` | `empty_snapshot` | `private` |  |
| `crates/rebyte_core/src/ui_data/sync/index_sync.rs` | 266 | `fn` | `default` | `private` |  |
| `crates/rebyte_core/src/ui_data/sync/live_subscription.rs` | 16 | `enum` | `WatchUpdate` | `pub` | Event delivered to `rebyte ui` and `rebyte watch` from the daemon `subscribe` stream. |
| `crates/rebyte_core/src/ui_data/sync/live_subscription.rs` | 21 | `fn` | `run_sync` | `private` |  |
| `crates/rebyte_core/src/ui_data/sync/live_subscription.rs` | 43 | `fn` | `subscribe_watch` | `pub` | Connects to headless `rebyte daemon` (auto-starting it if absent), sends `subscribe`, delivers |
