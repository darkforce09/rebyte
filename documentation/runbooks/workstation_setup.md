# Workstation Setup

**Status:** live

**Audience / Trigger:** Once per new machine or clean checkout on Linux or Windows before running `rebyte`.

## Prerequisites

- Rust `1.100.0` installed via `rustup` (`/rust-toolchain.toml` pins the toolchain and installs `rustfmt` and `clippy`), plus `cmake` and a C compiler for building `unicorn-engine-sys`.
- On Windows: MSVC runs natively (`cl.exe` / `undname.exe` from Visual Studio / Build Tools). Windows SDK headers under `Windows Kits\10\Include` are picked up automatically.
- On Linux: host Wine 9 or newer (`wine --version` works from the `agents` container). Verify Track L2 vendor libraries also use `.rebyte/tools/msvc/Windows Kits/10/Include/<version>/{ucrt,shared,um,winrt}` when present.
- Pinned inputs: `arma3_x64.exe` (build `2.22.0.154103`) and the shared Ghidra export folder `arma3_x64/`. Place them under `.workstation/reference/engine/` and `.workstation/reference/decompiled/arma3_x64/` for local auto-detection (adjacent `a3-rust` checkouts are also auto-detected as a fallback).

## Steps

1. Build `rebyte` (includes the native UI by default) and `rebyte-report` sequentially with bounded parallelism:
   ```bash
   CARGO_BUILD_JOBS=4 cargo build --locked --release -p rebyte
   CARGO_BUILD_JOBS=4 cargo build --locked --release -p rebyte_report
   export PATH="$PWD/target/release:$PATH"
   ```
   Optionally run `CARGO_BUILD_JOBS=2 cargo xtask package` (or `cargo xtask package ui`) to stage `rebyte` and `rebyte-report` into `.rebyte/bin/`.
2. Initialize `.rebyte/` (`config/`, `db/`, `tools/`, `logs/`, `run/`, `cache/`, `trials/`, `tmp/` — never modifying `bin/`) and verify all 6 SHA-256 pins against the pins in the operation log:
   ```bash
   rebyte setup --accept-msvc-license [--owner Sam|David] [--engine <exe_dir>] [--export <export_dir>]
   ```
   `--accept-msvc-license` allows downloading pinned MSVC 14.43 via `.rebyte/tools/msvc-wine/vsdownload.py` (using download cache `.rebyte/cache/msvc-download/`) if it is not yet installed under `.rebyte/tools/msvc/`. Every output line must read `ok`; stop immediately if any line reports `WRONG`.
3. Verify the clone and install the git hooks (status SVGs and the `Rebyte-Data:` commit trailer):
   ```bash
   RAYON_NUM_THREADS=4 rebyte --compile-jobs 4 verify --selftest
   cargo xtask install-hooks
   ```

## Expected Result

- `.rebyte/config/config.json` and `.rebyte/db/analysis.db` exist and are gitignored (any legacy `.workstation/rebyte/` or flat `.workstation/` DBs/configs are migrated non-destructively and left intact as backups; legacy `.workstation/msvc/` is moved into `.rebyte/tools/msvc/` automatically).
- `.git/hooks/pre-commit` and `.git/hooks/prepare-commit-msg` are executable and legacy `core.hooksPath` is unset.
- `rebyte status` prints the full 68,013-function ledger.

## Failure Modes

- **Wine missing on Linux**: ensure `wine --version` resolves on the host before invoking `cl.exe`.
- **Pin mismatch (`WRONG`)**: point `--engine` and `--export` to the exact `2.22.0.154103` executable and export matching the pins in the operation log.
