# Documentation Index

**Status:** live

Human documentation for `a3-cpp` lives under `/documentation/`. All files use `snake_case` naming (except `README.md`), carry an explicit `**Status:**` header, and use repository-absolute links.

## Authority Ladder

When two sources disagree, precedence flows top to bottom:

1. Pinned executable behavior (`arma3_x64.exe` verified by `rebyte verify` against the pins in the operation log).
2. Static repository laws and automated checks (`cargo xtask check all`).
3. Contributor project laws, ECS architecture, and shared header rules ([AGENTS.md](/AGENTS.md), `/documentation/roadmap.md`).
4. Architecture specs, subsystem docs, and standards in `/documentation/`.
5. Crate and category `README.md` summaries under `/crates/`.

## Sections

- [Roadmap & Claim List](/documentation/roadmap.md): Reconstruction tracks, M5 benchmark findings, shared-header queue, and area/library ownership.
- [Plans](/documentation/plans/README.md): Frozen multi-phase execution specifications and per-session handoff progress trackers.
- [Architecture](/documentation/architecture/README.md): Workspace directory layout, crate tiering, and internal tool composition.
- [Crates](/documentation/crates/README.md): Design deep-dives for verification, agent harness, and telemetry subsystems.
- [Runbooks](/documentation/runbooks/README.md): Step-by-step operational procedures for setup, daily work, sweeps, and local testing.
- [Standards](/documentation/standards/README.md): Coding, documentation, crate boundary, testing rules, and document templates.
- [Glossary](/documentation/glossary/README.md): Canonical project terms across binary analysis, verification, and reconstruction.
- [Known Bugs](/documentation/known_bugs/README.md): Registry for tracked tooling and verification issues.
