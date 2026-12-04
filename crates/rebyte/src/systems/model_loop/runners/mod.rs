//! Serial and parallel function/unit runners, shared escalation loop, batch orchestration, and area commits.

mod attempt_loop;
mod attempt_stages;
mod attempt_types;
mod best_of_n;
mod commit_area;
mod function_parallel;
mod function_serial;
mod parallel_functions;
mod run;
mod staged_waves;
mod unit_run;

pub use commit_area::commit_area;
#[cfg(test)]
pub(super) use commit_area::commit_area_with_message;
pub use function_serial::work_function;
pub use parallel_functions::dependency_layers;
#[cfg(test)]
pub(super) use parallel_functions::merge_headers_three_way;
pub use run::run;
#[cfg(test)]
pub(super) use staged_waves::partition_waves;
pub use unit_run::work_unit;
