# Testing Standard

**Status:** live

## Unit and Integration Tests

- Every `tests.rs` inside a crate `src/` tree must be wired via `mod tests;` from its owning module (`test-file-reachability`).
- Every `.rs` file inside a crate `tests/` directory must be a Cargo integration target or included via `mod` from one.
- Keep unit tests self-contained using synthetic PE/COFF fixtures and `tempfile::tempdir()` (never write test artifacts under `~`, `~/.cache`, or host `/tmp` when working on `.rebyte/` or `.workstation/` fixtures).
- Tests requiring external proprietary assets (`arma3_x64.exe`, Ghidra export, MSVC 14.43) carry `#[ignore = "..."]` so `cargo test --locked --workspace` runs offline without external state.

## Static and Live Verification

- Always verify workspace builds and checks with bounded parallelism (`CARGO_BUILD_JOBS=6`).
- Any edit to `/crates/verification/*` requires running `rebyte verify --selftest` (planted bugs are `bug.add` operations in the log) plus targeted `rebyte verify` checks on reconstructed classes before merging.
- Helper functions inside `tests/*.rs` integration suites use `.expect("invariant")` rather than `.unwrap()`, matching `clippy::unwrap_used = "warn"`.
