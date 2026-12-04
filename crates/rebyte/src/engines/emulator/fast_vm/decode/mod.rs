//! One-time `iced-x86` decoding into the compact pre-decoded `FastVM` IR.

mod decode_sse;
pub(in crate::engines::emulator::fast_vm) mod decoder;
pub(in crate::engines::emulator::fast_vm) mod ir;
