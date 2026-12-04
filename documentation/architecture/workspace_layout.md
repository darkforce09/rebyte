# Workspace Layout

**Status:** live

`a3-cpp` separates Rust tooling (`/crates/`), reconstructed C++ corpus (`/engine/`), machine ledgers and pins (`/data/`), and documentation (`/documentation/`) under one root Cargo workspace anchored by `.repository_root`.

## Top-Level Directories

| Directory | Purpose |
|---|---|
| `/crates/` | Virtual Rust workspace (12 crates organized into 5 category directories) |
| `/engine/` | Reconstructed C++ translation units (`src/`), headers (`include/`), shared `/engine/include/engine/`, and per-unit function recipes (`units/`) |
| `/native/` | Native C and MASM that `rebyte` builds with the pinned MSVC, outside Cargo: the `c2.dll` proxy and hook engine for `rebyte c2` |
| `/data/` | Checked-in SHA-256 executable/compiler pins, claim ranges, signed waivers, and planted selftest bugs |
| `/documentation/` | Canonical project roadmap, architecture docs, crate guides, runbooks, standards, glossary, known bugs, and status SVGs |
| `/scripts/` | Policy-designated location for any future non-overlapping helper scripts (absent unless earned) |
| `.rebyte/` | Gitignored self-contained Rebyte installation and runtime state (`bin/`, `config/`, `db/`, `tools/`, `logs/`, `run/`, `cache/`, `trials/`, `tmp/`) |
| `.workstation/` | Gitignored contributor and agent development scratch (ad-hoc scripts, vendor source downloads, manual backups, experiments; never written by `rebyte`) |
| `.worktrees/` | Gitignored per-area / per-phase linked git worktrees sharing the main checkout's `.rebyte/` |

## `.rebyte/` Machine-Local Layout

Everything `rebyte` installs and uses at runtime lives strictly under `<main_checkout>/.rebyte/`:

- `bin/` — staged release binaries (`rebyte`, `rebyte-report`, optional Linux AppImage) installed by `cargo xtask package` and checked by `.git/hooks/pre-commit` (never modified by `rebyte setup`)
- `config/` — unified `config.json` (`0600` on Unix when secrets are present), `pipeline.json` (model ladders), `peer.key`, and `peer.json`
- `db/` — `state.db` (the signed operation log), `cache.db` (rebuildable caches), `telemetry.db` (model calls, jobs and call texts), and read-only `analysis.db` (Ghidra export), each with `-wal`/`-shm`
- `tools/` — managed external toolchains invoked by `rebyte`: `msvc/` (pinned MSVC 14.43 + Windows Kits SDK), `msvc-wine/` (`vsdownload.py`), `wine/{default,shards/}` (consolidated Linux Wine prefixes), `ghidra/` (optional local Ghidra), and `jdk/` (bundled JDK for headless Ghidra)
- `logs/` — `rebyte`-emitted logs only (`daemon.log` and one `job-<id>.log` per daemon job)
- `run/` — live daemon IPC socket (`daemon.sock`), instance lock (`daemon.lock`), startup lock (`daemon.start.lock`), migration lock (`migrate.lock`), and `peer_status.json`
- `cache/` — rebuildable performance caches safe to wipe anytime: `objs/` (content-addressed `.obj` cache), `pch/` (precompiled headers), `msvc-download/` (installer download cache), and `ghidra-bridge/` (headless Ghidra decompile script & transient projects)
- `trials/` — per-function reconstruction attempt folders and agent `stuck_note.md` (`<area>/<stem>/<addr>/`, `_l0_batch/`; a stem over 40 characters is shortened to its first 12, `-`, and 8 hex digits of its SHA-256, so the paths inside a try stay under the 260 characters MSVC opens on Windows)
- `tmp/` — strictly ephemeral per-invocation scratch auto-cleaned by `rebyte`: `compile/` (scratch `.obj` & `/MP` batch dirs), `call-cwd/` (empty sandbox cwd for CLI LLM subprocesses), `selftest/` (`rebyte verify --selftest`), and `http/` (ephemeral `0600` `curl -K` header configs & `llm ping`)

## Crate Categories and Tiers

Dependencies flow strictly downward from higher tiers to lower tiers and across permitted categories only:

1. `/crates/foundation/` (`workspace_layout` tier 0; `unit_recipe`, `msvc_compiler` tier 1): Root discovery, canonical path resolution, TSV/JSON recipe stores, sweep bands, and compiler invocation.
2. `/crates/verification/` (`binary_analysis` tier 1; `equivalence_checker` tier 2): PE/COFF/Capstone decoding and Unicorn x86_64 execution equivalence, coverage seeding, waivers, library matching, and row splitting.
3. `/crates/harness/` (`dashboard_telemetry` tier 2; `agent_harness`, `dashboard_ui` tier 3; `sweep_orchestrator` tier 4): LLM callers, L0–L3 agents, phased size-band orchestration, and live telemetry/GUI monitoring.
4. `/crates/application/` (`a3_cli` tier 5): Unified `rebyte` CLI binary wiring together all user-facing commands.
5. `/crates/maintenance/` (`repository_laws` tier 1; `xtask` tier 2): Static architectural/documentation checks, git hook installation, and dashboard packaging.

See [Crate Boundary Rules](/documentation/standards/crate_boundary_rules.md) for the enforced dependency matrix and external-crate firewalls.
