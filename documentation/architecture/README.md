# Architecture

**Status:** live

Architectural design records for the `a3-cpp` repository layout, Cargo crate graph, and binary boundaries.

- [Code Map](/documentation/architecture/code_map.md): Generated module map and per-module symbol indexes for every workspace crate.
- [Workspace Layout](/documentation/architecture/workspace_layout.md): Top-level directories, Cargo categories, tiering, and ownership boundaries.
- [Tooling Architecture](/documentation/architecture/tooling_architecture.md): How `rebyte`, `rebyte ui`, `rebyte watch`, and `cargo xtask` divide responsibilities and share core crates.
- [MSVC 14.43 Back-End Rules](/documentation/architecture/msvc_14_43_backend_rules.md): Verified scheduling, register-allocation, spill-renaming, frame-packing and float-fold rules of the pinned compiler back end, each with the `rebyte c2` command that shows it.
- [Scheduler Measurements](/documentation/architecture/scheduler_measurements.md): Empirical 4-worktree resource profile, confirmed Phase 3 global scheduler and `systemd` thresholds, and post-refactor performance optimization leads.
