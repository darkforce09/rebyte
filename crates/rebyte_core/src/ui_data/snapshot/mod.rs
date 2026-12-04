//! Daemon-driven live activity models and zero-disk-walk progress snapshot calculation.

pub mod live_status;
pub mod progress_snapshot;

pub use live_status::{
    ActiveUnit, AttemptStep, CompileEntry, DoneUnit, EmuEntry, LiveStatus, SourceUnit, source_unit,
};
pub use progress_snapshot::{
    AreaStat, BandAreaRow, CallsSummary, Overall, PhaseStat, Snapshot, apply_live, band_area_rows,
    collect, collect_with_live,
};
