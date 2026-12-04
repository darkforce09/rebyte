# doctor

Workstation and repository health diagnostic system (`rebyte doctor [--json] [--fix-stale]`).

## Modules

- `mod.rs`: `DoctorArgs` clap definition, structured `DoctorReport`, and top-level `run` command.
- `checks.rs`: Individual health checks covering mandatory Kuna (`require_kuna_for`), pinned MSVC 14.43, 4-DB split integrity, running daemon build-ID match, Law 4 workspace hygiene, and stale `review` reconciliation (`--fix-stale` via `verify --update`).
