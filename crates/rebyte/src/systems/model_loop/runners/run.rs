//! Entry point for running the model loop across named areas and classes.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::super::state::{
    Job, JobOptions, RunOptions, bump_worker_warm_epoch, sort_units_by_yield,
};
use super::commit_area::commit_area;
use super::staged_waves::run_staged_waves;
use super::unit_run::work_unit;
use crate::engines::llm::example_retrieval as embeddings;
use crate::engines::llm::stop_rules::{current_call_id, now_seconds, stopped_for};
use crate::engines::llm::work_files::work_dir;
use crate::runtime::quota_outage;
use crate::runtime::worker_pool::{self, WorkerOutcome};
use crate::systems::selection::{Picked, RUN_DEFAULTS};
use crate::systems::{claims, pattern_generator};
use rebyte_core::job_context::StageSwitches;
use rebyte_core::number_text::head;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Runs the model loop over the named areas and classes, returning exit code `0`, `1`, `2`, or `3`.
/// The ladder's pattern and check switches apply to everything the run does. When the
/// ladder has `staged_waves` on and the run starts at the first step, splits multi-step ladders into Wave 1
/// (fast pass across all units, zero HOL blocking) -> clone cascade -> Wave 2 (escalation pass).
pub fn run(options: &RunOptions) -> Result<i32, crate::Error> {
    let stages = StageSwitches {
        pattern: options.ladder.pattern,
        checks: options.ladder.checks,
    };
    rebyte_core::job_context::with_stage_switches(stages, || {
        let picked = options.selection.resolve(RUN_DEFAULTS)?;
        if options.ladder.staged_waves && options.from_step == 1 {
            return run_staged_waves(options, &picked);
        }
        run_single_pass(options, &picked)
    })
}

pub(super) fn run_single_pass(options: &RunOptions, picked: &Picked) -> Result<i32, crate::Error> {
    if picked.units.is_empty() {
        rebyte_core::job_context::emit_stdout(format!(
            "no area or class named {}",
            options.selection.names.join(" or ")
        ));
        return Ok(1);
    }
    let run_pool = options.ladder.first_model().quota_group();
    if let Some(reason) = quota_outage::pool_outage_reason(&run_pool) {
        rebyte_core::job_context::emit_stdout(format!(
            "not started: quota group `{run_pool}` is paused ({}). Run `rebyte pools clear {run_pool}` to clear.",
            head(&reason, 160)
        ));
        return Ok(2);
    }
    let work = work_dir()?;
    std::fs::create_dir_all(&work).map_err(|source| crate::Error::Io {
        op: "creating",
        path: work.clone(),
        source,
    })?;
    let claims_rows = claims::load()?;
    let me = paths::owner();
    let areas = recipe::areas()?;
    let engine = claims::engine_set(&areas);
    let blocked = |area: &str, size: u64| {
        !claims::blocker_for_rows(area, size, &me, &claims_rows, &engine).is_empty()
    };
    let deadline = options
        .deadline
        .or_else(|| options.hours.map(|hours| now_seconds() + hours * 3600.0));
    let calls_offset = match options.calls_offset {
        Some(id) => id,
        None => current_call_id()?,
    };
    let filter = &picked.filter;
    let base = JobOptions {
        filter: filter.clone(),
        first_step: options.from_step.saturating_sub(1) as usize,
        parallel_jobs: options.jobs.max(options.unit_jobs).max(1),
        unit_jobs: options.unit_jobs.max(1),
        ladder: options.ladder.clone(),
        agent: options.agent,
        owner: me.clone(),
        deadline,
        token_budget: options.token_budget,
        calls_offset,
        prior_summaries: options.prior_summaries.clone(),
    };
    let mut eligible_units: Vec<recipe::UnitFile> = picked
        .units
        .iter()
        .filter(|unit| {
            unit.rows
                .iter()
                .any(|row| filter.takes(row) && !blocked(&unit.area, row.bytes))
        })
        .cloned()
        .collect();
    let functions: usize = eligible_units
        .iter()
        .flat_map(|unit| &unit.rows)
        .filter(|row| filter.takes(row))
        .count();
    rebyte_core::job_context::emit_stdout(format!(
        "selected: {functions} function(s) in {} unit(s), {}",
        eligible_units.len(),
        filter.size_text()
    ));
    if eligible_units.len() > 1 {
        let orig = crate::engines::ghidra_data::orig_image().ok();
        sort_units_by_yield(
            &mut eligible_units,
            filter.min_bytes,
            filter.max_bytes,
            orig.as_deref(),
        );
    }
    let jobs: Arc<[Job]> = eligible_units
        .iter()
        .map(|unit| Job {
            area: unit.area.clone(),
            stem: unit.stem.clone(),
            options: base.clone(),
        })
        .collect::<Vec<_>>()
        .into();
    if !jobs.is_empty() {
        crate::engines::ghidra_data::warm_verified_callees();
        crate::engines::ghidra_data::warm_names_as_data();
        embeddings::warm_corpus();
        pattern_generator::warm_clone_index();
    }
    bump_worker_warm_epoch();
    let mut totals: BTreeMap<String, u64> = BTreeMap::new();
    let outcomes = worker_pool::resilient_map(Arc::clone(&jobs), options.jobs, work_unit);
    bump_worker_warm_epoch();
    rebyte_core::db_access::record_dirty_units(&paths::root()?)?;
    for (job, outcome) in jobs.iter().zip(outcomes) {
        match outcome {
            WorkerOutcome::Cancelled => {}
            WorkerOutcome::Panicked => {
                rebyte_core::job_context::emit_stdout(format!(
                    "  worker died twice in {}/{}, recorded as failed",
                    job.area, job.stem
                ));
                *totals.entry("worker-died".to_string()).or_default() += 1;
            }
            WorkerOutcome::Ok((_, ended)) => {
                for (outcome, count) in ended {
                    *totals.entry(outcome).or_default() += count;
                }
            }
        }
    }
    let reason = stopped_for(
        Some(&run_pool),
        deadline,
        options.token_budget,
        calls_offset,
    )?;
    let summary = if totals.is_empty() {
        "nothing to do".to_string()
    } else {
        totals
            .iter()
            .map(|(outcome, count)| format!("{count} {outcome}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    rebyte_core::job_context::emit_stdout(format!(
        "ended: {summary}{}",
        if reason.is_empty() {
            String::new()
        } else {
            format!(" | stopped: {reason}")
        }
    ));
    if options.commit {
        let mut areas: Vec<&str> = jobs.iter().map(|job| job.area.as_str()).collect();
        areas.sort();
        areas.dedup();
        for area in areas {
            if let Err(error) = commit_area(area) {
                rebyte_core::job_context::emit_stderr(format!("commit failed for {area}: {error}"));
                return Ok(1);
            }
        }
    }
    Ok(if reason.is_empty() { 0 } else { 3 })
}
