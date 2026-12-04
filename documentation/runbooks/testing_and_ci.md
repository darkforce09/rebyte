# Testing and CI

**Status:** live

**Audience / Trigger:** Deciding what to build or test after a change, and maintaining the hooks or `.github/workflows/`.

## What to run locally

Run the narrowest check that covers the change, once:

| Change | Run |
|---|---|
| Rust code in one crate | `CARGO_BUILD_JOBS=4 RUST_TEST_THREADS=4 cargo test --locked -p <crate> <filter>`, then before committing `cargo fmt --all -- --check` and `CARGO_BUILD_JOBS=4 cargo clippy --locked -p <crate> -- -D warnings` |
| `crates/rebyte/src/systems/verify/` or `crates/rebyte/src/engines/emulator/` | Also `CARGO_BUILD_JOBS=4 cargo build --locked --release -p rebyte` and `./target/release/rebyte verify --selftest` (Law 3) |
| `rebyte_ui` or `#[cfg(feature = "ui")]` code | Also `CARGO_BUILD_JOBS=4 cargo check --locked -p rebyte --no-default-features` |
| Modules or public symbols moved | `CARGO_BUILD_JOBS=4 cargo xtask code-map` |
| Documentation only | `cargo xtask check laws --only doc-links folder-readme` |
| Reconstructed C++ under `engine/` | Nothing extra: `rebyte` verifies what it accepts |

The full workspace gate, `cargo xtask check all` (fmt, clippy, test, laws, code-map), is CI's job. Run it locally only when asked. `xtask` sets `CARGO_BUILD_JOBS=4` and `RUST_TEST_THREADS=4` when they are unset.

## Live checks against the game binary

Workspace tests use synthetic COFFs and PE headers. A checker or compiler change that needs the real executable is checked with the release binary against the pinned assets in `.rebyte/`, for example:

```bash
./target/release/rebyte verify --selftest
./target/release/rebyte verify --jobs 4 hovercraftx thingx uav tankorcar SuppressCache
```

## Git hooks

`cargo xtask install-hooks` clears a legacy `core.hooksPath` and writes two hooks, shared by every worktree. They find binaries in `target/release/`, `.rebyte/bin/` or `PATH`, and never compile:

- `pre-commit` redraws `/documentation/status/status-*.svg` with `rebyte-report` when the data state (`rebyte data id`), the staged `engine/` tree or the pictures changed since this checkout last drew them, and stages them. Without a built `rebyte-report` it prints a warning and skips the redraw.
- `prepare-commit-msg` runs `rebyte data mark` and adds `Rebyte-Data: <id>` to the message, replacing an older trailer on amend, rebase or cherry-pick. `rebyte run --commit` adds the same trailer itself.

To see the pictures a commit was drawn from: `rebyte data at <id from its Rebyte-Data: trailer> --out <file>.db`, then `rebyte-report --db <file>.db <dir>`.

## CI

Two workflows run on GitHub-hosted machines with fixtures only; project data never reaches CI:

- [ci.yml](/.github/workflows/ci.yml), on every push to `main` and every pull request: `fmt`, `laws`, `code-map` on Ubuntu.
- [rust.yml](/.github/workflows/rust.yml), only when Rust sources or build settings change: `clippy` and `test` on `ubuntu-24.04` and `windows-2022`.
