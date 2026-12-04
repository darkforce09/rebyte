//! Traces the MSVC back end (`c2.dll`) during a real compile: staged proxy toolchain, public
//! symbols, safety-checked hook planning, traced compiles with an object-identity guard, and log
//! decoding. The in-process hook engine itself is native code in `/native/c2trace/`.

pub mod hooks;
pub mod layout;
pub mod log;
pub mod run;
pub mod staging;
pub mod symbols;
