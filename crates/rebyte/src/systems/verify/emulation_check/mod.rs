//! Differential 5,000-seed emulation checks, verdict caching, and divergence reporting.

pub mod divergence;
pub mod runner;

#[cfg(test)]
mod tests;

pub use divergence::{
    build_divergence, diagnose_single_seed, format_divergence, format_divergence_with_options,
};
pub use runner::report;
pub(crate) use runner::{
    CoverageTracker, RunAccumulator, SeedContext, SeedOutcome, checker_digest_hex, count_seeding,
    eval_seed_with_overrides, indirect_hints_from_calls,
};
pub use runner::{
    Divergence, DivergenceKind, Options, ProgressCallback, Report, STRICT_FLOAT_BANK_SEEDS, Target,
    bank_seed_overrides, check, differences, differences_with_options, fingerprint,
    fingerprint_with_strict, handed_objects,
};
