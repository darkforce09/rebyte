# Crate Boundary Rules

**Status:** live

Architectural boundaries are declared in each crate's `[package.metadata.boundary]` (containing only `role`) and verified by `cargo xtask check laws` (`crate-tiers`, `crate-anatomy`, `folder-readme`).

## Roles and Permitted Internal Dependencies

| Zone & Folder | Role | Permitted Internal Dependencies |
|---|---|---|
| `crates/rebyte_storage` | `storage` | none |
| `crates/rebyte_core` | `core` | `rebyte_storage` |
| `crates/rebyte_ui` | `ui` | `rebyte_storage`, `rebyte_core` |
| `crates/rebyte_peer` | `net` | `rebyte_storage` |
| `crates/rebyte` | `app` | `rebyte_storage`, `rebyte_core`, `rebyte_ui`, `rebyte_peer` |
| `tools/rebyte_report` | `repo-tool` | `rebyte_storage`, `rebyte_core` |
| `tools/xtask` | `repo-tool` | none |

- Every crate under `crates/` sits flat directly under `crates/` and declares `[package.metadata.boundary]` with only `role` (`storage`, `core`, `ui`, `net`, or `app`).
- Every tool crate under `tools/` sits flat directly under `tools/` and declares `[package.metadata.boundary]` with only `role = "repo-tool"`.
- No crate under `crates/` may depend on any crate under `tools/`, and no workspace member may depend on `xtask` or `rebyte_report`.
- Each workspace crate folder name is `snake_case` matching `[package].name` and, for reusable libraries, its `[workspace.dependencies]` key.

## External Dependency Firewalls

- `rusqlite`: allowed only directly inside [rebyte_storage](/crates/rebyte_storage/README.md).
- `unicorn-engine`: allowed only directly inside [rebyte](/crates/rebyte/README.md).
- `capstone`: allowed only directly inside [rebyte](/crates/rebyte/README.md).
- `iced-x86`: allowed only directly inside [rebyte](/crates/rebyte/README.md).
- `pdb2`: allowed only directly inside [rebyte](/crates/rebyte/README.md) (reads the compiler back end's public symbol file for `rebyte c2`).
- `iced`: allowed only directly inside [rebyte_ui](/crates/rebyte_ui/README.md).
- `ed25519-dalek`, `getrandom`: allowed only directly inside [rebyte_storage](/crates/rebyte_storage/README.md) (the operation log and peer keys).
- `postcard`: allowed only directly inside [rebyte_storage](/crates/rebyte_storage/README.md) (operation bodies), [rebyte_core](/crates/rebyte_core/README.md) (config values in the log) and [rebyte_peer](/crates/rebyte_peer/README.md) (sync frames and tickets).
- `iroh`, `iroh-relay`: allowed only directly inside [rebyte_peer](/crates/rebyte_peer/README.md) (the networking firewall).
- `tokio`: allowed only in [rebyte_core](/crates/rebyte_core/README.md), [rebyte_ui](/crates/rebyte_ui/README.md), [rebyte_peer](/crates/rebyte_peer/README.md), and [rebyte](/crates/rebyte/README.md).
- **Banned workspace-wide:** `anyhow`, `rkyv`, `memmap2`, `redb`, `sqlite-vec`, and `notify`.
- **UI isolation:** `rebyte_ui` may never depend directly or transitively on `rebyte`, `unicorn-engine`, `capstone`, or `iced-x86`.
- **Lean tool closures:** `tools/xtask` has zero workspace crate dependencies and may not pull in `rusqlite`, `iced`, `iced-x86`, `unicorn-engine`, `capstone`, `tokio`, `rayon`, `notify`, or `serde`. `tools/rebyte_report` may never pull in `rebyte`, `rebyte_ui`, `unicorn-engine`, `capstone`, `iced`, or `iced-x86`.

## Manifest Anatomy

Every workspace crate inherits `version`, `edition`, `rust-version`, `license`, `publish`, `[lints]`, and dependency versions via `workspace = true` from `/Cargo.toml`, declares `#![forbid(unsafe_code)]`, declares only allowed features (`test_fixtures`, plus `default`/`ui` on `rebyte`), and ships a `README.md`.
