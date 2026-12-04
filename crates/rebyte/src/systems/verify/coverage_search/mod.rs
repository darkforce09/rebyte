//! Coverage search engine that seeks seeds and overrides reaching uncovered branches.

mod batch;
mod call_writes;
mod candidate_report;
mod concolic;
mod explain;
mod last_stage;
mod pointer_mutations;
mod refill;
mod repairs;
mod search;
mod search_stages;
mod switch_cases;
mod targeted_mutations;
mod trial_inputs;
mod trial_solver;
mod valid_seed_boost;
mod way_back;
mod way_mend;
mod way_moves;
mod way_search;

pub(crate) use search::{CoverageOutcome, GuidedDiff, improve_coverage};
pub(crate) use valid_seed_boost::boost_valid_runs;

#[cfg(test)]
mod tests;
