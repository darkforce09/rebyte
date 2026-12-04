//! Work-stealing seeded emulation loop and coverage-search escalation.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use rayon::prelude::*;

use super::emulation_threads::{ACTIVE_VERDICTS, ActiveGuard, run_on_emulation_threads};
use super::float_bank::{run_strict_float_bank, strict_extra_floats};
use super::orig_cache::compute_orig_context_hash;
use super::report::{Options, ProgressCallback, Report};
use super::run_accumulator::RunAccumulator;
use super::seed_eval::{SeedContext, SeedOutcome, eval_seed};
use crate::engines::binary::call_sites::CallSites;
use crate::engines::binary::disasm::OrigFunctionAnalysis;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::LinkedRecomp;
use crate::engines::binary::signature::Signature;
use crate::engines::emulator::Emulator;

/// Micro-chunk size stolen dynamically by each worker inside a parallel seed wave.
const STEAL_CHUNK: u64 = 16;

#[allow(clippy::too_many_arguments)]
pub(super) fn run_all(
    orig: &Arc<OrigImage>,
    linked: &LinkedRecomp,
    analysis: &OrigFunctionAnalysis,
    address: u64,
    size: usize,
    own: Option<&Signature>,
    signatures: &Arc<HashMap<u64, Signature>>,
    call_sites: &Arc<CallSites>,
    symbols: &HashMap<String, u64>,
    undecorated: &HashMap<String, String>,
    options: &Options,
    progress: Option<ProgressCallback<'_>>,
) -> Result<Report, crate::Error> {
    let indirect_stack_slots = call_sites.max_arity.saturating_sub(4);
    let strict_floats = options
        .strict_float
        .then(|| strict_extra_floats(&analysis.extra_floats));
    let extra_floats: &[f64] = strict_floats.as_deref().unwrap_or(&analysis.extra_floats);
    let orig_context = compute_orig_context_hash(
        orig.id(),
        address,
        size,
        own,
        signatures,
        indirect_stack_slots,
        &analysis.extra_ints,
        extra_floats,
        &analysis.extra_ptrs,
        &analysis.compared_addresses,
        analysis.tests_result_sign,
        super::seed_eval::count_seeding(analysis.counts_references),
        &analysis.preserved_volatiles,
        &analysis.probes,
        options.strict_float,
    );
    let ctx = SeedContext {
        address,
        size,
        linked,
        own,
        signatures,
        preserved_volatiles: &analysis.preserved_volatiles,
        probes: &analysis.probes,
        noreturn: &analysis.noreturn,
        field_offsets: &analysis.field_offsets,
        call_sites,
        extra_ints: &analysis.extra_ints,
        extra_floats,
        extra_ptrs: &analysis.extra_ptrs,
        extra_pointers: &analysis.compared_addresses,
        signed_results: analysis.tests_result_sign,
        counted_objects: super::seed_eval::count_seeding(analysis.counts_references),
        strict_float: options.strict_float,
        orig_context,
    };
    let mut acc = RunAccumulator::new(&analysis.starts);
    let _emu_permit = crate::runtime::slot_scheduler::acquire_emu(address, options.runs)?;
    let started = Instant::now();

    let mut done = false;
    if options.strict_float
        && let Some(report) = run_strict_float_bank(
            orig,
            linked,
            &ctx,
            own,
            symbols,
            undecorated,
            options,
            started,
            &mut acc,
            progress,
            &mut done,
        )?
    {
        return Ok(report);
    }

    // Short serial prefix so differing functions exit on seed 1..=16 without parallel setup.
    // Routed onto the shared emulation pool when many outer callers are active so 100 concurrent
    // emulations multiplex onto `pool_threads` CPU threads without oversubscription.
    let prefix_end = options.runs.min(16);
    if !done {
        let prefix_outcomes = run_serial_batch(
            orig,
            linked,
            &ctx,
            1,
            prefix_end,
            true,
            options.seconds,
            started,
        )?;
        for outcome in prefix_outcomes.outcomes {
            if acc.apply(outcome, options, own, progress) {
                done = true;
                break;
            }
        }
        if !done && prefix_outcomes.cancelled {
            acc.stopped = "cancelled";
            done = true;
        } else if !done
            && (prefix_outcomes.timed_out || started.elapsed().as_secs_f64() > options.seconds)
        {
            acc.stopped = "time budget";
            done = true;
        }
    }

    if let Some(mut report) = acc.diff_report {
        report.divergence = super::super::divergence::diagnose_seed_with_overrides(
            orig,
            &ctx,
            report.seed,
            None,
            symbols,
            undecorated,
        )
        .ok();
        return Ok(report);
    }

    let pool_threads = crate::runtime::slot_scheduler::emulation_thread_count();
    let mut next_seed = prefix_end + 1;
    {
        let _active = ActiveGuard::enter();
        while !done && next_seed <= options.runs {
            if rebyte_core::job_context::is_immediate_stop() {
                acc.stopped = "cancelled";
                break;
            }
            if started.elapsed().as_secs_f64() > options.seconds {
                acc.stopped = "time budget";
                break;
            }
            let remaining = options.runs - next_seed + 1;
            let active = ACTIVE_VERDICTS.load(Ordering::Relaxed).max(1);
            let shards = if remaining < 64 {
                1
            } else {
                (pool_threads / active).clamp(1, pool_threads)
            };
            if shards == 1 {
                let batch_end = (next_seed + 127).min(options.runs);
                let need_cov = !acc.tracker.all_reached();
                let batch = run_serial_batch(
                    orig,
                    linked,
                    &ctx,
                    next_seed,
                    batch_end,
                    need_cov,
                    options.seconds,
                    started,
                )?;
                for outcome in batch.outcomes {
                    if acc.apply(outcome, options, own, progress) {
                        done = true;
                        break;
                    }
                }
                if !done && batch.cancelled {
                    acc.stopped = "cancelled";
                    done = true;
                } else if !done && batch.timed_out {
                    acc.stopped = "time budget";
                    done = true;
                }
                next_seed = batch_end + 1;
            } else {
                let wave_target = ((shards as u64) * 128).clamp(256, 2048);
                let batch_end = (next_seed + wave_target - 1).min(options.runs);
                let cursor = AtomicU64::new(next_seed);
                let first_diff = AtomicU64::new(u64::MAX);
                let timed_out = AtomicBool::new(false);
                let cancelled = AtomicBool::new(false);
                let parent_ctx = rebyte_core::job_context::capture();
                let need_coverage = !acc.tracker.all_reached();
                let shard_results: Result<Vec<Vec<SeedOutcome>>, crate::Error> =
                    run_on_emulation_threads(|| {
                        (0..shards)
                            .into_par_iter()
                            .map(|_| {
                                rebyte_core::job_context::with_context(parent_ctx.clone(), || {
                                    Emulator::with_cached(orig.clone(), linked, |emulator| {
                                        let mut out = Vec::with_capacity(128);
                                        loop {
                                            if timed_out.load(Ordering::Relaxed)
                                                || cancelled.load(Ordering::Relaxed)
                                            {
                                                break;
                                            }
                                            let lo =
                                                cursor.fetch_add(STEAL_CHUNK, Ordering::Relaxed);
                                            if lo > batch_end
                                                || lo >= first_diff.load(Ordering::Relaxed)
                                            {
                                                break;
                                            }
                                            let hi = (lo + STEAL_CHUNK - 1).min(batch_end);
                                            for seed in lo..=hi {
                                                if seed >= first_diff.load(Ordering::Relaxed)
                                                    || timed_out.load(Ordering::Relaxed)
                                                    || cancelled.load(Ordering::Relaxed)
                                                {
                                                    break;
                                                }
                                                if rebyte_core::job_context::is_immediate_stop() {
                                                    cancelled.store(true, Ordering::Relaxed);
                                                    break;
                                                }
                                                if (seed - lo) & 15 == 0
                                                    && started.elapsed().as_secs_f64()
                                                        > options.seconds
                                                {
                                                    timed_out.store(true, Ordering::Relaxed);
                                                    break;
                                                }
                                                let outcome =
                                                    eval_seed(emulator, &ctx, seed, need_coverage);
                                                let is_diff =
                                                    matches!(outcome, SeedOutcome::Differs { .. });
                                                out.push(outcome);
                                                if is_diff {
                                                    first_diff.fetch_min(seed, Ordering::Relaxed);
                                                    break;
                                                }
                                            }
                                        }
                                        out
                                    })
                                })
                            })
                            .collect()
                    });
                let mut merged: Vec<SeedOutcome> = shard_results?.into_iter().flatten().collect();
                merged.sort_unstable_by_key(SeedOutcome::seed);
                for outcome in merged {
                    if acc.apply(outcome, options, own, progress) {
                        done = true;
                        break;
                    }
                }
                if !done && cancelled.load(Ordering::Relaxed) {
                    acc.stopped = "cancelled";
                    done = true;
                } else if !done && timed_out.load(Ordering::Relaxed) {
                    acc.stopped = "time budget";
                    done = true;
                }
                next_seed = batch_end + 1;
            }
        }
    }

    if let Some(mut report) = acc.diff_report {
        report.divergence = super::super::divergence::diagnose_seed_with_overrides(
            orig,
            &ctx,
            report.seed,
            None,
            symbols,
            undecorated,
        )
        .ok();
        return Ok(report);
    }

    if !acc.tracker.all_reached() && acc.stopped != "time budget" && acc.stopped != "cancelled" {
        match crate::systems::verify::coverage_search::improve_coverage(
            orig,
            &ctx,
            &analysis.cfg,
            options,
            started,
            &mut acc,
        )? {
            crate::systems::verify::coverage_search::CoverageOutcome::Diff(guided_diff) => {
                return Ok(guided_diff_report(
                    orig,
                    &ctx,
                    guided_diff,
                    &acc,
                    started,
                    own,
                    symbols,
                    undecorated,
                ));
            }
            crate::systems::verify::coverage_search::CoverageOutcome::TimedOut => {
                acc.stopped = "time budget";
            }
            crate::systems::verify::coverage_search::CoverageOutcome::Cancelled => {
                acc.stopped = "cancelled";
            }
            crate::systems::verify::coverage_search::CoverageOutcome::Finished => {
                if acc.tracker.all_reached() {
                    acc.stopped = "every instruction reached (guided)";
                }
            }
        }
    }

    if acc.tracker.all_reached()
        && (acc.counted as u64) < options.min_runs.min(200)
        && acc.stopped != "time budget"
        && acc.stopped != "cancelled"
    {
        match crate::systems::verify::coverage_search::boost_valid_runs(
            orig, &ctx, options, started, &mut acc,
        )? {
            crate::systems::verify::coverage_search::CoverageOutcome::Diff(guided_diff) => {
                return Ok(guided_diff_report(
                    orig,
                    &ctx,
                    guided_diff,
                    &acc,
                    started,
                    own,
                    symbols,
                    undecorated,
                ));
            }
            crate::systems::verify::coverage_search::CoverageOutcome::TimedOut => {
                acc.stopped = "time budget";
            }
            crate::systems::verify::coverage_search::CoverageOutcome::Cancelled => {
                acc.stopped = "cancelled";
            }
            crate::systems::verify::coverage_search::CoverageOutcome::Finished => {
                if (acc.counted as u64) >= options.min_runs.min(200) {
                    acc.stopped = "every instruction reached (valid-seed boosted)";
                }
            }
        }
    }

    let coverage = acc.tracker.ratio();
    let missed = acc.tracker.missed(address);
    let missed_total = acc.tracker.missed_count();
    let verdict =
        if acc.counted as u64 >= options.min_runs.min(200) && coverage >= options.min_coverage {
            "equivalent"
        } else {
            "not-covered"
        };
    Ok(Report {
        verdict: verdict.to_string(),
        seed: 0,
        detail: linked.notes.iter().take(4).cloned().collect(),
        runs: acc.counted,
        skipped: acc.skipped,
        coverage: round3(coverage),
        missed,
        missed_total,
        statuses: acc.statuses_map(),
        stopped: acc.stopped.to_string(),
        seconds: (started.elapsed().as_secs_f64() * 10.0).round() / 10.0,
        signature: own.map(|own| own.text.clone()).unwrap_or_default(),
        cached: false,
        divergence: None,
    })
}

struct SerialBatch {
    outcomes: Vec<SeedOutcome>,
    cancelled: bool,
    timed_out: bool,
}

#[allow(clippy::too_many_arguments)]
fn run_serial_batch(
    orig: &Arc<OrigImage>,
    linked: &LinkedRecomp,
    ctx: &SeedContext<'_>,
    lo: u64,
    hi: u64,
    need_coverage: bool,
    budget_seconds: f64,
    started: Instant,
) -> Result<SerialBatch, crate::Error> {
    if lo > hi {
        return Ok(SerialBatch {
            outcomes: Vec::new(),
            cancelled: false,
            timed_out: false,
        });
    }
    let parent_ctx = rebyte_core::job_context::capture();
    run_on_emulation_threads(|| {
        rebyte_core::job_context::with_context(parent_ctx, || {
            Emulator::with_cached(orig.clone(), linked, |emulator| {
                let mut outcomes = Vec::with_capacity((hi - lo + 1) as usize);
                let mut cancelled = false;
                let mut timed_out = false;
                for seed in lo..=hi {
                    if rebyte_core::job_context::is_immediate_stop() {
                        cancelled = true;
                        break;
                    }
                    if (seed - lo) & 15 == 0 && started.elapsed().as_secs_f64() > budget_seconds {
                        timed_out = true;
                        break;
                    }
                    let outcome = eval_seed(emulator, ctx, seed, need_coverage);
                    let is_diff = matches!(outcome, SeedOutcome::Differs { .. });
                    outcomes.push(outcome);
                    if is_diff {
                        break;
                    }
                }
                SerialBatch {
                    outcomes,
                    cancelled,
                    timed_out,
                }
            })
        })
    })
}

#[allow(clippy::too_many_arguments)]
fn guided_diff_report(
    orig: &Arc<OrigImage>,
    ctx: &SeedContext<'_>,
    guided_diff: crate::systems::verify::coverage_search::GuidedDiff,
    acc: &RunAccumulator<'_>,
    started: Instant,
    own: Option<&Signature>,
    symbols: &HashMap<String, u64>,
    undecorated: &HashMap<String, String>,
) -> Report {
    let divergence = super::super::divergence::diagnose_seed_with_overrides(
        orig,
        ctx,
        guided_diff.seed,
        Some(&guided_diff.overrides),
        symbols,
        undecorated,
    )
    .ok();
    acc.build_diff_report(
        guided_diff.seed,
        guided_diff.detail,
        "coverage-guided divergence",
        started.elapsed().as_secs_f64(),
        own,
        divergence,
    )
}

pub(super) fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}
