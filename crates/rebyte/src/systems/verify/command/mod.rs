//! Unit verification command (`verify`), `--changed` selection, `--update` settlement, and reopening.

mod changed_units;
mod check_unit;
mod custom_sources;
mod float_audit;
mod reopen;
mod run;
mod settle;
mod source_block;

#[cfg(test)]
mod tests;

pub use changed_units::{changed_repo_paths, filter_changed_units, parse_porcelain_z};
pub use check_unit::{Line, broken_by_time, check_loaded_unit};
pub use float_audit::{FloatAuditReport, FloatAuditRow, replace_fp_fast_with_precise};
pub use reopen::{Reopened, Updated};
pub use run::{RETRY_FACTOR, VerifyOptions, run};
pub use settle::{Settle, settle};
pub use source_block::{without_block, without_definition};
