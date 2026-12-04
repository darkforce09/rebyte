//! Hybrid x86-64 emulator: pure-Rust `FastVM` with lazy zero-syscall Unicorn 2.1.5 fallback.

pub mod core;
pub(in crate::engines::emulator) mod fast_vm;
pub mod hooks;
pub mod seeded_values;

#[cfg(test)]
mod tests;

pub use core::fast_hash::{FastMap, FastSet, FastU64BuildHasher, FastU64Hasher, WriteMap};
pub use core::memory_map::{
    BLOCK_LIMIT, ENTRY_RSP, FETCHED_PAGE_LIMIT, LAZY_MAPPED, LAZY_PAGE_LIMIT, PAGE, SENTINEL,
    STACK_LOW, STACK_SIZE, STACK_TOP, UNSERVED_PAGE, is_overridable_mem,
};
pub use core::overrides::{
    CallOverride, CellWrite, IndirectHint, OutField, Overrides, ValueSourceBias,
};
pub use core::run_result::{
    Call, CallReturn, ExecTraceStep, HangHotLoop, InputArg, ReadEvent, RegionCheckpoint, Run,
    RunSpec, Status, TRACE_STEP_LIMIT, TracedRun, WriteEvent,
};
pub use core::vm::Emulator;
pub use fast_vm::dataflow::{SliceTarget, backward_slice_steps};
