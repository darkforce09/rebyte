# Tooling Architecture

**Status:** live

The `a3-cpp` Rust workspace builds three executables from shared underlying libraries:

| Binary | Crate | Responsibility |
|---|---|---|
| `rebyte` | [rebyte](/crates/rebyte/README.md) | Reconstruction workflow: `rebyte setup`, `rebyte daemon`, `rebyte ui`, `rebyte status`, `rebyte verify`, `rebyte run`, `rebyte sweep`, `rebyte claim`, `rebyte library`, `rebyte generate`, `rebyte agent`, `rebyte waive`, `rebyte split`, `rebyte config`, `rebyte peer`, `rebyte relay`, `rebyte inspect`, `rebyte embed`, `rebyte jobs`, `rebyte stop`, `rebyte pause`, `rebyte resume`, `rebyte worktree`, `rebyte watch` |
| `rebyte` (`ui` feature) | [rebyte_ui](/crates/rebyte_ui/README.md) | Native Iced GPU-accelerated monitor linked into `rebyte` (`rebyte ui`) displaying live progress, active agents, compiler runs, emulator progress, and call stream |
| `rebyte` (networking) | [rebyte_peer](/crates/rebyte_peer/README.md) | Operation-log sync between contributors over iroh (`rebyte peer`, the daemon's peer node) and the in-process relay server (`rebyte relay`) |
| `xtask` | [xtask](/tools/xtask/README.md) | Developer and CI automation: `cargo xtask check all`, `cargo xtask install-hooks`, `cargo xtask package` |

## Shared Single-Source Guarantees

- **Path and checkout discovery:** [rebyte_core](/crates/rebyte_core/README.md) (`layout`) is the sole owner of `.repository_root` discovery, worktree-to-main `.workstation/` resolution, and `/engine/` path mapping.
- **Sweep bands and claim filtering:** Both `sweep` ([rebyte](/crates/rebyte/README.md)) and `telemetry` ([rebyte_core](/crates/rebyte_core/README.md)) consume canonical `PHASES`, `DONE`, `skip_sweep_areas()`, and `estimate_band_usd()` from [rebyte_core](/crates/rebyte_core/README.md).
- **Dashboard launching and headless watch:** `rebyte ui` runs the native Iced monitor in-process (linked behind the default `ui` feature). `rebyte watch` streams machine-readable progress snapshots in-process from `rebyte daemon` without needing a separate watcher binary.
- **UI isolation:** `iced` lives strictly inside `rebyte_ui`; `rebyte_core` and `rebyte_ui` never link `unicorn-engine`, `capstone`, MSVC invocation, or LLM callers.
- **Network isolation:** `iroh` and `iroh-relay` live strictly inside `rebyte_peer`, which depends only on `rebyte_storage`; no n0 relays or discovery services are used.
