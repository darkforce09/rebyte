//! Instruction execution handlers and lazy x86-64 RFLAGS evaluation for `FastVM`.

pub(in crate::engines::emulator::fast_vm) mod exec_bit;
pub(in crate::engines::emulator::fast_vm) mod exec_int;
pub(in crate::engines::emulator::fast_vm) mod exec_mul_div;
pub(in crate::engines::emulator::fast_vm) mod exec_sse;
pub(in crate::engines::emulator::fast_vm) mod exec_sse_cvt;
pub(in crate::engines::emulator::fast_vm) mod exec_sse_int;
pub(in crate::engines::emulator::fast_vm) mod flags;
