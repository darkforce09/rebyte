//! Unicorn memory-fault, write, trace-read, basic-block, lazy-page, and stand-in call hooks.

pub(in crate::engines::emulator) mod access_hooks;
pub(in crate::engines::emulator) mod lazy_pages;
pub(in crate::engines::emulator) mod stand_in_calls;
