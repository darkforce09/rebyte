//! Last stage of the coverage search: overrides the stages before it do not make, tried for
//! every corpus entry that passes a branch still open.
//!
//! It starts when those stages have ended and runs on an allowance of its own, so what they
//! reach, and when they stop, does not depend on it: it can only add. In the same way its own
//! later passes (every case of a `switch`, the branches a long run passes late, and branches
//! turned by trial) start when its first pass has ended, on a further allowance.

use std::collections::{HashMap, HashSet};

use super::call_writes::{
    Refill, push_cell_write_overrides, push_out_field_overrides, push_refill_overrides,
};
use super::concolic::{
    build_concolic_overrides, candidate_flip_values, compare_of, concolic_overrides,
    is_flag_setter, push_arg_override, push_call_override,
};
use super::refill::confirmed_refills;
use super::search::{
    GuidedDiff, GuidedRunner, MAX_LATE_RUNS, MAX_OVERRIDE_DEPTH, active_frontiers, covers_offset,
    encode_int_le,
};
use super::switch_cases::switch_overrides;
use super::targeted_mutations::{build_targeted_mutations, collect_hints};
use super::trial_solver::{MAX_TRIALS, trial_pass};
use super::way_search::{WayBudget, way_pass};
use crate::engines::binary::disasm::{CondBranch, FunctionCfg, Ways};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::signature::Signature;
use crate::engines::emulator::{
    Emulator, ExecTraceStep, Overrides, SliceTarget, TRACE_STEP_LIMIT, TracedRun,
    backward_slice_steps, is_overridable_mem,
};
use crate::systems::verify::emulation_check::SeedContext;

/// Most solver overrides for one branch. The solver serves the branches of a run in the order
/// the run passes them until its list is full, so a function's later branches can get none
/// there; here every branch gets a share.
const PER_BRANCH: usize = 6;

/// Most solver overrides for all branches of one traced run.
const MAX_BRANCH_OVERRIDES: usize = 96;

/// Most overrides that give a cell the value its compare needs a constant apart.
const MAX_SHIFTED_CELLS: usize = 48;

/// Most overrides that put a signed 32-bit extreme into a compared value.
const MAX_EXTREME_OVERRIDES: usize = 32;

/// The largest and the smallest signed 32-bit value.
const EXTREMES: [u64; 2] = [0x7fff_ffff, 0x8000_0000];

/// How many executed instructions the late pass traces: room for a run to show the branches it
/// passes behind a loop or two.
const LONG_TRACE_STEPS: usize = 8 * TRACE_STEP_LIMIT;

/// How many corpus entries each `switch` is tried from.
const ENTRIES_PER_SWITCH: usize = 2;

/// The lists of one traced run, each with a limit of its own so no kind takes another's place.
struct Added<'a> {
    orig: &'a OrigImage,
    signatures: &'a HashMap<u64, Signature>,
    base_ov: &'a Overrides,
    traced: &'a TracedRun,
    shifted: Vec<Overrides>,
    out_fields: Vec<Overrides>,
    refills: Vec<Refill>,
    extremes: Vec<Overrides>,
    cell_writes: Vec<Overrides>,
}

impl Added<'_> {
    /// For memory a compare depends on, read at step `read` before step `before`: a call that
    /// fills the field of a local object, also one the function had cleared first, the 32-bit
    /// extremes, and a call that changes the cell.
    fn memory(&mut self, read: &ExecTraceStep, before: usize, targets: &[u64]) {
        push_out_field_overrides(
            &mut self.out_fields,
            self.base_ov,
            self.traced,
            self.signatures,
            read,
            before,
            targets,
        );
        push_refill_overrides(
            &mut self.refills,
            self.base_ov,
            self.traced,
            self.signatures,
            read,
            before,
            targets,
        );
        let width = usize::from(read.mem_width.clamp(1, 8));
        if !is_overridable_mem(self.orig, read.mem_read_addr, width) {
            return;
        }
        // A test like `capacity < count + 1` behind `count >= capacity` goes the other way only
        // where `count + 1` overflows.
        if width == 4
            && !self
                .base_ov
                .mem
                .iter()
                .any(|(a, _)| *a == read.mem_read_addr)
        {
            for value in EXTREMES {
                if self.extremes.len() < MAX_EXTREME_OVERRIDES {
                    let mut ov = self.base_ov.clone();
                    ov.mem.push((read.mem_read_addr, encode_int_le(value, 4)));
                    self.extremes.push(ov);
                }
            }
        }
        push_cell_write_overrides(&mut self.cell_writes, self.base_ov, read, targets);
    }

    /// For a cell that reaches the left side of `cmp` a small constant apart (`lea rdi, [rax +
    /// 0x10]; test rdi, rdi`): the values with which the left side takes each of `targets`.
    fn shifted_cell(&mut self, read: &ExecTraceStep, cmp: &ExecTraceStep, targets: &[u64]) {
        let addr = read.mem_read_addr;
        let width = usize::from(read.mem_width.clamp(1, 8));
        if !is_overridable_mem(self.orig, addr, width)
            || self.base_ov.mem.iter().any(|(a, _)| *a == addr)
        {
            return;
        }
        let seen = self
            .traced
            .reads
            .iter()
            .find(|event| event.address == addr && event.size == width);
        let Some(event) = seen else {
            return;
        };
        let delta = cmp.lhs_val.wrapping_sub(event.value) as i64;
        if delta == 0 || delta.unsigned_abs() > 0x4000 {
            return;
        }
        for &target in targets {
            if self.shifted.len() < MAX_SHIFTED_CELLS {
                let mut ov = self.base_ov.clone();
                let value = target.wrapping_sub(delta as u64);
                ov.mem.push((addr, encode_int_le(value, width)));
                self.shifted.push(ov);
            }
        }
    }

    /// For an integer entry argument a compare depends on: the values solved through a
    /// constant shift, and the 32-bit extremes.
    fn argument(&mut self, slot: usize, cmp: &ExecTraceStep) {
        if self.base_ov.args.iter().any(|(i, _)| *i == slot) {
            return;
        }
        if let Some(input) = self.traced.inputs.iter().find(|a| a.index == slot) {
            for solved in shifted_solutions(cmp, input.value) {
                push_arg_override(&mut self.shifted, self.base_ov, slot, solved, false);
            }
        }
        for value in EXTREMES {
            if self.extremes.len() < MAX_EXTREME_OVERRIDES {
                let mut ov = self.base_ov.clone();
                ov.args.push((slot, value));
                self.extremes.push(ov);
            }
        }
    }
}

/// Values for an origin that reached the compare shifted by a small constant (`sub eax, 1` once
/// per `switch` case): `origin = other - delta`, in 64 and in 32 bits.
fn shifted_solutions(cmp: &ExecTraceStep, origin_value: u64) -> Vec<u64> {
    let mut found = Vec::new();
    for (this_side, other_side) in [(cmp.lhs_val, cmp.rhs_val), (cmp.rhs_val, cmp.lhs_val)] {
        let wide = this_side.wrapping_sub(origin_value) as i64;
        let narrow = i64::from(this_side.wrapping_sub(origin_value) as u32 as i32);
        for (delta, mask) in [(wide, u64::MAX), (narrow, 0xffff_ffff)] {
            let solved = other_side.wrapping_sub(delta as u64) & mask;
            if delta != 0 && delta.unsigned_abs() <= 0x4000 && !found.contains(&solved) {
                found.push(solved);
            }
        }
    }
    found
}

/// What [`added_overrides`] makes of one traced run: overrides to run as they are, and requests
/// that run only when our candidate's own run bears them out.
pub(super) struct AddedOverrides {
    pub(super) usual: Vec<Overrides>,
    pub(super) refills: Vec<Refill>,
}

/// The overrides of this stage for one traced run, for the branches of `frontiers` it passes at
/// step `from_step` or later: the solver's own for every branch, with arithmetic taken for a
/// flag setter too, then the kinds the solver does not make.
pub(super) fn added_overrides(
    orig: &OrigImage,
    ctx: &SeedContext<'_>,
    base_ov: &Overrides,
    traced: &TracedRun,
    frontiers: &[&CondBranch],
    from_step: usize,
) -> AddedOverrides {
    let steps = &traced.exec_steps;
    let by_va: HashMap<u64, &CondBranch> = frontiers
        .iter()
        .map(|b| (ctx.address.saturating_add(b.offset), *b))
        .collect();
    let mut usual: Vec<Overrides> = Vec::new();
    let mut added = Added {
        orig,
        signatures: ctx.signatures,
        base_ov,
        traced,
        shifted: Vec::new(),
        out_fields: Vec::new(),
        refills: Vec::new(),
        extremes: Vec::new(),
        cell_writes: Vec::new(),
    };
    let mut seen = HashSet::new();
    for (idx, step) in steps.iter().enumerate() {
        let Some(branch) = by_va.get(&step.va).filter(|_| step.op_kind == 2) else {
            continue;
        };
        if !seen.insert(step.va) || idx < from_step {
            continue;
        }
        if usual.len() < MAX_BRANCH_OVERRIDES {
            let mut own = concolic_overrides(orig, ctx, base_ov, traced, &[*branch], true);
            own.truncate(PER_BRANCH.min(MAX_BRANCH_OVERRIDES - usual.len()));
            usual.extend(own);
        }
        let Some(cmp_idx) = compare_of(steps, idx, |kind| is_flag_setter(kind, true)) else {
            continue;
        };
        let cmp = steps[cmp_idx];
        let targets = candidate_flip_values(&cmp);
        if cmp.mem_read_addr != 0 {
            added.memory(&cmp, cmp_idx, &targets);
        }
        let is_float = (cmp.reads_regs >> 16) != 0;
        let slice = backward_slice_steps(steps, SliceTarget::StepIndex(cmp_idx), 20);
        for origin in &slice {
            if origin.mem_read_addr != 0 && origin.va != cmp.va {
                added.memory(origin, cmp_idx, &targets);
                added.shifted_cell(origin, &cmp, &targets);
            }
            let call_idx = origin.after_calls as usize;
            if origin.op_kind == 3
                && !is_float
                && let Some(answer) = traced.call_returns.get(call_idx)
            {
                for solved in shifted_solutions(&cmp, answer.rax) {
                    push_call_override(&mut added.shifted, base_ov, call_idx, solved, false);
                }
            }
        }
        // A compare that depends on entry registers only, with no load and no call between.
        let root = slice.first().copied().unwrap_or(cmp);
        let from_entry = root.after_calls == 0
            && cmp.mem_read_addr == 0
            && !is_float
            && !slice.iter().any(|s| s.mem_read_addr != 0 || s.op_kind == 3);
        if from_entry {
            let mut entry_regs = 0u32;
            let mut written_before = 0u32;
            for step in &slice {
                entry_regs |= step.reads_regs & !written_before;
                written_before |= step.writes_regs;
            }
            for (slot, register_bit) in [(0usize, 1u32), (1, 2), (2, 8), (3, 9)] {
                if (entry_regs & (1u32 << register_bit)) != 0 {
                    added.argument(slot, &cmp);
                }
            }
        }
    }
    usual.extend(added.shifted);
    usual.extend(added.out_fields);
    usual.extend(added.extremes);
    usual.extend(added.cell_writes);
    AddedOverrides {
        usual,
        refills: added.refills,
    }
}

/// One pass over the corpus: for each entry not in `visited` that passes a branch still open,
/// traces the game's run and tries [`added_overrides`] on it. An entry the stages before never
/// mutated, because this stage found it or their runs ran out, gets their mutations as well, so
/// the search goes on from what this stage reaches.
///
/// With `late`, the trace has room for [`LONG_TRACE_STEPS`] and only the branches behind the
/// usual trace's end are worked on: the others had their turn in a pass without it.
fn frontier_pass(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    cfg: &FunctionCfg,
    visited: &mut HashSet<usize>,
    late: bool,
) -> Option<GuidedDiff> {
    while runner.beyond_left() {
        let frontiers = active_frontiers(cfg, &runner.acc.tracker);
        let next = (0..runner.corpus.len()).find(|idx| {
            let entry = &runner.corpus[*idx];
            !visited.contains(idx)
                && entry.overrides.depth() < MAX_OVERRIDE_DEPTH
                && frontiers
                    .iter()
                    .any(|b| covers_offset(&entry.covered, b.offset))
        });
        let Some(idx) = next else {
            break;
        };
        visited.insert(idx);
        let entry = &runner.corpus[idx];
        let (seed, base_ov, explored) = (entry.seed, entry.overrides.clone(), entry.explored);
        let hit: Vec<&CondBranch> = frontiers
            .into_iter()
            .filter(|b| covers_offset(&entry.covered, b.offset))
            .collect();
        let (batch, refills) = if late {
            let traced = runner.trace_game_steps(emulator, seed, &base_ov, Some(LONG_TRACE_STEPS));
            if traced.exec_steps.len() <= TRACE_STEP_LIMIT {
                continue;
            }
            let added = added_overrides(
                runner.orig,
                runner.ctx,
                &base_ov,
                &traced,
                &hit,
                TRACE_STEP_LIMIT,
            );
            (added.usual, added.refills)
        } else {
            let traced = runner.trace_game(emulator, seed, &base_ov);
            let added = added_overrides(runner.orig, runner.ctx, &base_ov, &traced, &hit, 0);
            let mut batch = added.usual;
            if !explored {
                batch.extend(build_concolic_overrides(
                    runner.orig,
                    runner.ctx,
                    &base_ov,
                    &traced,
                    &hit,
                ));
                batch.extend(build_targeted_mutations(
                    runner.orig,
                    runner.ctx,
                    &base_ov,
                    &traced,
                    &collect_hints(&hit),
                ));
            }
            (batch, added.refills)
        };
        let batch: Vec<(u64, Overrides)> = batch.into_iter().map(|ov| (seed, ov)).collect();
        if let Some(diff) = runner.try_run_beyond(emulator, batch) {
            return Some(diff);
        }
        let guessed: Vec<(u64, Overrides)> =
            confirmed_refills(runner, emulator, seed, &base_ov, refills)
                .into_iter()
                .map(|ov| (seed, ov))
                .collect();
        if let Some(diff) = runner.try_run_beyond(emulator, guessed) {
            return Some(diff);
        }
    }
    None
}

/// For each indirect jump of the function a corpus entry passes: every index its range check
/// admits, tried from the first entries that pass it. `done` holds the jumps already tried.
fn switch_pass(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    cfg: &FunctionCfg,
    done: &mut HashSet<u64>,
) -> Option<GuidedDiff> {
    for &offset in &cfg.indirect_jumps {
        if !runner.beyond_left() {
            break;
        }
        let passing: Vec<usize> = (0..runner.corpus.len())
            .filter(|idx| {
                let entry = &runner.corpus[*idx];
                entry.overrides.depth() < MAX_OVERRIDE_DEPTH
                    && covers_offset(&entry.covered, offset)
            })
            .take(ENTRIES_PER_SWITCH)
            .collect();
        if passing.is_empty() || !done.insert(offset) {
            continue;
        }
        let jump_va = runner.ctx.address.saturating_add(offset);
        for idx in passing {
            let (seed, base_ov) = (
                runner.corpus[idx].seed,
                runner.corpus[idx].overrides.clone(),
            );
            let traced = runner.trace_game(emulator, seed, &base_ov);
            let batch: Vec<(u64, Overrides)> =
                switch_overrides(runner.orig, &base_ov, &traced, jump_va)
                    .into_iter()
                    .map(|ov| (seed, ov))
                    .collect();
            if let Some(diff) = runner.try_run_beyond(emulator, batch) {
                return Some(diff);
            }
        }
    }
    None
}

/// Stage D. Its first pass is [`frontier_pass`] over the corpus the stages before left. When
/// that has ended, the later passes run on a further allowance for as long as they add corpus
/// entries: the cases of each `switch`, the branches behind the usual trace's end, the branches
/// a trial of input values turns, each open jump on its own with the way back to it, and the
/// first pass again for the entries these found.
pub(super) fn last_stage(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    cfg: &FunctionCfg,
) -> Option<GuidedDiff> {
    let mut visited: HashSet<usize> = HashSet::new();
    if let Some(diff) = frontier_pass(runner, emulator, cfg, &mut visited, false) {
        return Some(diff);
    }
    runner.beyond_limit = runner.beyond_runs + MAX_LATE_RUNS;
    let mut late_visited: HashSet<usize> = HashSet::new();
    let mut switches_done: HashSet<u64> = HashSet::new();
    let mut trial_visited: HashSet<usize> = HashSet::new();
    let mut trial_counts: HashMap<u64, usize> = HashMap::new();
    let mut trials = MAX_TRIALS;
    let function = runner.ctx.address;
    let ways = Ways::of(&runner.orig.read(function, runner.ctx.size), function);
    let mut way_budget = WayBudget::new();
    loop {
        let entries_before = runner.corpus.len();
        if let Some(diff) = switch_pass(runner, emulator, cfg, &mut switches_done) {
            return Some(diff);
        }
        if let Some(diff) = frontier_pass(runner, emulator, cfg, &mut late_visited, true) {
            return Some(diff);
        }
        let turned = trial_pass(
            runner,
            emulator,
            cfg,
            &mut trial_visited,
            &mut trial_counts,
            &mut trials,
        );
        if turned.is_some() {
            return turned;
        }
        if let Some(ways) = &ways
            && let Some(diff) = way_pass(runner, emulator, cfg, ways, &mut way_budget)
        {
            return Some(diff);
        }
        if let Some(diff) = frontier_pass(runner, emulator, cfg, &mut visited, false) {
            return Some(diff);
        }
        if runner.corpus.len() == entries_before || !runner.beyond_left() {
            return None;
        }
    }
}
