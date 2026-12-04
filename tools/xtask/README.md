# xtask

**Role:** repo-tool

Self-contained developer and CI task runner (`cargo xtask`) with zero dependencies on `/crates/`. Exposes `check <fmt|clippy|test|code-map|laws|links|all>`, `code-map`, `install-hooks`, `package [ui]`, and `help` with bounded default build parallelism via `src/commands/`, `src/code_map/`, and embedded static repository law checkers (`src/laws/`). `install-hooks` writes the `pre-commit` hook (redraws the pictures with an already built `rebyte-report` when the data state, the staged `engine/` tree or the pictures changed; it never compiles) and the `prepare-commit-msg` hook (adds the `Rebyte-Data:` trailer).

## Laws

- `crate-tiers` — enforces crate zones, roles, and dependency firewalls.
- `crate-anatomy` — checks crate manifests, READMEs, and workspace inheritance.
- `module-layout` — enforces strict branch-vs-leaf folder structure across every crate, forbids `foo.rs` beside `foo/`, and requires `mod.rs` in every folder under `src/`.
- `test-file-reachability` — verifies every `tests.rs` and nested `tests/` file is wired into its crate.
- `history-residue` — rejects retired migration and legacy-tool tokens in live code and docs.
- `no-duplicate-tooling` — forbids `.py`/`.sh` scripts inside `crates/` and `tools/`.
- `central-env-config` — forbids direct `std::env::var` / `std::env::var_os` reads in production code outside `rebyte_core/src/resources/config/env.rs` and its minimal explicit allowlist.
- `no-loose-state-files` — forbids re-introducing `roadmap.md` scraping or loose `.workstation/` config/state files outside `rebyte_core/src/resources/config/legacy.rs`.
- `no-tracked-data-files` — forbids any tracked `*.json`, `*.jsonl` or `*.tsv` file; project data lives in the operation log.
- `file-length` — fails as a hard error on production Rust files over 500 lines and test files over 1,000 lines.
- `folder-readme` — requires a `README.md` in governed source and documentation folders.
- `doc-links` — validates Markdown links, anchors, and documented CLI subcommands.
