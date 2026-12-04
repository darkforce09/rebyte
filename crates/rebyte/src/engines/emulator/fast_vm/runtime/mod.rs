//! `FastVM` execution runtime: CPU register file, zero-syscall memory model, Win64 setup,
//! stand-in call adapter, monomorphized run loop, trace checkpoints, and backward dataflow slicer.

pub(in crate::engines::emulator::fast_vm) mod checkpoints;
pub(in crate::engines::emulator::fast_vm) mod cpu;
pub(in crate::engines::emulator) mod dataflow;
mod limits;
pub(in crate::engines::emulator::fast_vm) mod memory;
mod memory_slow;
pub(in crate::engines::emulator::fast_vm) mod run;
pub(in crate::engines::emulator::fast_vm) mod setup;
pub(in crate::engines::emulator::fast_vm) mod stand_in;
