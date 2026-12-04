//! Standalone batch runner executing interactive agent sessions across matching units and functions.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use super::super::{AgentBatchOptions, AgentOptions};
use super::run_agent_session;
use crate::engines::ghidra_data;
use crate::engines::llm::{
    example_retrieval as embeddings,
    header_synthesis::{HeaderPrepareOptions, prepare_header},
    stop_rules, work_files,
};
use crate::runtime::quota_outage;
use crate::runtime::worker_pool::{self, WorkerOutcome};
use crate::systems::selection::AGENT_DEFAULTS;
use crate::systems::{claims, pattern_generator};
use rebyte_core::job_context::StageSwitches;
use rebyte_core::number_text;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Runs interactive agent sessions across matching units and functions, returning exit code `0`, `1`, `2`, or `3`.
/// The ladder's pattern and check switches apply to everything the batch does.
pub fn run_agent_batch(options: &AgentBatchOptions) -> Result<i32, crate::Error> {
    let stages = StageSwitches {
        pattern: options.ladder.pattern,
        checks: options.ladder.checks,
    };
    rebyte_core::job_context::with_stage_switches(stages, || run_batch(options))
}

fn run_batch(options: &AgentBatchOptions) -> Result<i32, crate::Error> {
    let picked = options.selection.resolve(AGENT_DEFAULTS)?;
    if picked.units.is_empty() {
        rebyte_core::job_context::emit_stdout(format!(
            "no area or class named {}",
            options.selection.names.join(" or ")
        ));
        return Ok(1);
    }
    let agent = &options.ladder.agent;
    let model = agent.model;
    let stop_pool = model.quota_group();
    if let Some(reason) = quota_outage::pool_outage_reason(&stop_pool) {
        rebyte_core::job_context::emit_stdout(format!(
            "not started: quota group `{stop_pool}` is paused ({}). Run `rebyte pools clear {stop_pool}` to clear.",
            number_text::head(&reason, 160)
        ));
        return Ok(2);
    }
    let work = work_files::work_dir()?;
    std::fs::create_dir_all(&work).map_err(|source| crate::Error::Io {
        op: "creating",
        path: work.clone(),
        source,
    })?;
    let filter = Arc::new(picked.filter.clone());
    let claims_rows = claims::load()?;
    let me = paths::owner();
    let areas = recipe::areas()?;
    let engine = claims::engine_set(&areas);
    let blocked = |area: &str, size: u64| {
        !claims::blocker_for_rows(area, size, &me, &claims_rows, &engine).is_empty()
    };
    let deadline = options
        .hours
        .map(|hours| stop_rules::now_seconds() + hours * 3600.0);
    let calls_offset = stop_rules::current_call_id()?;

    let agent_opts = AgentOptions {
        budget: agent.budget.max(1),
        park_on_exhaust: agent.park_on_exhaust,
        model,
        deadline,
        token_budget: options.token_budget,
        calls_offset,
    };
    let token_budget = options.token_budget;
    let header_tries = options.ladder.header.tries;

    let mut seen_units = BTreeSet::new();
    let unit_keys: Arc<[(String, String)]> = picked
        .units
        .iter()
        .filter(|unit| {
            unit.rows
                .iter()
                .any(|row| filter.takes(row) && !blocked(&unit.area, row.bytes))
        })
        .map(|unit| (unit.area.clone(), unit.stem.clone()))
        .filter(|key| seen_units.insert(key.clone()))
        .collect::<Vec<_>>()
        .into();

    if !unit_keys.is_empty() {
        ghidra_data::warm_verified_callees();
        ghidra_data::warm_names_as_data();
        embeddings::warm_corpus();
        pattern_generator::warm_clone_index();
    }

    let worker_stop_pool = stop_pool.clone();
    let work_one_unit = move |key: &(String, String)| -> (String, BTreeMap<String, u64>) {
        let (area, stem) = key;
        let result = (|| -> Result<(String, BTreeMap<String, u64>), crate::Error> {
            let mut unit = recipe::load_unit(area, stem)?;
            let waiting: Vec<recipe::UnitFunction> = unit
                .rows
                .iter()
                .filter(|row| filter.wants(row))
                .cloned()
                .collect();
            let graph = ghidra_data::callees()?;
            let order = ghidra_data::ordered(&waiting, &graph);
            let mut candidates: Vec<(u64, u64)> = Vec::new();
            let mut check_synthetic: Vec<(u64, u64)> = Vec::new();
            for idx in order {
                let row = &waiting[idx];
                let is_blocked =
                    !claims::blocker_for_rows(&unit.area, row.bytes, &me, &claims_rows, &engine)
                        .is_empty();
                if filter.fits(row.bytes) && !is_blocked {
                    candidates.push((row.address, row.bytes));
                    if !filter.named.contains(&row.address) {
                        check_synthetic.push((row.address, row.bytes));
                    }
                }
            }
            // Synthetic compiler functions are skipped unless `--fn` names them.
            let synthetic = ghidra_data::synthetic_reasons_batch(&check_synthetic)?;
            let takes: Vec<(u64, u64)> = candidates
                .into_iter()
                .filter(|(addr, _)| filter.named.contains(addr) || !synthetic.contains_key(addr))
                .collect();
            let mut ended: BTreeMap<String, u64> = BTreeMap::new();
            if takes.is_empty()
                || !stop_rules::stopped_for(
                    Some(&worker_stop_pool),
                    deadline,
                    token_budget,
                    calls_offset,
                )?
                .is_empty()
            {
                return Ok((unit.name.clone(), ended));
            }
            rebyte_core::job_context::emit_stdout(format!(
                "{}/{} [L3 budget={}]: {} function(s) {}",
                unit.area,
                unit.name,
                agent_opts.budget,
                takes.len(),
                filter.size_text()
            ));
            let header_opts = HeaderPrepareOptions {
                model,
                tries: header_tries,
                deadline,
                token_budget,
                calls_offset,
            };
            prepare_header(&unit, &header_opts)?;
            let mut baseline_identities = HashMap::new();
            for (addr, sz) in takes {
                if !unit.row(addr).is_some_and(|row| filter.wants(row)) {
                    continue;
                }
                if !stop_rules::stopped_for(
                    Some(&worker_stop_pool),
                    deadline,
                    token_budget,
                    calls_offset,
                )?
                .is_empty()
                {
                    break;
                }
                let out = run_agent_session(
                    &mut unit,
                    addr,
                    sz,
                    "",
                    &agent_opts,
                    &mut baseline_identities,
                )?;
                *ended.entry(out).or_default() += 1;
            }
            Ok((unit.name.clone(), ended))
        })();
        match result {
            Ok(done) => done,
            Err(err) => {
                rebyte_core::job_context::emit_stdout(format!(
                    "  L3 worker error in {area}/{stem}: {err}"
                ));
                (
                    stem.clone(),
                    BTreeMap::from([("worker-error".to_string(), 1)]),
                )
            }
        }
    };

    let outcomes = worker_pool::resilient_map(unit_keys, options.jobs, work_one_unit);
    rebyte_core::db_access::record_dirty_units(&paths::root()?)?;
    let mut totals: BTreeMap<String, u64> = BTreeMap::new();
    for outcome in outcomes {
        match outcome {
            WorkerOutcome::Cancelled => {}
            WorkerOutcome::Panicked => {
                *totals.entry("worker-died".to_string()).or_default() += 1;
            }
            WorkerOutcome::Ok((_, ended)) => {
                for (k, v) in ended {
                    *totals.entry(k).or_default() += v;
                }
            }
        }
    }
    let reason = stop_rules::stopped_for(
        Some(&stop_pool),
        deadline,
        options.token_budget,
        calls_offset,
    )?;
    let summary = if totals.is_empty() {
        "nothing to do".to_string()
    } else {
        totals
            .iter()
            .map(|(k, v)| format!("{v} {k}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    rebyte_core::job_context::emit_stdout(format!(
        "L3 ended: {summary}{}",
        if reason.is_empty() {
            String::new()
        } else {
            format!(" | stopped: {reason}")
        }
    ));
    Ok(if reason.is_empty() { 0 } else { 3 })
}
