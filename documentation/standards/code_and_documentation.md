# Code and Documentation Standard

**Status:** live

## Rust Code Standards

- **Workspace lints:** Every crate inherits `[workspace.lints]` from `/Cargo.toml`: `unsafe_code = "deny"`, `unreachable_pub = "warn"`, `clippy::all = "warn"`, `clippy::dbg_macro = "warn"`, `clippy::todo = "warn"`, and `clippy::unwrap_used = "warn"` (`allow-unwrap-in-tests = true` in `/clippy.toml` exempts `#[test]` functions). Narrow internal `pub` items to `pub(crate)` or `pub(super)`, and justify any surgical `#[allow(unsafe_code)]` FFI call with a `// SAFETY:` comment.
- **Formatting and file size:** Enforce `rustfmt.toml` (`max_width = 100`). Production Rust source files exceeding 500 lines emit a warn-only notice under `cargo xtask check laws`; prefer splitting cohesive sub-modules over monolithic files.
- **Error handling:** Use structured errors (`thiserror::Error` or explicit error enums implementing `std::error::Error`) and propagate with `?`; `anyhow` is forbidden across all crates.
- **Comments describe present truth:** Comments explain what invariants the code enforces and why, never migration history or retired tool paths.

## Documentation Standards

- **Everything earns its place:** No stub folders or redundant file-tree dumps inside Markdown docs.
- **Locations:** Root `README.md` and `AGENTS.md` (`CLAUDE.md` and `GEMINI.md` import `AGENTS.md` via `@AGENTS.md`); one short `README.md` per `/crates/` category, crate, `/engine/` and `/native/`; all deeper guides inside `/documentation/`. Never place prose Markdown files inside Rust module directories or `/engine/`.
- **Filenames and headers:** Files inside `/documentation/` (other than `README.md`) use `snake_case`. Every documentation page declares `**Status:** live` (or `**Status:** frozen record` for immutable historical records) near the top.
- **Links and commands:** All internal Markdown links are repository-absolute starting at `/` (for example `/documentation/roadmap.md#claim-list`). Backticked `rebyte` and `cargo xtask` commands must match live subcommands verified by `doc-links`.

## Python Policy

All compilation, verification, agent harnesses, telemetry, and status tooling live in Rust under `/crates/`. If a future standalone Python script is needed for offline work that does not duplicate any `rebyte` or `cargo xtask` capability (for example an ad-hoc Ghidra export helper), place it under `/scripts/` rather than `/crates/` or repo root (`repository_laws::no-duplicate-tooling`).
