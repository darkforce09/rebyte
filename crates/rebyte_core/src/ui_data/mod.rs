//! Read-only SQLite unit/call index, incremental synchronization, and zero-disk progress snapshots
//! for `rebyte watch` and `rebyte_ui`.

pub mod index;
pub mod snapshot;
pub mod sync;

pub use index::{
    AreaOverview, CallIndex, CallRow, ClassInfo, FunctionInfo, RecentCall, TryInfo, UiIndex,
    UnitIndex, UnitRowRef, hex_contains,
};
pub use snapshot::{
    ActiveUnit, AreaStat, AttemptStep, BandAreaRow, CallsSummary, CompileEntry, DoneUnit, EmuEntry,
    LiveStatus, Overall, PhaseStat, Snapshot, SourceUnit,
};
pub use sync::{CheckoutPaths, IndexSync, SyncReport, WatchUpdate, subscribe_watch};
