//! Turning a branch by trial: how the two sides of its compare answer when one input changes.
//!
//! The solver proposes values for an input that reaches a compare unchanged or a constant
//! apart. A compare of computed values (a sum of products against a limit, a count scaled and
//! rounded) gives it nothing to propose. Here the game's function is run with a few values of
//! one input, the compared values are read from each trace, and the input is moved to where
//! their difference changes sign, or to between a value that keeps the branch as it was and one
//! with which the run no longer comes to it.
//!
//! The trial runs are the game's alone and count for nothing. Only an input that turns the
//! branch is handed on, as an override that is run and compared like any other.

use std::collections::{HashMap, HashSet};

use super::concolic::{compare_of, is_flag_setter};
use super::search::{
    GuidedDiff, GuidedRunner, MAX_OVERRIDE_DEPTH, active_frontiers, covers_offset,
};
use super::trial_inputs::{Input, Reading, inputs_of};
use crate::engines::binary::disasm::{CondBranch, FunctionCfg};
use crate::engines::emulator::{Emulator, Overrides, TracedRun};

/// Most trial runs of the game for one function.
pub(super) const MAX_TRIALS: usize = 900;

/// Most trial runs for one input of one branch, in one reading of the input.
const TRIALS_PER_INPUT: usize = 28;

/// Most inputs tried for one branch, the nearest to the compare first.
const INPUTS_PER_BRANCH: usize = 6;

/// How many corpus entries each branch is tried from.
const ENTRIES_PER_BRANCH: usize = 2;

/// Most float inputs of one compare that are given a starting value.
const STARTED_INPUTS: usize = 12;

/// Starting values for float inputs: none is zero, so that a product or a length of them is
/// not, and no two are equal, so that a difference of them is not either.
const STARTING_VALUES: [f64; STARTED_INPUTS] = [
    1.0, 2.0, 3.0, 5.0, 7.0, 11.0, 13.0, 17.0, 19.0, 23.0, 29.0, 31.0,
];

/// Values every input is tried with first, as numbers.
const FIRST_VALUES: [f64; 7] = [0.0, 1.0, -1.0, 1000.0, -1000.0, 1.0e6, -1.0e6];

/// A branch of the function: where it stands, where it jumps, and whether that is out of the
/// function.
#[derive(Clone, Copy)]
pub(super) struct Branch {
    pub(super) va: u64,
    pub(super) target_va: u64,
    pub(super) leaves: bool,
}

impl Branch {
    /// `branch` of the function at `function`.
    pub(super) fn of(branch: &CondBranch, function: u64) -> Self {
        Self {
            va: function.saturating_add(branch.offset),
            target_va: branch.target_va(function),
            leaves: branch.leaves,
        }
    }
}

/// What one trace shows of a branch: whether it was taken, and the difference of the two
/// compared values, which is not a number where one of them is infinite or none.
#[derive(Clone, Copy)]
struct Seen {
    taken: bool,
    gap: f64,
}

/// A compared value as a signed number: 32 bits wide when it fits, as most compares are.
fn signed(value: u64) -> f64 {
    if value <= u64::from(u32::MAX) {
        f64::from(value as u32 as i32)
    } else {
        value as i64 as f64
    }
}

/// The first passing of `branch` in `traced`, with the step of its compare.
fn passing(traced: &TracedRun, branch: Branch) -> Option<(usize, usize)> {
    let steps = &traced.exec_steps;
    let at = steps
        .iter()
        .position(|step| step.op_kind == 2 && step.va == branch.va)?;
    let cmp = compare_of(steps, at, |kind| is_flag_setter(kind, true) || kind == 6)?;
    Some((at, cmp))
}

fn observe(traced: &TracedRun, branch: Branch) -> Option<Seen> {
    let steps = &traced.exec_steps;
    let (at, cmp) = passing(traced, branch)?;
    let taken = match steps.get(at + 1) {
        Some(after) => after.va == branch.target_va,
        // Nothing of the function runs after a jump out of it.
        None if branch.leaves => true,
        None => return None,
    };
    let compare = &steps[cmp];
    let gap = if compare.op_kind == 6 {
        // The result of an `and`, against zero.
        compare.lhs_val as i64 as f64
    } else if (compare.reads_regs >> 16) != 0 {
        if compare.mem_width == 8 {
            f64::from_bits(compare.lhs_val) - f64::from_bits(compare.rhs_val)
        } else {
            f64::from(f32::from_bits(compare.lhs_val as u32))
                - f64::from(f32::from_bits(compare.rhs_val as u32))
        }
    } else {
        signed(compare.lhs_val) - signed(compare.rhs_val)
    };
    Some(Seen { taken, gap })
}

/// The values to try next, from the trials so far (`None` where the run no longer came to the
/// branch). Between a value that kept the branch as it was and a neighbour that lost it lies
/// what an earlier test of the same quantity lets through: the middle of the pair whose kept
/// side has the smallest gap. Without such a pair, the values where a straight line through
/// the two smallest gaps reaches zero, and just past it on either side.
fn next_values(tried: &[(f64, Option<f64>)], reading: Reading) -> Vec<f64> {
    let mut sorted: Vec<(f64, Option<f64>)> = tried.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut middle: Option<(f64, f64)> = None;
    for pair in sorted.windows(2) {
        let gap = match (pair[0].1, pair[1].1) {
            (Some(gap), None) | (None, Some(gap)) => gap.abs(),
            _ => continue,
        };
        let mut value = (pair[0].0 + pair[1].0) / 2.0;
        if reading == Reading::Integer {
            value = value.round();
        }
        if value != pair[0].0 && value != pair[1].0 && middle.is_none_or(|(best, _)| gap < best) {
            middle = Some((gap, value));
        }
    }
    if let Some((_, value)) = middle {
        return vec![value];
    }
    let mut kept: Vec<(f64, f64)> = sorted
        .iter()
        .filter_map(|(value, gap)| gap.map(|gap| (*value, gap)))
        .collect();
    kept.sort_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
    let Some(&(x0, g0)) = kept.first() else {
        return Vec::new();
    };
    let Some(&(x1, g1)) = kept.iter().find(|(x, g)| *x != x0 && *g != g0) else {
        return Vec::new();
    };
    let root = x0 - g0 * (x1 - x0) / (g1 - g0);
    if !root.is_finite() {
        return Vec::new();
    }
    let past = match reading {
        Reading::Integer => 1.0,
        Reading::Float => (root.abs() * 1.0e-3).max(1.0e-3),
    };
    vec![root, root + past, root - past]
}

/// The values of [`next_values`] as the input takes them (whole numbers for an integer
/// reading), without those already in `tried` and without repeats. Empty when the trials have
/// nothing new to offer.
pub(super) fn untried_values(tried: &[(f64, Option<f64>)], reading: Reading) -> Vec<f64> {
    let mut fresh: Vec<f64> = Vec::new();
    for mut value in next_values(tried, reading) {
        if reading == Reading::Integer {
            value = value.round();
        }
        if !tried.iter().any(|(x, _)| *x == value) && !fresh.contains(&value) {
            fresh.push(value);
        }
    }
    fresh
}

/// Tries values of `input`, read as `reading`, until `branch` goes the other way than `first`
/// saw it go, and returns the override that does it: a few fixed values first, then what
/// [`next_values`] makes of the trials.
#[allow(clippy::too_many_arguments)]
fn turn_with(
    runner: &GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    seed: u64,
    base_ov: &Overrides,
    input: Input,
    reading: Reading,
    branch: Branch,
    first: Seen,
    trials: &mut usize,
) -> Option<Overrides> {
    let mut tried: Vec<(f64, Option<f64>)> = Vec::new();
    let mut queue: Vec<f64> = FIRST_VALUES.iter().rev().copied().collect();
    while *trials > 0 && tried.len() < TRIALS_PER_INPUT && runner.beyond_left() {
        let Some(mut value) = queue.pop() else {
            queue = untried_values(&tried, reading);
            queue.reverse();
            if queue.is_empty() {
                return None;
            }
            continue;
        };
        if reading == Reading::Integer {
            value = value.round();
        }
        if tried.iter().any(|(x, _)| *x == value) {
            continue;
        }
        let ov = input.set(base_ov, value, reading)?;
        *trials -= 1;
        let seen = observe(&runner.trace_game(emulator, seed, &ov), branch);
        if seen.is_some_and(|seen| seen.taken != first.taken) {
            return Some(ov);
        }
        // A difference that is not a number says nothing of where to go: as if the run were lost.
        tried.push((
            value,
            seen.map(|seen| seen.gap).filter(|gap| gap.is_finite()),
        ));
    }
    None
}

/// An override that turns `branch`, which `traced` (the run of `seed` with `base_ov`) passes,
/// through one of the inputs its compare depends on. When none alone does, the float inputs
/// are tried again from starting values that are not zero.
pub(super) fn turn(
    runner: &GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    seed: u64,
    base_ov: &Overrides,
    traced: &TracedRun,
    branch: Branch,
    trials: &mut usize,
) -> Option<Overrides> {
    let (_, cmp) = passing(traced, branch)?;
    let first = observe(traced, branch)?;
    // Each input is read as what the function takes it for first, and as the other kind after
    // every input had that turn.
    let inputs = inputs_of(runner, traced, cmp, INPUTS_PER_BRANCH);
    for own_kind in [true, false] {
        for &(input, float) in &inputs {
            let reading = if float == own_kind {
                Reading::Float
            } else {
                Reading::Integer
            };
            let found = turn_with(
                runner, emulator, seed, base_ov, input, reading, branch, first, trials,
            );
            if found.is_some() {
                return found;
            }
        }
    }
    // No input alone turns the branch. A product or a length of inputs that are zero stays zero
    // whichever one of them changes: each float input is tried again with the others at their
    // starting values.
    let floats: Vec<Input> = inputs_of(runner, traced, cmp, STARTED_INPUTS)
        .into_iter()
        .filter_map(|(input, float)| float.then_some(input))
        .collect();
    if floats.len() < 2 {
        return None;
    }
    for &varied in floats.iter().take(INPUTS_PER_BRANCH) {
        let mut started = base_ov.clone();
        for (nth, &input) in floats.iter().enumerate() {
            let value = STARTING_VALUES[nth];
            if input != varied
                && let Some(set) = input.set(&started, value, Reading::Float)
            {
                started = set;
            }
        }
        let found = turn_with(
            runner,
            emulator,
            seed,
            &started,
            varied,
            Reading::Float,
            branch,
            first,
            trials,
        );
        if found.is_some() {
            return found;
        }
    }
    None
}

/// One pass over the corpus: for each entry not in `visited` that passes a branch still open,
/// tries to turn each such branch by trial and runs the overrides that do. `tried` counts the
/// entries each branch was tried from, `trials` the trial runs the function has left.
pub(super) fn trial_pass(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    cfg: &FunctionCfg,
    visited: &mut HashSet<usize>,
    tried: &mut HashMap<u64, usize>,
    trials: &mut usize,
) -> Option<GuidedDiff> {
    while runner.beyond_left() && *trials > 0 {
        let open: Vec<(u64, Branch)> = active_frontiers(cfg, &runner.acc.tracker)
            .into_iter()
            .filter(|b| tried.get(&b.offset).copied().unwrap_or(0) < ENTRIES_PER_BRANCH)
            .map(|b| (b.offset, Branch::of(b, runner.ctx.address)))
            .collect();
        let next = (0..runner.corpus.len()).find(|idx| {
            let entry = &runner.corpus[*idx];
            !visited.contains(idx)
                && entry.overrides.depth() < MAX_OVERRIDE_DEPTH
                && open
                    .iter()
                    .any(|(offset, _)| covers_offset(&entry.covered, *offset))
        });
        let Some(idx) = next else {
            break;
        };
        visited.insert(idx);
        let (seed, base_ov) = (
            runner.corpus[idx].seed,
            runner.corpus[idx].overrides.clone(),
        );
        let hit: Vec<(u64, Branch)> = open
            .into_iter()
            .filter(|(offset, _)| covers_offset(&runner.corpus[idx].covered, *offset))
            .collect();
        let traced = runner.trace_game(emulator, seed, &base_ov);
        for (offset, branch) in hit {
            let tracker = &runner.acc.tracker;
            if !tracker.is_reached(offset) || *trials == 0 || !runner.beyond_left() {
                continue;
            }
            *tried.entry(offset).or_insert(0) += 1;
            let found = turn(runner, emulator, seed, &base_ov, &traced, branch, trials);
            if let Some(ov) = found
                && let Some(diff) = runner.try_run_beyond(emulator, vec![(seed, ov)])
            {
                return Some(diff);
            }
        }
    }
    None
}
