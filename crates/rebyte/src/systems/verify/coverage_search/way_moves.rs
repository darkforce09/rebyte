//! What a game trace shows of an open jump, and the inputs made for one jump of one run.
//!
//! Shared by the way search and by the report of what became of the candidates.

use std::collections::HashSet;

use super::concolic::{
    build_concolic_overrides, compare_of, is_flag_setter, push_arg_override, push_call_override,
    push_mem_override,
};
use super::last_stage::added_overrides;
use super::search::{GuidedRunner, canonical_overrides};
use super::targeted_mutations::{build_targeted_mutations, collect_hints};
use crate::engines::binary::disasm::CondBranch;
use crate::engines::emulator::seeded_values::ARENA;
use crate::engines::emulator::{
    ExecTraceStep, Overrides, SliceTarget, TRACE_STEP_LIMIT, TracedRun, backward_slice_steps,
    is_overridable_mem,
};

/// How many executed instructions a trace of the way search has room for.
pub(super) const WAY_TRACE_STEPS: usize = 8 * TRACE_STEP_LIMIT;

/// Objects for a pointer cell that holds none: writable memory nothing else points to.
const FRESH_OBJECTS: [u64; 2] = [ARENA + 0x5_0000, ARENA + 0x6_0000];

/// Most inputs that put one side of a compare just above or below the other.
const MAX_NEIGHBOURS: usize = 24;

/// Most pointer cells of one compare that are given an object.
const MAX_POINTER_CELLS: usize = 3;

/// What the game's trace with one input shows of a jump.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Fate {
    /// The jump went to the side no counted run has taken.
    Turned,
    /// The run passes the jump as before.
    Unchanged,
    /// The run no longer comes to the jump: the instruction it left the ways to it at.
    Left(u64),
    /// The trace ends before the jump while still on a way to it: its last instruction.
    Stopped(u64),
}

/// What `steps` show of the conditional jump at `jump`, whose side at `wanted` is the one to
/// reach. `ways` holds the instructions from which the jump can be reached.
pub(super) fn fate(steps: &[ExecTraceStep], jump: u64, wanted: u64, ways: &HashSet<u64>) -> Fate {
    // A trace that ends with the jump took it out of the function: it passed the jump and
    // nothing of the wanted side ran.
    let mut passed = steps
        .last()
        .is_some_and(|last| last.op_kind == 2 && last.va == jump);
    for pair in steps.windows(2) {
        if pair[0].op_kind == 2 && pair[0].va == jump {
            if pair[1].va == wanted {
                return Fate::Turned;
            }
            passed = true;
        }
    }
    if passed {
        return Fate::Unchanged;
    }
    // A run that is off the ways cannot come back to them, so the first step off is the only one.
    let left = steps
        .windows(2)
        .find(|pair| ways.contains(&pair[0].va) && !ways.contains(&pair[1].va));
    match left {
        Some(pair) => Fate::Left(pair[0].va),
        None => Fate::Stopped(steps.last().map_or(0, |step| step.va)),
    }
}

/// How many instructions the run of `steps` ran before it left the instructions of `ways`.
pub(super) fn steps_on_the_ways(steps: &[ExecTraceStep], ways: &HashSet<u64>) -> usize {
    steps
        .windows(2)
        .position(|pair| ways.contains(&pair[0].va) && !ways.contains(&pair[1].va))
        .unwrap_or(0)
}

/// Where the run of `steps` goes from its first passing of the jump at `va`.
pub(super) fn side_taken(steps: &[ExecTraceStep], va: u64) -> Option<u64> {
    steps
        .windows(2)
        .find(|pair| pair[0].op_kind == 2 && pair[0].va == va)
        .map(|pair| pair[1].va)
}

/// Values for an input of value `origin` that reaches one side of `cmp` unchanged or a small
/// constant apart: what puts that side one above and one below the other side, in 64 and in 32
/// bits. An ordered test (`n > capacity`) turns only there, not where the two sides are equal.
fn neighbours(cmp: &ExecTraceStep, origin: u64) -> Vec<u64> {
    let mut found = Vec::new();
    for (this_side, other_side) in [(cmp.lhs_val, cmp.rhs_val), (cmp.rhs_val, cmp.lhs_val)] {
        let wide = this_side.wrapping_sub(origin) as i64;
        let narrow = i64::from(this_side.wrapping_sub(origin) as u32 as i32);
        for (delta, mask) in [(wide, u64::MAX), (narrow, 0xffff_ffff)] {
            if delta.unsigned_abs() > 0x4000 {
                continue;
            }
            for step in [1u64, u64::MAX] {
                let solved = other_side.wrapping_sub(delta as u64).wrapping_add(step) & mask;
                if !found.contains(&solved) {
                    found.push(solved);
                }
            }
        }
    }
    found
}

/// For the integer compare of `branch` in `traced`: each cell, call result and entry argument
/// it depends on, set to the [`neighbours`] of the other side.
fn neighbour_overrides(
    runner: &GuidedRunner<'_, '_>,
    base_ov: &Overrides,
    traced: &TracedRun,
    branch: &CondBranch,
) -> Vec<Overrides> {
    let steps = &traced.exec_steps;
    let jump = runner.ctx.address.saturating_add(branch.offset);
    let mut made = Vec::new();
    let passing = steps
        .iter()
        .position(|step| step.op_kind == 2 && step.va == jump);
    let found = passing.and_then(|at| compare_of(steps, at, |kind| is_flag_setter(kind, true)));
    let Some(compare) = found.filter(|at| (steps[*at].reads_regs >> 16) == 0) else {
        return made;
    };
    let cmp = steps[compare];
    let slice = backward_slice_steps(steps, SliceTarget::StepIndex(compare), 20);
    for origin in &slice {
        let width = usize::from(origin.mem_width.clamp(1, 8));
        let addr = origin.mem_read_addr;
        if addr != 0 && is_overridable_mem(runner.orig, addr, width) {
            let read = traced
                .reads
                .iter()
                .find(|event| event.address == addr && event.size == width);
            for solved in read
                .map(|event| neighbours(&cmp, event.value))
                .unwrap_or_default()
            {
                push_mem_override(&mut made, base_ov, addr, width, solved);
            }
        }
        let call = origin.after_calls as usize;
        if origin.op_kind == 3
            && let Some(answer) = traced.call_returns.get(call)
        {
            for solved in neighbours(&cmp, answer.rax) {
                push_call_override(&mut made, base_ov, call, solved, false);
            }
        }
    }
    // Registers the slice reads before anything in it writes them hold entry arguments, when
    // the slice starts before the first call.
    if slice.first().is_some_and(|root| root.after_calls == 0) {
        let mut entry_regs = 0u32;
        let mut written_before = 0u32;
        for step in &slice {
            entry_regs |= step.reads_regs & !written_before;
            written_before |= step.writes_regs;
        }
        for (slot, register_bit) in [(0usize, 1u32), (1, 2), (2, 8), (3, 9)] {
            let input = traced.inputs.iter().find(|input| input.index == slot);
            if (entry_regs & (1u32 << register_bit)) != 0
                && let Some(input) = input
            {
                for solved in neighbours(&cmp, input.value) {
                    push_arg_override(&mut made, base_ov, slot, solved, false);
                }
            }
        }
    }
    made
}

/// Inputs for one jump of one run.
pub(super) struct Candidates {
    pub(super) list: Vec<Overrides>,
    /// How many of the first are aimed at what the jump's compare depends on. The others are
    /// the hint-driven mutations of the earlier stages.
    pub(super) aimed: usize,
}

/// The inputs the last stage makes for `branch` alone from `traced`, the run with `base_ov`,
/// each once and `most` at most, the aimed ones first, and with them the [`neighbours`] of its
/// compare.
pub(super) fn candidates_of(
    runner: &GuidedRunner<'_, '_>,
    base_ov: &Overrides,
    traced: &TracedRun,
    branch: &CondBranch,
    most: usize,
) -> Candidates {
    let hit = [branch];
    let mut made = added_overrides(runner.orig, runner.ctx, base_ov, traced, &hit, 0).usual;
    made.extend(build_concolic_overrides(
        runner.orig,
        runner.ctx,
        base_ov,
        traced,
        &hit,
    ));
    let aimed_made = made.len();
    made.extend(build_targeted_mutations(
        runner.orig,
        runner.ctx,
        base_ov,
        traced,
        &collect_hints(&hit),
    ));
    let mut seen = HashSet::new();
    let mut list: Vec<Overrides> = Vec::new();
    let mut aimed = 0usize;
    for (index, ov) in made.into_iter().enumerate() {
        let ov = canonical_overrides(ov);
        if list.len() < most && seen.insert(ov.clone()) {
            list.push(ov);
            aimed += usize::from(index < aimed_made);
        }
    }
    // The neighbours come on top of `most`, behind the other aimed inputs: they take no place
    // from the lists.
    let near: Vec<Overrides> = neighbour_overrides(runner, base_ov, traced, branch)
        .into_iter()
        .map(canonical_overrides)
        .filter(|ov| seen.insert(ov.clone()))
        .take(MAX_NEIGHBOURS)
        .collect();
    let before = list.len();
    list.splice(aimed..aimed, near);
    aimed += list.len() - before;
    Candidates { list, aimed }
}

/// How many conditional jumps before and after an instruction count as deciding whether it ran.
const HISTORY_SPAN: usize = 6;

/// Most jumps named for another history of one open jump.
const HISTORY_JUMPS: usize = 16;

/// The conditional jumps of `traced` that may decide which value the jump at `jump` tests: those
/// the run passes within [`HISTORY_SPAN`] jumps before or after an instruction its compare takes
/// a value from. A flag cleared on one way and set on another is such a value: the compare
/// leads back to the instruction that cleared it and to no input, and the jumps around that
/// instruction chose the way. Nearest the compare first, each address once.
pub(super) fn deciding_jumps(traced: &TracedRun, jump: u64) -> Vec<u64> {
    let steps = &traced.exec_steps;
    let mut found: Vec<u64> = Vec::new();
    let passing = steps
        .iter()
        .position(|step| step.op_kind == 2 && step.va == jump);
    let compare = passing
        .and_then(|at| compare_of(steps, at, |kind| is_flag_setter(kind, true) || kind == 6));
    let (Some(at), Some(compare)) = (passing, compare) else {
        return found;
    };
    // The steps of the slice by their place in the trace, from the compare backward.
    let slice = backward_slice_steps(steps, SliceTarget::StepIndex(compare), 20);
    let mut defining: Vec<usize> = Vec::new();
    let mut before = compare + 1;
    for wanted in slice.iter().rev() {
        let Some(index) = (0..before).rev().find(|&index| steps[index] == *wanted) else {
            break;
        };
        defining.push(index);
        before = index;
    }
    let passed: Vec<usize> = (0..at).filter(|&index| steps[index].op_kind == 2).collect();
    for index in defining {
        let behind = passed.partition_point(|&passed_at| passed_at < index);
        let from = behind.saturating_sub(HISTORY_SPAN);
        let to = (behind + HISTORY_SPAN).min(passed.len());
        let near = passed[from..behind].iter().rev().chain(&passed[behind..to]);
        for &passed_at in near {
            let va = steps[passed_at].va;
            if va != jump && !found.contains(&va) && found.len() < HISTORY_JUMPS {
                found.push(va);
            }
        }
    }
    found
}

/// `base_ov` without one of the inputs it sets, for each such input the compare of `branch`
/// depends on in `traced`. A corpus entry may hold the very input that turns the jump, at the
/// value it needed to come this far; the lists leave an input alone that is already set, so
/// they are asked again without it.
pub(super) fn bases_without_an_input(
    runner: &GuidedRunner<'_, '_>,
    base_ov: &Overrides,
    traced: &TracedRun,
    branch: &CondBranch,
) -> Vec<Overrides> {
    let steps = &traced.exec_steps;
    let jump = runner.ctx.address.saturating_add(branch.offset);
    let mut made: Vec<Overrides> = Vec::new();
    let passing = steps
        .iter()
        .position(|step| step.op_kind == 2 && step.va == jump);
    let compare = passing
        .and_then(|at| compare_of(steps, at, |kind| is_flag_setter(kind, true) || kind == 6));
    let Some(compare) = compare else {
        return made;
    };
    let slice = backward_slice_steps(steps, SliceTarget::StepIndex(compare), 20);
    let mut add = |without: Overrides| {
        if !made.contains(&without) {
            made.push(without);
        }
    };
    for origin in &slice {
        let addr = origin.mem_read_addr;
        if addr != 0 && base_ov.mem.iter().any(|(set, _)| *set == addr) {
            let mut without = base_ov.clone();
            without.mem.retain(|(set, _)| *set != addr);
            add(without);
        }
        let call = origin.after_calls as usize;
        if origin.op_kind == 3 && base_ov.calls.iter().any(|(set, _)| *set == call) {
            let mut without = base_ov.clone();
            without.calls.retain(|(set, _)| *set != call);
            add(without);
        }
    }
    made
}

/// For the jump at `jump` in `traced`, the run with `base_ov`: an object for each pointer cell
/// its compare reads through. A compared cell that lies behind a pointer holding no object is
/// at an address no input can set; with the object there, the lists can set it.
pub(super) fn pointer_fixes(
    runner: &GuidedRunner<'_, '_>,
    base_ov: &Overrides,
    traced: &TracedRun,
    jump: u64,
) -> Vec<Overrides> {
    let steps = &traced.exec_steps;
    let passing = steps
        .iter()
        .position(|step| step.op_kind == 2 && step.va == jump);
    let compare = passing
        .and_then(|at| compare_of(steps, at, |kind| is_flag_setter(kind, true) || kind == 6));
    let Some(compare) = compare else {
        return Vec::new();
    };
    objects_behind(runner, base_ov, traced, compare, false)
}

/// `base_ov` with an object for each pointer cell the instruction at step `at` of `traced` reads
/// through and, with `calls`, for each call whose result it reads through.
pub(super) fn objects_behind(
    runner: &GuidedRunner<'_, '_>,
    base_ov: &Overrides,
    traced: &TracedRun,
    at: usize,
    calls: bool,
) -> Vec<Overrides> {
    let mut made = Vec::new();
    let slice = backward_slice_steps(&traced.exec_steps, SliceTarget::StepIndex(at), 20);
    let mut cells: Vec<u64> = Vec::new();
    for origin in slice.iter().rev() {
        let addr = origin.mem_read_addr;
        let free = origin.mem_width == 8
            && addr != 0
            && !cells.contains(&addr)
            && !base_ov.mem.iter().any(|(set, _)| *set == addr)
            && is_overridable_mem(runner.orig, addr, 8);
        if free && cells.len() < MAX_POINTER_CELLS {
            cells.push(addr);
            for object in FRESH_OBJECTS {
                let mut ov = base_ov.clone();
                ov.mem.push((addr, object.to_le_bytes().to_vec()));
                made.push(canonical_overrides(ov));
            }
        }
        let call = origin.after_calls as usize;
        if calls && origin.op_kind == 3 && call < traced.run.calls.len() {
            let mut with_object = Vec::new();
            push_call_override(&mut with_object, base_ov, call, FRESH_OBJECTS[0], false);
            made.extend(with_object.into_iter().map(canonical_overrides));
        }
    }
    made
}
