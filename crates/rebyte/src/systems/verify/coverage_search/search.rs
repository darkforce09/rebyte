//! Coverage search driver: manages frontier entries, stages, and breakthrough repair.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use crate::engines::binary::disasm::{CondBranch, FunctionCfg};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::emulator::{Emulator, OutField, Overrides, RunSpec, Status, TracedRun};
use crate::systems::verify::emulation_check::{
    CoverageTracker, Options, RunAccumulator, SeedContext, SeedOutcome, eval_seed_with_overrides,
    indirect_hints_from_calls,
};

/// Maximum total guided twin-runs executed in Phase 2 per function.
pub(super) const MAX_GUIDED_RUNS: usize = 1200;
/// Maximum chained override depth on a single corpus candidate.
pub(super) const MAX_OVERRIDE_DEPTH: usize = 6;
/// Maximum mutations attempted per single frontier corpus entry before moving to the next.
pub(super) const MAX_MUTATIONS_PER_CANDIDATE: usize = 320;
/// Maximum havoc multi-site mutations in Stage C.
pub(super) const MAX_HAVOC_RUNS: usize = 120;
/// Maximum corpus entries kept during a single Phase 2 search.
pub(super) const MAX_CORPUS: usize = 128;
/// Maximum runs granted per function on top of [`MAX_GUIDED_RUNS`] to the callee-wide mutations.
pub(super) const MAX_GRANTED_RUNS: usize = 120;
/// Maximum runs granted per function on top of [`MAX_GUIDED_RUNS`] to the last stage.
pub(super) const MAX_BEYOND_RUNS: usize = 2400;
/// Maximum runs granted per function on top of [`MAX_BEYOND_RUNS`] to the passes that follow the
/// last stage's first.
pub(super) const MAX_LATE_RUNS: usize = 1200;

/// A real divergence uncovered by a coverage-guided run.
#[derive(Debug, Clone)]
pub(crate) struct GuidedDiff {
    pub(crate) seed: u64,
    pub(crate) overrides: Overrides,
    pub(crate) detail: Vec<String>,
}

/// Outcome of Phase 2 coverage-guided search so callers distinguish a clean
/// finish from wall-clock timeout or cancellation (avoiding caching starved `not-covered` verdicts).
#[derive(Debug, Clone)]
pub(crate) enum CoverageOutcome {
    Finished,
    TimedOut,
    Cancelled,
    Diff(GuidedDiff),
}

pub(super) struct CorpusEntry {
    pub(super) seed: u64,
    pub(super) overrides: Overrides,
    pub(super) covered: HashSet<(u64, u32)>,
    pub(super) explored: bool,
}

pub(super) fn covers_offset(blocks: &HashSet<(u64, u32)>, offset: u64) -> bool {
    blocks
        .iter()
        .any(|&(start, len)| offset >= start && offset < start + u64::from(len))
}

pub(super) fn active_frontiers<'a>(
    cfg: &'a FunctionCfg,
    tracker: &CoverageTracker<'_>,
) -> Vec<&'a CondBranch> {
    cfg.branches
        .iter()
        .filter(|b| {
            tracker.is_reached(b.offset) && b.has_unreached_side(|side| tracker.is_reached(side))
        })
        .collect()
}

pub(super) fn has_reached_indirect_jump(cfg: &FunctionCfg, tracker: &CoverageTracker<'_>) -> bool {
    cfg.indirect_jumps
        .iter()
        .any(|&off| tracker.is_reached(off))
}

pub(super) fn encode_int_le(val: u64, size: usize) -> Vec<u8> {
    val.to_le_bytes()[..size.min(8)].to_vec()
}

pub(super) fn canonical_overrides(mut ov: Overrides) -> Overrides {
    ov.args.sort_unstable_by_key(|(idx, _)| *idx);
    ov.mem.sort_unstable_by_key(|(addr, _)| *addr);
    ov.calls.sort_unstable_by_key(|(idx, _)| *idx);
    ov.callees.sort_unstable_by_key(|(callee, _)| *callee);
    ov
}

pub(super) struct GuidedRunner<'a, 'b> {
    pub(super) orig: &'a Arc<OrigImage>,
    pub(super) ctx: &'a SeedContext<'a>,
    pub(super) options: &'a Options,
    pub(super) started: Instant,
    pub(super) acc: &'b mut RunAccumulator<'a>,
    pub(super) seen: HashSet<(u64, Overrides)>,
    pub(super) corpus: Vec<CorpusEntry>,
    pub(super) guided_runs: usize,
    /// Runs granted so far on top of [`MAX_GUIDED_RUNS`], and how many of them were used.
    pub(super) granted_runs: usize,
    pub(super) granted_used: usize,
    /// Runs the last stage has used of its allowance, and the allowance.
    pub(super) beyond_runs: usize,
    pub(super) beyond_limit: usize,
    /// Number of fault/hang breakthrough repair bursts invoked for this function.
    pub(super) repairs_used: usize,
    /// The fills of stack objects that rest on a guess about the game's frame, as the call and
    /// the field: a run that carries one counts when the versions agree and is dropped when
    /// they differ, whatever else it overrides.
    pub(super) guessed: HashSet<(usize, OutField)>,
}

/// Whether `overrides` carries one of the `guessed` fills.
pub(super) fn carries_guess(guessed: &HashSet<(usize, OutField)>, overrides: &Overrides) -> bool {
    !guessed.is_empty()
        && overrides.calls.iter().any(|(call, answer)| {
            answer
                .out_field
                .is_some_and(|field| guessed.contains(&(*call, field)))
        })
}

impl<'a, 'b> GuidedRunner<'a, 'b> {
    /// How many guided runs this function may have had by now.
    pub(super) fn run_limit(&self) -> usize {
        MAX_GUIDED_RUNS + self.granted_used
    }

    pub(super) fn budget_left(&self) -> bool {
        self.guided_runs < self.run_limit()
            && !self.acc.tracker.all_reached()
            && !rebyte_core::job_context::is_immediate_stop()
            && self.started.elapsed().as_secs_f64() <= self.options.seconds
    }

    pub(super) fn try_run(
        &mut self,
        emulator: &mut Emulator,
        seed: u64,
        overrides: Overrides,
    ) -> Option<GuidedDiff> {
        self.try_run_inner(emulator, seed, overrides, true)
    }

    pub(super) fn try_run_without_repair(
        &mut self,
        emulator: &mut Emulator,
        seed: u64,
        overrides: Overrides,
    ) -> Option<GuidedDiff> {
        self.try_run_inner(emulator, seed, overrides, false)
    }

    fn try_run_inner(
        &mut self,
        emulator: &mut Emulator,
        seed: u64,
        overrides: Overrides,
        allow_repair: bool,
    ) -> Option<GuidedDiff> {
        if !self.budget_left() {
            return None;
        }
        let overrides = canonical_overrides(overrides);
        if !self.seen.insert((seed, overrides.clone())) {
            return None;
        }
        self.guided_runs += 1;
        let ov_ref = (!overrides.is_empty()).then_some(&overrides);
        let outcome = eval_seed_with_overrides(emulator, self.ctx, seed, ov_ref, true);
        match outcome {
            SeedOutcome::Skipped {
                status, covered, ..
            } => {
                self.acc.record_status(status);
                self.acc.skipped += 1;
                if allow_repair && self.acc.tracker.has_unreached_in(&covered) {
                    if status == Status::Fault {
                        return super::repairs::repair_faulting_breakthrough(
                            self, emulator, seed, &overrides,
                        );
                    }
                    if status == Status::Hang {
                        return super::repairs::repair_hanging_breakthrough(
                            self, emulator, seed, &overrides,
                        );
                    }
                }
                None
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
                        overrides,
                        covered,
                        explored: false,
                    });
                }
                None
            }
            SeedOutcome::Differs { .. } if carries_guess(&self.guessed, &overrides) => {
                self.acc.skipped += 1;
                None
            }
            SeedOutcome::Differs { seed, detail } => Some(GuidedDiff {
                seed,
                overrides,
                detail,
            }),
        }
    }

    pub(super) fn trace_game(
        &self,
        emulator: &mut Emulator,
        seed: u64,
        overrides: &Overrides,
    ) -> TracedRun {
        self.trace_game_steps(emulator, seed, overrides, None)
    }

    /// The run of our candidate for `seed` with `overrides`.
    fn our_spec<'s>(&'s self, seed: u64, overrides: Option<&'s Overrides>) -> RunSpec<'s> {
        let preserved =
            (!self.ctx.preserved_volatiles.is_empty()).then_some(self.ctx.preserved_volatiles);
        let call_sites = (!self.ctx.call_sites.is_empty()).then_some(self.ctx.call_sites);
        RunSpec {
            entry: self.ctx.linked.entry,
            low: self.ctx.address,
            high: self.ctx.address,
            extra: &self.ctx.linked.code,
            seed,
            own: self.ctx.own,
            signatures: self.ctx.signatures,
            preserved_volatiles: preserved,
            probes: self.ctx.probes,
            noreturn: self.ctx.noreturn,
            field_offsets: self.ctx.field_offsets,
            extra_ints: self.ctx.extra_ints,
            extra_floats: self.ctx.extra_floats,
            extra_ptrs: self.ctx.extra_ptrs,
            extra_pointers: self.ctx.extra_pointers,
            signed_results: self.ctx.signed_results,
            counted_objects: self.ctx.counted_objects,
            overrides,
            call_sites,
            indirect_hints: &[],
            indirect_stack_slots: self.ctx.call_sites.max_arity.saturating_sub(4),
            need_coverage: false,
        }
    }

    /// A traced run of our candidate for `seed` with `overrides`, with room for `steps`
    /// executed instructions in the trace.
    pub(super) fn trace_ours_steps(
        &self,
        emulator: &mut Emulator,
        seed: u64,
        overrides: &Overrides,
        steps: usize,
    ) -> TracedRun {
        let ov_ref = (!overrides.is_empty()).then_some(overrides);
        emulator.run_traced_steps(&self.our_spec(seed, ov_ref), steps)
    }

    /// [`Self::trace_game`], with room for `steps` executed instructions in the trace when given.
    pub(super) fn trace_game_steps(
        &self,
        emulator: &mut Emulator,
        seed: u64,
        overrides: &Overrides,
        steps: Option<usize>,
    ) -> TracedRun {
        let ov_ref = (!overrides.is_empty()).then_some(overrides);
        let preserved =
            (!self.ctx.preserved_volatiles.is_empty()).then_some(self.ctx.preserved_volatiles);
        let indirect_stack_slots = self.ctx.call_sites.max_arity.saturating_sub(4);
        let hints = if !self.ctx.call_sites.is_empty() {
            let recomp = emulator.run(&self.our_spec(seed, ov_ref));
            indirect_hints_from_calls(&recomp.calls)
        } else {
            Vec::new()
        };
        let spec = RunSpec {
            entry: self.ctx.address,
            low: self.ctx.address,
            high: self.ctx.address + self.ctx.size as u64,
            extra: &[],
            seed,
            own: self.ctx.own,
            signatures: self.ctx.signatures,
            preserved_volatiles: preserved,
            probes: self.ctx.probes,
            noreturn: self.ctx.noreturn,
            field_offsets: self.ctx.field_offsets,
            extra_ints: self.ctx.extra_ints,
            extra_floats: self.ctx.extra_floats,
            extra_ptrs: self.ctx.extra_ptrs,
            extra_pointers: self.ctx.extra_pointers,
            signed_results: self.ctx.signed_results,
            counted_objects: self.ctx.counted_objects,
            overrides: ov_ref,
            call_sites: None,
            indirect_hints: &hints,
            indirect_stack_slots,
            need_coverage: false,
        };
        match steps {
            Some(limit) => emulator.run_traced_steps(&spec, limit),
            None => emulator.run_traced(&spec),
        }
    }
}

/// Runs Phase 2 coverage-guided seeding after Phase 1 agrees on every run yet leaves
/// instructions unreached. Returns `Diff` if a guided input uncovered a real behavioral
/// difference, `TimedOut` if the wall-clock budget expired, `Cancelled` if stopped, or `Finished`.
pub(crate) fn improve_coverage<'a>(
    orig: &'a Arc<OrigImage>,
    ctx: &'a SeedContext<'a>,
    cfg: &FunctionCfg,
    options: &'a Options,
    started: Instant,
    acc: &mut RunAccumulator<'a>,
) -> Result<CoverageOutcome, crate::Error> {
    if acc.tracker.all_reached() {
        return Ok(CoverageOutcome::Finished);
    }
    if rebyte_core::job_context::is_immediate_stop() {
        return Ok(CoverageOutcome::Cancelled);
    }
    if started.elapsed().as_secs_f64() > options.seconds {
        return Ok(CoverageOutcome::TimedOut);
    }
    if active_frontiers(cfg, &acc.tracker).is_empty()
        && !has_reached_indirect_jump(cfg, &acc.tracker)
    {
        return Ok(CoverageOutcome::Finished);
    }

    let phase1_corpus: Vec<(u64, HashSet<(u64, u32)>)> = std::mem::take(&mut acc.corpus_seeds)
        .into_iter()
        .take(64)
        .collect();

    let (diff, overran) = Emulator::with_cached(orig.clone(), ctx.linked, |emulator| {
        let mut runner = GuidedRunner {
            orig,
            ctx,
            options,
            started,
            acc,
            seen: HashSet::new(),
            corpus: Vec::new(),
            guided_runs: 0,
            granted_runs: 0,
            granted_used: 0,
            beyond_runs: 0,
            beyond_limit: MAX_BEYOND_RUNS,
            repairs_used: 0,
            guessed: HashSet::new(),
        };

        let mut traced_cache: Vec<(usize, TracedRun)> = Vec::new();
        let diff = 'stages: {
            // Stage A: fast pointer-dictionary & extreme-profile burst.
            if let Some(diff) = super::search_stages::pointer_burst_stage(&mut runner, emulator) {
                break 'stages Some(diff);
            }
            if !runner.budget_left() {
                break 'stages None;
            }

            // Seed corpus directly with Phase 1 coverage-increasing witness blocks (no replay needed).
            for (seed, covered) in phase1_corpus {
                if runner.corpus.len() >= MAX_CORPUS {
                    break;
                }
                runner.corpus.push(CorpusEntry {
                    seed,
                    overrides: Overrides::default(),
                    covered,
                    explored: false,
                });
            }

            // Stage B: frontier-guided surgical mutations with iterative corpus growth.
            if let Some(diff) = super::search_stages::frontier_mutation_stage(
                &mut runner,
                emulator,
                cfg,
                &mut traced_cache,
            ) {
                break 'stages Some(diff);
            }
            if !runner.budget_left() {
                break 'stages None;
            }

            // Stage C: deterministic multi-site havoc on traced frontier candidates.
            super::search_stages::random_edit_stage(&mut runner, emulator, cfg, &traced_cache)
        };
        // The time limit as the stages above met it: what follows must not turn a search that
        // ended in time into one that ran out of it.
        let overran = started.elapsed().as_secs_f64() > options.seconds;
        // Stage D: overrides the stages above do not make, on runs of their own.
        let diff = match diff {
            None if !overran => super::last_stage::last_stage(&mut runner, emulator, cfg),
            found => found,
        };
        if diff.is_none() {
            super::explain::report(&runner, emulator, cfg, traced_cache);
        }
        (diff, overran)
    })?;

    if let Some(diff) = diff {
        return Ok(CoverageOutcome::Diff(diff));
    }
    if rebyte_core::job_context::is_immediate_stop() {
        return Ok(CoverageOutcome::Cancelled);
    }
    if !acc.tracker.all_reached() && overran {
        return Ok(CoverageOutcome::TimedOut);
    }
    Ok(CoverageOutcome::Finished)
}
