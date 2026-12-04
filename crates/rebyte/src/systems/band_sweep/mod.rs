//! Size-band sweeps across engine areas: band progress summaries, model-loop execution,
//! `wineserver -p` warmup, per-band auto-commit, and closing verification.

mod progress_table;
mod skipped_functions;

#[cfg(test)]
mod tests;

use clap::Args;
use clap::builder::RangedU64ValueParser;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::engines::llm::catalog::{Ladder, LadderSelection};
use crate::engines::llm::stop_rules;
use crate::engines::msvc;
use crate::systems::model_loop;
use crate::systems::selection::Selection;
use crate::systems::verify::command as verify;

pub use progress_table::{BandStats, Snapshot, collect_snapshot, render_table, show_table};
pub use rebyte_core::size_bands::{
    SizeBand, estimate_band_usd, sequence, size_band, size_band_groups, size_band_ids, size_bands,
};
pub use skipped_functions::skipped_addresses;

/// Arguments of `rebyte sweep`, parsed by clap and carried unchanged as the job's parameters.
#[derive(Args, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SweepArgs {
    /// `list` or a phase/group to run.
    #[arg(value_parser = parse_sweep_phase, default_value = "list")]
    pub phase: String,
    /// Units worked at the same time.
    #[arg(long, value_name = "N", default_value_t = 20, value_parser = RangedU64ValueParser::<usize>::new().range(1..))]
    pub jobs: usize,
    /// Functions worked in parallel inside one unit.
    #[arg(long, value_name = "N", default_value_t = 1, value_parser = RangedU64ValueParser::<usize>::new().range(1..))]
    pub unit_jobs: usize,
    #[command(flatten)]
    #[serde(flatten)]
    pub ladder: LadderSelection,
    /// Stop starting new work after this long.
    #[arg(long)]
    pub hours: Option<f64>,
    /// Stop after this many output tokens.
    #[arg(long)]
    pub token_budget: Option<u64>,
    /// Do not auto-commit each area at the end of a phase.
    #[arg(long)]
    pub no_commit: bool,
    /// Skip full `verify` at the end of a phase.
    #[arg(long)]
    pub no_verify: bool,
}

impl SweepArgs {
    /// The sweep these arguments describe, its ladder checked against the catalog.
    pub fn options(&self) -> Result<SweepOptions, Error> {
        Ok(SweepOptions {
            phase: self.phase.clone(),
            jobs: self.jobs,
            unit_jobs: self.unit_jobs,
            ladder: self.ladder.resolve_active()?,
            hours: self.hours,
            token_budget: self.token_budget,
            no_commit: self.no_commit,
            no_verify: self.no_verify,
        })
    }
}

/// Validates a phase or group name against the configured size bands.
fn parse_sweep_phase(text: &str) -> Result<String, String> {
    let mut valid = vec!["list".to_string()];
    valid.extend(size_band_ids());
    valid.extend(size_band_groups().into_iter().map(|group| group.id));
    if valid.iter().any(|candidate| candidate == text) {
        Ok(text.to_string())
    } else {
        Err(format!(
            "unknown sweep phase `{text}` (expected one of: {})",
            valid.join(", ")
        ))
    }
}

/// Options for running the `sweep` command across one size band or compound band group.
#[derive(Debug, Clone)]
pub struct SweepOptions {
    pub phase: String,
    pub jobs: usize,
    pub unit_jobs: usize,
    pub ladder: Ladder,
    pub hours: Option<f64>,
    pub token_budget: Option<u64>,
    pub no_commit: bool,
    pub no_verify: bool,
}

/// Keeps a persistent wineserver running on Linux so concurrent workers do not cold-start Wine.
pub fn warm_wineserver() -> Result<(), Error> {
    msvc::warm_wineserver()
}

/// Runs `rebyte sweep` across the requested size band or group.
pub fn run(options: &SweepOptions) -> Result<i32, Error> {
    if options.phase == "list" {
        return show_table();
    }
    let planned = sequence(&options.phase);
    warm_wineserver()?;
    let deadline = options
        .hours
        .map(|h| stop_rules::now_seconds() + h * 3600.0);
    let calls_offset = stop_rules::current_call_id()?;
    for band_id in &planned {
        if rebyte_core::job_context::is_stop_requested() {
            break;
        }
        let reason = stop_rules::stopped(deadline, options.token_budget, calls_offset)?;
        if !reason.is_empty() {
            rebyte_core::job_context::emit_stdout(format!(
                "stopped before phase {band_id}: {reason}"
            ));
            return Ok(3);
        }
        let Some(found) = size_band(band_id) else {
            return Err(Error::Service(format!("unknown sweep phase `{band_id}`")));
        };
        rebyte_core::job_context::emit_stdout(format!(
            "\n=== Starting phase {band_id}: {} ===",
            found.description
        ));
        let run_names = if found.all_engine {
            vec!["all-engine".to_string()]
        } else {
            found.areas.clone()
        };
        let rc = model_loop::run(&model_loop::RunOptions {
            selection: Selection {
                names: run_names,
                min_bytes: Some(found.min_bytes),
                max_bytes: Some(found.max_bytes),
                ..Selection::default()
            },
            from_step: 1,
            jobs: options.jobs,
            unit_jobs: options.unit_jobs.max(1),
            ladder: options.ladder.clone(),
            agent: false,
            hours: options.hours,
            token_budget: options.token_budget,
            deadline,
            calls_offset: Some(calls_offset),
            commit: !options.no_commit,
            prior_summaries: model_loop::PriorSummaries::default(),
        })?;
        if !options.no_verify {
            rebyte_core::job_context::emit_stdout(format!(
                "--- Verifying after phase {band_id} ---"
            ));
            let names: Vec<String> = if found.all_engine {
                Vec::new()
            } else {
                found.areas.clone()
            };
            let v_rc = verify::run(
                &names,
                &verify::VerifyOptions {
                    jobs: options.jobs.clamp(1, 8),
                    ..Default::default()
                },
            )?;
            if v_rc != 0 {
                rebyte_core::job_context::emit_stdout(format!(
                    "verification failed after phase {band_id} (exit {v_rc}); stopping sweep."
                ));
                return Ok(v_rc);
            }
        }
        if rc != 0 {
            return Ok(rc);
        }
    }
    Ok(0)
}
