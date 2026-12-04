# rebyte

Standalone repository for the `rebyte` binary reconstruction toolchain, mirrored from `a3-cpp`.

> `AGENTS.md` is canonical; `CLAUDE.md` and `GEMINI.md` import it with `@AGENTS.md` (plain files, because symlinks break on Windows checkouts).

## 1. Architecture

One-way downward dependencies, enforced by `cargo xtask check laws` (`crate-tiers`, `module-layout`, `file-length`, `central-env-config` and the rest; see [tools/xtask/README.md](/tools/xtask/README.md)). Details: [Crate Boundary Rules](/documentation/standards/crate_boundary_rules.md), [Code Map](/documentation/architecture/code_map.md).

| Crate | Depends on | Owns |
|---|---|---|
| `rebyte_storage` | — | SQLite databases, single-writer thread, signed operation log (`rusqlite`, `ed25519-dalek`, `getrandom`) |
| `rebyte_core` | storage | Shared resources (`CoreContext`, `EnvConfig`, `ProjectConfig`, `Workspace`), domain models, daemon IPC, read-only UI data |
| `rebyte_peer` | storage | Peer-to-peer log sync and relay (`iroh`, `iroh-relay`) |
| `rebyte_ui` | core | Read-only Iced dashboard, default `ui` feature (`iced`) |
| `rebyte` | storage, core, peer, optional ui | Engine and CLI binary (`unicorn-engine`, `capstone`, `iced-x86`) |
| `tools/rebyte_report` | storage, core | Status SVG generator |
| `tools/xtask` | — | Repository laws, `code-map`, git hooks, packaging |

Layers inside `crates/rebyte/src/`, each importing only the layers below it:

| Layer | Modules |
|---|---|
| `runtime/` | `slot_scheduler`, `worker_pool`, `quota_outage`, `git`, `test_support` |
| `engines/` | `binary`, `c2trace` (MSVC back-end tracer host side), `emulator`, `ghidra_data`, `kuna`, `llm`, `msvc` |
| `systems/` | `verify`, `c2_tools`, `library_match`, `row_split`, `pattern_generator`, `selection`, `agent_session`, `session`, `model_loop`, `llm_dry_run`, `call_debug`, `function_diff`, `call_graph`, `band_sweep`, `claims`, `peer_sync`, `status`, `insights`, `doctor`, `trial`, `workstation_setup` |
| `daemon/` | `job_kinds/`, `jobs/`, `server/`: IPC host, persistent job queue, workers; no domain logic |
| `cli/` | One file per command; argument parsing and dispatch only |

Code rules without a checker: data structs stay passive (no hidden DB, file, network or env I/O); `rebyte_ui` `panels/` do no I/O, sorting or map building inside `view()`; `#![forbid(unsafe_code)]`; keep `#[cfg(windows)]` parity on platform-sensitive changes.

## 2. Toolchain, Resources and Checks

- **Toolchains:** Rust `1.100.0` ([rust-toolchain.toml](/rust-toolchain.toml), Edition 2024).
- **Resource caps:** `CARGO_BUILD_JOBS=4`, `RUST_TEST_THREADS=4`; never run two cargo commands at once; build release binaries one at a time.
- **Checks:** run the narrowest check for what changed ([Testing and CI](/documentation/runbooks/testing_and_ci.md)):
  - Rust in one crate: `cargo test --locked -p <crate> <filter>`, then `cargo fmt --all -- --check` and `cargo clippy --locked -p <crate> -- -D warnings`.
  - `systems/verify/` or `engines/emulator/`: also a release build of `rebyte` and `rebyte verify --selftest`.
  - `rebyte_ui` or `#[cfg(feature = "ui")]`: also `cargo check --locked -p rebyte --no-default-features`.
  - Modules or public symbols moved: `cargo xtask code-map`.
  - Full workspace gate: `CARGO_BUILD_JOBS=4 RUST_TEST_THREADS=4 cargo xtask check all`.

## 3. Syncing from `a3-cpp`

Run `./scripts/sync_from_a3_cpp.sh [path/to/a3-cpp]` to refresh `crates/`, `tools/`, `native/`, `documentation/` (excluding `status/`), CI workflows, and workspace manifests from `a3-cpp`. Standalone files (`README.md`, `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.gitignore`, `.repository_root`, `scripts/`) are preserved.
