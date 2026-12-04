//! Equivalence verification system: shared check types, library verification, emulation checks, coverage search, signed waivers, unit judgement, `verify`, and `selftest`.

pub mod check_types;
pub mod command;
pub mod coverage_search;
pub mod emulation_check;
pub mod library_check;
pub mod non_code;
pub mod objdiff;
#[cfg(test)]
mod search_cases;
pub mod selftest;
pub mod service;
pub mod unit_check;
pub mod waiver;

pub(crate) use emulation_check::checker_digest_hex;
pub use emulation_check::{Options, Report, Target, check};
