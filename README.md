# rebyte

Verification-driven binary reconstruction engine, differential MSVC verifier, native Iced progress dashboard, peer-to-peer operation-log sync, and MSVC 14.43 back-end tracer (`c2trace`).

Each reconstructed function compiles with a pinned MSVC 14.43 toolset and is accepted only when its machine code is **identical** or **equivalent** across side-by-side Unicorn emulator runs with every instruction reached (or explicitly covered by a signed waiver).

## Architecture Overview

```text
+--------------------+      +-----------------------+      +-------------------------+
|    rebyte CLI      | ---> |   rebyte systems/     | ---> |     rebyte engines/     |
|  crates/rebyte     |      | run/sweep/verify/gen  |      | msvc/binary/emu/llm     |
+--------------------+      +-----------------------+      +-------------------------+
          |                             |                                |
          v                             v                                v
+--------------------+      +-----------------------+      +-------------------------+
|  rebyte ui (GUI)   | <--- |    rebyte daemon      | ---> |     rebyte_storage      |
|  crates/rebyte_ui  |      | IPC queue & scheduler |      |  state.db + analysis.db |
+--------------------+      +-----------------------+      +-------------------------+
                                        |
                                        v
                                  rebyte_core
```

## Workspace Crates & Tools

| Path | Role |
|---|---|
| [crates/rebyte_storage](/crates/rebyte_storage/README.md) | SQLite runtime storage, single-writer thread, and Ed25519-signed operation log |
| [crates/rebyte_core](/crates/rebyte_core/README.md) | Checkout discovery, workspace paths, domain models, daemon IPC, and UI data index |
| [crates/rebyte_peer](/crates/rebyte_peer/README.md) | Peer-to-peer operation-log sync over `iroh` and built-in relay server |
| [crates/rebyte_ui](/crates/rebyte_ui/README.md) | Native Iced live progress dashboard linked behind the default `ui` feature |
| [crates/rebyte](/crates/rebyte/README.md) | Unified pure-Rust ECS engine (`runtime`, `engines`, `systems`, `daemon`, `cli`) and `rebyte` binary |
| [tools/rebyte_report](/tools/rebyte_report/README.md) | Status SVG generator for reconstruction progress dashboards |
| [tools/xtask](/tools/xtask/README.md) | Repository governance laws, code-map generator, git hooks, and packaging |
| [native/c2trace](/native/README.md) | Native C/MASM `c2.dll` proxy and hook engine for tracing MSVC 14.43 back-end decisions |

## Reconstruction Status

Target projects using `rebyte` generate progress charts (`status-badges.svg`, `status-checklist.svg`, `status-libraries.svg`, `status-treemap.svg`) from their signed operation log via `rebyte-report` ([tools/rebyte_report](/tools/rebyte_report/README.md)).

## Quick Start

```bash
# Build `rebyte` (includes the native UI by default) and `rebyte-report`
CARGO_BUILD_JOBS=4 cargo build --locked --release -p rebyte
CARGO_BUILD_JOBS=4 cargo build --locked --release -p rebyte_report

# Run repository formatting, static laws, code-map, clippy, and tests
CARGO_BUILD_JOBS=4 RUST_TEST_THREADS=4 cargo xtask check all
```

## Syncing Updates from `a3-cpp`

This repository is mirrored from the `rebyte` workspace in `a3-cpp`. To pull in the latest tooling updates from a local `a3-cpp` checkout without overwriting standalone files (`README.md`, `AGENTS.md`, `.gitignore`, `.repository_root`, `scripts/`):

```bash
./scripts/sync_from_a3_cpp.sh [path/to/a3-cpp]
```

## Documentation

- [Documentation Map](/documentation/README.md)
- [Tooling Architecture](/documentation/architecture/tooling_architecture.md)
- [Workspace Layout](/documentation/architecture/workspace_layout.md)
- [Code Map](/documentation/architecture/code_map.md)
- [Crate Boundary Rules](/documentation/standards/crate_boundary_rules.md)
- [Testing & CI Runbook](/documentation/runbooks/testing_and_ci.md)
