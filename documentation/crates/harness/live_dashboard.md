# Live Dashboard and Telemetry

**Status:** live

Real-time observability splits cleanly between [rebyte_core](/crates/rebyte_core/README.md) (`telemetry`) and [rebyte_ui](/crates/rebyte_ui/README.md).

## Data Flow

- **Worktree-aware resolution:** `dashboard_telemetry::paths::resolve` uses `workspace_layout::active_engine_checkout` so active linked worktrees under `.worktrees/` automatically surface in the snapshot while reading shared `.rebyte/` state and operation-log claims.
- **Debounced incremental sync (`watch`):** Watches `.rebyte/trials/`, compile-status ticks, and emulator-status ticks via `rebyte daemon` IPC and `state.db`.
- **Snapshot projection (`snapshot`, `index`):** Aggregates exact progress counters, size-band open/done totals, USD spend estimates (`unit_recipe::phases::estimate_band_usd`), active/recent tries (`activity`), and per-area/per-class drill-down views.
- **Consumers:** `rebyte ui` renders live GPU panels over this stream on desktop; `rebyte watch` (and `rebyte watch --once`) emit machine-readable JSON snapshots to stdout for scripts and terminal inspection.
