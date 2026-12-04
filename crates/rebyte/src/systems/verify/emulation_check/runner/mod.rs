//! Core emulation-check execution: linking, cache keys, seeded loops, diffing, and reports.

pub(super) mod cache_key;
mod check;
mod coverage_tracker;
mod digest_sources;
mod emulation_threads;
pub(super) mod float_bank;
pub(super) mod orig_cache;
pub mod report;
mod run_accumulator;
pub(super) mod run_diff;
pub(super) mod seed_eval;
mod seed_loop;
mod seed_trace;
mod verdict_record;

pub(crate) use cache_key::checker_digest_hex;
pub(super) use check::resolve_signatures;
pub use check::{check, handed_objects};
pub(crate) use coverage_tracker::CoverageTracker;
pub use float_bank::{STRICT_FLOAT_BANK_SEEDS, bank_seed_overrides};
pub use report::{Divergence, DivergenceKind, Options, ProgressCallback, Report, Target};
pub(crate) use run_accumulator::RunAccumulator;
pub use run_diff::{differences, differences_with_options};
pub(crate) use seed_eval::{
    SeedContext, SeedOutcome, count_seeding, eval_seed_with_overrides, indirect_hints_from_calls,
};
pub use verdict_record::{fingerprint, fingerprint_with_strict};
