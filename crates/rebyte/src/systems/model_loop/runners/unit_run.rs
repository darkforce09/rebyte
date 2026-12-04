//! Per-unit model-loop orchestration across serial and parallel intra-unit dependency layers.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::super::stages::maybe_escalate_to_agent;
use super::super::state::{
    Job, ResumedSession, effective_unit_jobs, store_worker_warm_session, take_worker_warm_session,
};
use super::function_parallel::work_function_parallel;
use super::function_serial::work_function_with_baseline;
use super::parallel_functions::{
    ParallelCandidate, commit_parallel_candidate, dependency_layers, merge_headers_three_way,
};
use crate::engines::ghidra_data::{callees, ordered, synthetic_reasons_batch};
use crate::engines::llm::header_synthesis::{HeaderPrepareOptions, prepare_header};
use crate::engines::llm::stop_rules::stopped_for;
use crate::engines::llm::work_files::{read_text, write_text};
use crate::systems::{claims, pattern_generator};
use rebyte_core::units as recipe;

/// Runs the model loop over every function of one unit the job's filter takes
/// and returns the unit name together with outcome counts.
pub fn work_unit(job: &Job) -> (String, BTreeMap<String, u64>) {
    match work_unit_inner(job) {
        Ok(done) => done,
        Err(error) => {
            rebyte_core::job_context::emit_stdout(format!(
                "  worker error in {}/{}: {error}",
                job.area, job.stem
            ));
            (
                job.stem.clone(),
                BTreeMap::from([("worker-error".to_string(), 1)]),
            )
        }
    }
}

fn outcome_wrote_unit_files(outcome: &str) -> bool {
    matches!(
        outcome,
        "identical" | "equivalent" | "not-covered" | "equivalent-out-of-time" | "generated"
    )
}

fn still_wanted(
    unit: &recipe::UnitFile,
    address: u64,
    options: &super::super::state::JobOptions,
) -> bool {
    unit.row(address)
        .is_some_and(|row| options.filter.wants(row))
}

fn work_unit_inner(job: &Job) -> Result<(String, BTreeMap<String, u64>), crate::Error> {
    let mut unit = recipe::load_unit(&job.area, &job.stem)?;
    let options = &job.options;
    // Claims are re-read fresh per unit, never cached.
    let claims_rows = claims::load()?;
    let areas = recipe::areas()?;
    let engine = claims::engine_set(&areas);
    let blocked = |area: &str, size: u64| {
        !claims::blocker_for_rows(area, size, &options.owner, &claims_rows, &engine).is_empty()
    };
    let waiting: Vec<recipe::UnitFunction> = unit
        .rows
        .iter()
        .filter(|row| options.filter.wants(row))
        .cloned()
        .collect();
    let graph = callees()?;
    let order = ordered(&waiting, &graph);
    let mut candidates = Vec::new();
    let mut check_synthetic = Vec::new();
    for index in order {
        let row = &waiting[index];
        if options.filter.fits(row.bytes) && !blocked(&unit.area, row.bytes) {
            candidates.push((row.address, row.bytes));
            if !options.filter.named.contains(&row.address) {
                check_synthetic.push((row.address, row.bytes));
            }
        }
    }
    // Synthetic compiler functions are skipped unless `--fn` names them.
    let synthetic = synthetic_reasons_batch(&check_synthetic)?;
    let mut takes: Vec<(u64, u64)> = candidates
        .into_iter()
        .filter(|(addr, _)| options.filter.named.contains(addr) || !synthetic.contains_key(addr))
        .collect();
    if takes.len() > 1
        && let Ok(root) = rebyte_core::workspace::root()
        && let Ok((db, wt)) = rebyte_core::db_access::open_ro_fresh(&root)
        && let Ok(q_rows) = db.work_queue().all_for_worktree(&wt)
        && !q_rows.is_empty()
    {
        let by_addr: HashMap<u64, crate::systems::call_graph::QueueOrderHint> = q_rows
            .into_iter()
            .filter(|r| r.area == unit.area && r.stem == unit.stem)
            .map(|r| {
                (
                    r.address,
                    (r.unfinished_deps, r.scc_id, r.scc_size, r.priority_rank),
                )
            })
            .collect();
        takes = crate::systems::call_graph::order_unit_candidates(&takes, &by_addr);
    }

    let unit_pool = options.ladder.first_model().quota_group();
    let mut ended: BTreeMap<String, u64> = BTreeMap::new();
    if takes.is_empty()
        || !stopped_for(
            Some(&unit_pool),
            options.deadline,
            options.token_budget,
            options.calls_offset,
        )?
        .is_empty()
    {
        return Ok((unit.name.clone(), ended));
    }
    let band = options.filter.size_text();
    rebyte_core::job_context::emit_stdout(format!(
        "{}/{}: {} functions to do ({band}), {} left open",
        unit.area,
        unit.name,
        takes.len(),
        waiting.len() - takes.len()
    ));
    prepare_header(
        &unit,
        &HeaderPrepareOptions {
            model: options.ladder.header.model,
            tries: options.ladder.header.tries,
            deadline: options.deadline,
            token_budget: options.token_budget,
            calls_offset: options.calls_offset,
        },
    )?;
    let mut baseline_identities = HashMap::new();
    let root = rebyte_core::workspace::root()?;
    let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let source_path = unit.source_path(&root);
    let taking: HashSet<u64> = takes.iter().map(|(addr, _)| *addr).collect();
    let settled: Vec<u64> = unit
        .rows
        .iter()
        .filter(|row| row.source == relative && !taking.contains(&row.address))
        .map(|row| row.address)
        .collect();
    if !settled.is_empty() {
        let baseline_issues = crate::systems::verify::unit_check::preflight_settled_baseline(
            &unit,
            &source_path,
            &settled,
            &mut baseline_identities,
        )?;
        if !baseline_issues.is_empty() {
            rebyte_core::job_context::emit_stdout(format!(
                "  skipping {}/{}: baseline has broken settled sibling(s) ({}); run `rebyte verify {} --update`",
                unit.area,
                unit.name,
                baseline_issues.join("; "),
                unit.stem
            ));
            *ended.entry("baseline-broken".to_string()).or_default() += takes.len() as u64;
            return Ok((unit.name.clone(), ended));
        }
    }
    let unit_jobs =
        effective_unit_jobs(&unit, options.unit_jobs, options.parallel_jobs, takes.len());
    let mut warm_session: Option<ResumedSession> = if unit_jobs <= 1 {
        take_worker_warm_session()
    } else {
        None
    };
    if unit_jobs <= 1 || takes.len() <= 1 {
        let mut stopped_early = false;
        for (address, size) in takes {
            if !still_wanted(&unit, address, options) {
                continue;
            }
            if !stopped_for(
                Some(&unit_pool),
                options.deadline,
                options.token_budget,
                options.calls_offset,
            )?
            .is_empty()
            {
                stopped_early = true;
                break;
            }
            let outcome = work_function_with_baseline(
                &mut unit,
                address,
                size,
                options,
                &mut baseline_identities,
                &mut warm_session,
            )?;
            *ended.entry(outcome).or_default() += 1;
        }
        store_worker_warm_session(if stopped_early { None } else { warm_session });
        return Ok((unit.name.clone(), ended));
    }

    // Intra-unit parallelism (`--unit-jobs M`): run independent layer
    // slices in parallel, then commit serially in callee order with
    // rebase + re-verify (falling back to a clean serial attempt on conflict).
    let header_path = unit.header_path(&root);
    let header_name = format!("{}/{}.h", unit.area, unit.stem);
    if !source_path.exists() {
        write_text(&source_path, &format!("#include \"{header_name}\"\n"))?;
    }
    let layers = dependency_layers(&takes, &graph);
    'layers: for layer in layers {
        for chunk in layer.chunks(unit_jobs) {
            if !stopped_for(
                Some(&unit_pool),
                options.deadline,
                options.token_budget,
                options.calls_offset,
            )?
            .is_empty()
            {
                break 'layers;
            }
            let chunk: Vec<(u64, u64)> = chunk
                .iter()
                .copied()
                .filter(|&(addr, _)| still_wanted(&unit, addr, options))
                .collect();
            if chunk.is_empty() {
                continue;
            }
            if chunk.len() == 1 {
                let (address, size) = chunk[0];
                let outcome = work_function_with_baseline(
                    &mut unit,
                    address,
                    size,
                    options,
                    &mut baseline_identities,
                    &mut warm_session,
                )?;
                *ended.entry(outcome).or_default() += 1;
                continue;
            }
            // Try 0-token pattern generation and clone propagation serially before fanning out model calls.
            let mut remaining = Vec::with_capacity(chunk.len());
            for &(address, size) in &chunk {
                if !still_wanted(&unit, address, options) {
                    continue;
                }
                if let Some(state) = pattern_generator::try_generate_for_ladder(
                    &mut unit,
                    address,
                    size,
                    &mut baseline_identities,
                )? {
                    *ended.entry(state).or_default() += 1;
                } else {
                    remaining.push((address, size));
                }
            }
            if remaining.is_empty() {
                continue;
            }
            if remaining.len() == 1 {
                let (address, size) = remaining[0];
                let outcome = work_function_with_baseline(
                    &mut unit,
                    address,
                    size,
                    options,
                    &mut baseline_identities,
                    &mut warm_session,
                )?;
                *ended.entry(outcome).or_default() += 1;
                continue;
            }
            let unit_snap = unit.clone();
            let base_header = read_text(&header_path)?;
            let base_source = read_text(&source_path)?;
            let parent_ctx = rebyte_core::job_context::capture();
            let batch_results: Vec<Result<ParallelCandidate, crate::Error>> =
                std::thread::scope(|scope| {
                    let handles: Vec<_> = remaining
                        .iter()
                        .map(|&(address, size)| {
                            let unit_ref = &unit_snap;
                            let hdr_ref = base_header.as_str();
                            let src_ref = base_source.as_str();
                            let ctx = parent_ctx.clone();
                            scope.spawn(move || {
                                rebyte_core::job_context::with_context(ctx, || {
                                    work_function_parallel(
                                        unit_ref, hdr_ref, src_ref, address, size, options,
                                    )
                                })
                            })
                        })
                        .collect();
                    handles
                        .into_iter()
                        .map(|h| {
                            h.join().unwrap_or_else(|_| {
                                Err(crate::Error::Service(
                                    "speculative unit worker panicked".to_string(),
                                ))
                            })
                        })
                        .collect()
                });

            let mut current_header = base_header.clone();
            let mut current_source = base_source.clone();
            let mut header_changed_in_batch = false;
            let base_header_norm = base_header.replace("\r\n", "\n");
            for result in batch_results {
                let mut cand = result?;
                if !still_wanted(&unit, cand.address, options) {
                    continue;
                }
                if cand.code.is_none() {
                    if let Some(agent_out) = maybe_escalate_to_agent(
                        &mut unit,
                        cand.address,
                        cand.size,
                        options,
                        &cand.outcome,
                        cand.last_step_draft.as_deref(),
                        cand.last_step_feedback.as_deref(),
                        cand.warm_carry.take(),
                        &mut baseline_identities,
                    )? {
                        if outcome_wrote_unit_files(&agent_out) {
                            current_header = read_text(&header_path)?;
                            current_source = read_text(&source_path)?;
                            if current_header.replace("\r\n", "\n") != base_header_norm {
                                header_changed_in_batch = true;
                            }
                        }
                        *ended.entry(agent_out).or_default() += 1;
                    } else {
                        *ended.entry(cand.outcome).or_default() += 1;
                    }
                    continue;
                }
                if let Some(ref incoming_hdr) = cand.new_header {
                    if incoming_hdr.replace("\r\n", "\n") == base_header_norm {
                        cand.new_header = None;
                    } else if header_changed_in_batch {
                        if let Some(merged) =
                            merge_headers_three_way(&base_header, &current_header, incoming_hdr)
                        {
                            cand.new_header = Some(merged);
                        } else {
                            rebyte_core::job_context::emit_stdout(format!(
                                "  {} {:#x}: rebasing serially after concurrent header conflict",
                                unit.name, cand.address
                            ));
                            let mut no_warm = None;
                            let outcome = work_function_with_baseline(
                                &mut unit,
                                cand.address,
                                cand.size,
                                options,
                                &mut baseline_identities,
                                &mut no_warm,
                            )?;
                            current_header = read_text(&header_path)?;
                            current_source = read_text(&source_path)?;
                            if current_header.replace("\r\n", "\n") != base_header_norm {
                                header_changed_in_batch = true;
                            }
                            *ended.entry(outcome).or_default() += 1;
                            continue;
                        }
                    }
                }
                match commit_parallel_candidate(
                    &mut unit,
                    &cand,
                    &mut current_source,
                    &mut current_header,
                    &mut baseline_identities,
                    true,
                )? {
                    Some(final_outcome) => {
                        if cand.new_header.is_some() {
                            header_changed_in_batch = true;
                        }
                        if matches!(final_outcome.as_str(), "identical" | "equivalent") {
                            let _ = pattern_generator::cascade_in_unit_clones(
                                &mut unit,
                                cand.address,
                                &mut baseline_identities,
                            );
                            current_header = read_text(&header_path)?;
                            current_source = read_text(&source_path)?;
                        }
                        *ended.entry(final_outcome).or_default() += 1;
                    }
                    None => {
                        rebyte_core::job_context::emit_stdout(format!(
                            "  {} {:#x}: speculative rebase conflicted; retrying serially",
                            unit.name, cand.address
                        ));
                        let mut no_warm = None;
                        let outcome = work_function_with_baseline(
                            &mut unit,
                            cand.address,
                            cand.size,
                            options,
                            &mut baseline_identities,
                            &mut no_warm,
                        )?;
                        current_header = read_text(&header_path)?;
                        current_source = read_text(&source_path)?;
                        if current_header.replace("\r\n", "\n") != base_header_norm {
                            header_changed_in_batch = true;
                        }
                        *ended.entry(outcome).or_default() += 1;
                    }
                }
            }
        }
    }
    Ok((unit.name.clone(), ended))
}
