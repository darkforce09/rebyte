//! Reads the original executable and compiled object files, links rebuilt functions for
//! emulation, compares bytes, recovers call signatures, and disassembles x86-64 machine code.

pub mod byte_compare;
pub mod call_sites;
pub mod constant_guard;
pub mod disasm;
pub mod object_file;
pub mod orig_image;
pub mod recomp_link;
pub mod signature;
