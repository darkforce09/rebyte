# resources

Shared runtime and environment resources for `rebyte` and `rebyte_ui`:

- **`config/`**: Centralized `EnvConfig` (`std::env::var` single loader), unified `.rebyte/config/config.json` (`WorkstationConfig`), `.rebyte/config/pipeline.json`, API-key secrets resolution, and one-time legacy `.workstation/` fallback reader.
- **`context/`**: Lightweight `CoreContext` bundling cached `Workspace`, `ProjectConfig`, `EnvConfig`, and `DbContext`.
- **`project/`**: Project configuration loader (the `config.set` operations in the log) (target binary/image base, compiler defaults, layers, libraries, deferred areas, size bands, and report metadata).
- **`workspace/`**: Cached checkout/worktree discovery, `.rebyte/` and tracked `/engine/` paths, pins from the log (`pin.set`), file hashing, and owner resolution.
- **`db_access/`**: Process/scoped `DbContext`, sole `WriterHandle` routing, serialized standalone writes, and single-open freshness guards.
- **`job_context/`**: Zero-allocation thread-local per-job execution context, 2-speed cancellation, and tracked child process-group management.
- **`process_group/`**: Safe cross-platform process-group spawning and batch termination (zero `unsafe`).
- **`size_bands/`**: Canonical function byte-size band definitions and cost estimates.
- **`number_text/`**: Numeric formatting, hex parsing, exact `round_even`, and UTF-8 `head`/`tail` slicing.
