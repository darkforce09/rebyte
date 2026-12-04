# crates

Single virtual Cargo workspace (`resolver = "3"`, Edition `2024`, Rust `1.100`) containing all Rust libraries and the single `rebyte` binary for `a3-cpp`:

- [rebyte_storage](/crates/rebyte_storage/README.md): SQLite runtime storage (`rebyte.db`, read-only `ghidra.db`), writer-thread handle, and the signed operation log that holds all shared project data.
- [rebyte_core](/crates/rebyte_core/README.md): Checkout discovery, workspace paths, unit files, database access, size bands, number/hex helpers, safe process-group termination, local IPC client, job context, and `subscribe`-driven UI data.
- [rebyte_ui](/crates/rebyte_ui/README.md): Native Iced live progress dashboard library linked into `rebyte` behind the default `ui` feature.
- [rebyte_peer](/crates/rebyte_peer/README.md): Peer-to-peer sync of the operation log over iroh and the relay server run inside `rebyte`; the only crate linking `iroh`.
- [rebyte](/crates/rebyte/README.md): Unified pure-Rust ECS engine (`runtime`, `engines`, `systems`, `daemon`, `cli`) and single `rebyte` binary.

Repository governance and status SVG reporting live in [tools/xtask](/tools/xtask/README.md) and [tools/rebyte_report](/tools/rebyte_report/README.md). See [Crate Boundary Rules](/documentation/standards/crate_boundary_rules.md) for layout and firewall rules.
