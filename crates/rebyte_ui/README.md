# rebyte_ui

Native Iced live progress dashboard library (`zone = "crates"`, `role = "ui"`), linked into the single `rebyte` binary behind the default `ui` feature (`rebyte ui`).

- Sole owner of `iced` in the workspace; `iced` types never cross the public crate boundary.
- Strict unidirectional ECS UI flow: `theme/` (pure palettes, styles, per-state `AreaHues`) → `state/` (data models, background snapshot refresh, daemon-driven `LiveWork`, pre-sorted `LiveViewCache`, zero-I/O `Tick`) → `panels/` (pure read-only renderer).
- Exposes `rebyte_ui::run(repo: PathBuf, worktree: Option<String>) -> Result<(), rebyte_core::Error>`.
- Isolated from `crates/rebyte`, `unicorn-engine`, and `capstone`.
