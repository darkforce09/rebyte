//! Parallel wave evaluation of independent Phase 2 coverage-search candidates.

use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;

use super::search::{
    CorpusEntry, GuidedDiff, GuidedRunner, MAX_CORPUS, MAX_GRANTED_RUNS, canonical_overrides,
    carries_guess,
};
use crate::engines::emulator::{Emulator, Overrides, Status};
use crate::systems::verify::emulation_check::{SeedOutcome, eval_seed_with_overrides};

const WAVE_SIZE: usize = 32;

impl GuidedRunner<'_, '_> {
    /// Evaluates candidates on runs of their own, at most [`MAX_GRANTED_RUNS`] per function, so
    /// that they take no run from the other mutations: a function they find nothing new in is
    /// searched exactly as without them.
    pub(super) fn try_run_granted(
        &mut self,
        emulator: &mut Emulator,
        mut candidates: Vec<(u64, Overrides)>,
    ) -> Option<GuidedDiff> {
        candidates.truncate(MAX_GRANTED_RUNS.saturating_sub(self.granted_runs));
        if candidates.is_empty() {
            return None;
        }
        let granted = candidates.len();
        let before = self.guided_runs;
        self.granted_runs += granted;
        self.granted_used += granted;
        let diff = self.try_run_batch(emulator, candidates);
        // What the batch did not run is given back; a repair it started ran on the usual budget.
        let used = (self.guided_runs - before).min(granted);
        self.granted_used -= granted - used;
        diff
    }

    /// Whether the last stage may go on: its allowance has runs left, something is unreached,
    /// and neither a stop nor the time limit ends the check.
    pub(super) fn beyond_left(&self) -> bool {
        self.beyond_runs < self.beyond_limit
            && !self.acc.tracker.all_reached()
            && !rebyte_core::job_context::is_immediate_stop()
            && self.started.elapsed().as_secs_f64() <= self.options.seconds
    }

    /// Like [`Self::try_run_granted`], for the last stage: at most `beyond_limit` per function,
    /// on runs of their own. A candidate that ran before costs none of them.
    pub(super) fn try_run_beyond(
        &mut self,
        emulator: &mut Emulator,
        mut candidates: Vec<(u64, Overrides)>,
    ) -> Option<GuidedDiff> {
        candidates.truncate(self.beyond_limit.saturating_sub(self.beyond_runs));
        if candidates.is_empty() {
            return None;
        }
        let granted = candidates.len();
        let before = self.guided_runs;
        self.beyond_runs += granted;
        self.granted_used += granted;
        let diff = self.try_run_batch(emulator, candidates);
        let used = (self.guided_runs - before).min(granted);
        self.granted_used -= granted - used;
        self.beyond_runs -= granted - used;
        diff
    }

    /// Evaluates independent `(seed, Overrides)` candidates in parallel waves on the shared
    /// emulation pool, preserving deterministic corpus ordering and early-exit semantics.
    pub(super) fn try_run_batch(
        &mut self,
        emulator: &mut Emulator,
        candidates: Vec<(u64, Overrides)>,
    ) -> Option<GuidedDiff> {
        if candidates.len() < 4 {
            for (seed, ov) in candidates {
                if let Some(diff) = self.try_run(emulator, seed, ov) {
                    return Some(diff);
                }
                if !self.budget_left() {
                    return None;
                }
            }
            return None;
        }
        let mut iter = candidates.into_iter().peekable();
        while self.budget_left() && iter.peek().is_some() {
            let max_left = self.run_limit().saturating_sub(self.guided_runs);
            if max_left == 0 {
                break;
            }
            let take = WAVE_SIZE.min(max_left);
            let mut wave: Vec<(u64, Overrides)> = Vec::with_capacity(take);
            while wave.len() < take {
                let Some((seed, raw_ov)) = iter.next() else {
                    break;
                };
                let ov = canonical_overrides(raw_ov);
                if self.seen.insert((seed, ov.clone())) {
                    wave.push((seed, ov));
                }
            }
            if wave.is_empty() {
                continue;
            }
            self.guided_runs += wave.len();
            let stop = AtomicBool::new(false);
            let parent_ctx = rebyte_core::job_context::capture();
            let orig = self.orig;
            let ctx = self.ctx;
            let budget = self.options.seconds;
            let started = self.started;
            let guessed = &self.guessed;
            let results: Vec<Option<SeedOutcome>> =
                crate::runtime::slot_scheduler::run_on_emulation_threads(|| {
                    wave.par_iter()
                        .map(|(seed, ov)| {
                            if stop.load(Ordering::Relaxed) {
                                return None;
                            }
                            if rebyte_core::job_context::is_immediate_stop()
                                || started.elapsed().as_secs_f64() > budget
                            {
                                stop.store(true, Ordering::Relaxed);
                                return None;
                            }
                            rebyte_core::job_context::with_context(parent_ctx.clone(), || {
                                Emulator::with_cached(orig.clone(), ctx.linked, |emu| {
                                    let ov_ref = (!ov.is_empty()).then_some(ov);
                                    let outcome =
                                        eval_seed_with_overrides(emu, ctx, *seed, ov_ref, true);
                                    if matches!(outcome, SeedOutcome::Differs { .. })
                                        && !carries_guess(guessed, ov)
                                    {
                                        stop.store(true, Ordering::Relaxed);
                                    }
                                    outcome
                                })
                                .ok()
                            })
                        })
                        .collect()
                });
            let mut repairs: Vec<(Status, u64, Overrides)> = Vec::new();
            for ((seed, ov), outcome) in wave.into_iter().zip(results) {
                let Some(outcome) = outcome else {
                    continue;
                };
                match outcome {
                    SeedOutcome::Skipped {
                        status, covered, ..
                    } => {
                        self.acc.record_status(status);
                        self.acc.skipped += 1;
                        if matches!(status, Status::Fault | Status::Hang)
                            && self.acc.tracker.has_unreached_in(&covered)
                        {
                            repairs.push((status, seed, ov));
                        }
                    }
                    SeedOutcome::Agreed {
                        status, covered, ..
                    } => {
                        self.acc.record_status(status);
                        self.acc.counted += 1;
                        let grew = self.acc.tracker.add_blocks(&covered);
                        if grew && self.corpus.len() < MAX_CORPUS {
                            self.corpus.push(CorpusEntry {
                                seed,
                                overrides: ov,
                                covered,
                                explored: false,
                            });
                        }
                    }
                    SeedOutcome::Differs { .. } if carries_guess(&self.guessed, &ov) => {
                        self.acc.skipped += 1;
                    }
                    SeedOutcome::Differs { seed, detail } => {
                        return Some(GuidedDiff {
                            seed,
                            overrides: ov,
                            detail,
                        });
                    }
                }
            }
            for (status, seed, ov) in repairs {
                if !self.budget_left() {
                    return None;
                }
                let diff = if status == Status::Fault {
                    super::repairs::repair_faulting_breakthrough(self, emulator, seed, &ov)
                } else {
                    super::repairs::repair_hanging_breakthrough(self, emulator, seed, &ov)
                };
                if let Some(diff) = diff {
                    return Some(diff);
                }
            }
        }
        None
    }
}
