# rebyte_core

Shared ECS resource, domain, IPC, and UI-data library for `a3-cpp` (`zone = "crates"`, `role = "core"`):

- **`resources/`**: Shared environment and runtime resources — `CoreContext` (`context/`), cached `Workspace` & path helpers (`workspace/`), freshness-checked `DbContext` & SQLite access (`db_access/`), zero-alloc per-job context (`job_context/`), safe cross-platform process-group termination (`process_group/`), size-band metadata (`size_bands/`), and formatting/text helpers (`number_text/`).
- **`domain/`**: Typed reconstruction domain models — `units/` (`UnitFile`, `UnitFunction` with typed `FunctionState` and `Vec<u64>` waivers, area queries) and `source_sections/` (`// ---- 0x<hex>` `.cpp` section parser).
- **`daemon_ipc/`**: Local Unix socket / Windows named pipe NDJSON wire protocol (`wire/`) and auto-starting thin client (`client/`).
- **`ui_data/`**: Split `Arc<UnitIndex>` + `Arc<CallIndex>` read-only SQLite index (`index/`), incremental `IndexSync` & daemon `subscribe` stream (`sync/`), and zero-disk-walk progress snapshots (`snapshot/`).
- **`error`**: Unified `rebyte_core::Error` and `Result<T>`.
