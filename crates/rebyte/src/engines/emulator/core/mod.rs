//! Core Unicorn emulator lifecycle, address-space layout, per-run state, and run execution.

pub mod fast_hash;
pub mod memory_map;
pub mod overrides;
pub(in crate::engines::emulator) mod registers;
mod run_cleanup;
mod run_one;
pub mod run_result;
pub(in crate::engines::emulator) mod run_setup;
pub(in crate::engines::emulator) mod run_state;
pub(in crate::engines::emulator) mod stand_in_logic;
pub mod vm;
