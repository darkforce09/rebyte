//! Each open jump on its own, and the way back to it.
//!
//! The passes before this one make the inputs for all open jumps of a run together, within
//! shared limits and from corpus entries below a depth limit, and run each as a check: an input
//! that would send a jump the other way counts only when its run still comes to the jump. Here
//! one jump at a time gets the whole lists, from deeper entries too, and the game's function
//! alone is traced with each input first:
//!
//! - A trace that passes the jump to the side no counted run has taken is run as a check.
//! - A trace that no longer comes to the jump left the ways to it at one jump (see [`Ways`]).
//!   The inputs that send that jump the other way are added and traced again, several moves
//!   deep: two cells that must agree once a third is zero, three values in one order, a chain
//!   of call results that must all be zero.
//!
//! Every open jump gets its own inputs before any gets a way back, so that a function's first
//! jumps do not use up what its later ones need.
//!
//! The traces are the game's alone and count for nothing. Only an input whose trace passes the
//! jump to the open side is handed on, and it is run and compared like any other.

use std::collections::{HashMap, HashSet};

use super::search::{
    GuidedDiff, GuidedRunner, MAX_OVERRIDE_DEPTH, active_frontiers, covers_offset,
};
use super::way_back::{Goal, Move, Run, direct, furthest_first, way_back};
use super::way_moves::{Fate, WAY_TRACE_STEPS, fate, steps_on_the_ways};
use crate::engines::binary::constant_guard::ConstantGuards;
use crate::engines::binary::disasm::{CondBranch, FunctionCfg, Ways};
use crate::engines::emulator::{Emulator, Overrides};

/// Most game traces for one function: for the inputs of its open jumps themselves, and for
/// the ways back.
const MAX_DIRECT_TRACES: usize = 5000;
const MAX_BACK_TRACES: usize = 60000;

/// Most game traces for one function for other histories of its open jumps.
const MAX_HISTORY_TRACES: usize = 6000;

/// Most runs the way back to one jump starts from.
const FIRST_RUNS_WORKED: usize = 16;

/// Most and fewest game traces for the way back to one jump from one corpus entry. The fewest
/// holds while the function's allowance lasts, however many jumps wait.
const BACK_TRACES_PER_JUMP: usize = 6000;
const BACK_TRACES_AT_LEAST: usize = 600;

/// Most trial runs the pass hands to the trial solver for one function.
const MAX_WAY_TRIALS: usize = 400;

/// How many corpus entries each jump is worked from.
const ENTRIES_PER_JUMP: usize = 2;

/// Deepest corpus entry the pass works from, in overrides.
const MAX_WAY_DEPTH: usize = 40;

/// The runs that left the ways to one jump, waiting for their way back.
struct Waiting {
    offset: u64,
    seed: u64,
    /// The inputs of each run, with the jumps sent the other way to make it.
    runs: Vec<(Overrides, Vec<u64>)>,
}

/// What the pass has left of its allowances for one function, and what it has worked on.
pub(super) struct WayBudget {
    direct: usize,
    back: usize,
    history: usize,
    trials: usize,
    /// The jumps, by offset, with the corpus entries each was worked from.
    worked: HashMap<u64, Vec<usize>>,
    /// The jumps the function's bytes prove one-way, found once.
    one_way: Option<HashSet<u64>>,
    waiting: Vec<Waiting>,
}

impl WayBudget {
    pub(super) fn new() -> Self {
        Self {
            direct: MAX_DIRECT_TRACES,
            back: MAX_BACK_TRACES,
            history: MAX_HISTORY_TRACES,
            trials: MAX_WAY_TRIALS,
            worked: HashMap::new(),
            one_way: None,
            waiting: Vec::new(),
        }
    }
}

/// The runs of `specs` (inputs, and the jumps sent the other way to make them) that leave the
/// ways to the goal's jump, traced anew.
fn starting_runs(
    runner: &GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    goal: &Goal<'_>,
    specs: &[(Overrides, Vec<u64>)],
    traces: &mut usize,
) -> Vec<Run> {
    let mut runs = Vec::new();
    for (overrides, sent) in specs {
        if *traces == 0 {
            break;
        }
        *traces -= 1;
        let traced = runner.trace_game_steps(emulator, goal.seed, overrides, Some(WAY_TRACE_STEPS));
        if let Fate::Left(left_at) = fate(&traced.exec_steps, goal.jump, goal.wanted, &goal.to_jump)
        {
            let came = steps_on_the_ways(&traced.exec_steps, &goal.to_jump);
            runs.push(Run {
                overrides: overrides.clone(),
                traced,
                left_at,
                sent: sent.clone(),
                came,
            });
        }
    }
    runs
}

/// One pass over the open jumps. First each gets the inputs for itself, from the first corpus
/// entries that pass it, those below the other passes' depth limit first; a jump proved one-way
/// for every input a caller can form is left out. Then the runs that left the ways get their way back, jump
/// by jump. `budget` holds what the function has left and what was worked before.
pub(super) fn way_pass(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    cfg: &FunctionCfg,
    ways: &Ways,
    budget: &mut WayBudget,
) -> Option<GuidedDiff> {
    let function = runner.ctx.address;
    if budget.one_way.is_none() {
        let bytes = runner.orig.read(function, runner.ctx.size);
        let proved = ConstantGuards::analyze(&bytes, function, &|at| runner.orig.constant_u32(at))
            .map(|guards| guards.constant_jumps())
            .unwrap_or_default();
        budget.one_way = Some(
            proved
                .iter()
                .filter(|jump| !jump.kind.open_to_an_input())
                .map(|jump| jump.address)
                .collect(),
        );
    }
    let branches: HashMap<u64, &CondBranch> = cfg
        .branches
        .iter()
        .map(|branch| (function + branch.offset, branch))
        .collect();
    while runner.beyond_left() && budget.direct > 0 {
        let frontiers = active_frontiers(cfg, &runner.acc.tracker);
        let next = frontiers.iter().find_map(|branch| {
            let jump = function + branch.offset;
            let worked = budget.worked.get(&branch.offset);
            let proved = budget
                .one_way
                .as_ref()
                .is_some_and(|set| set.contains(&jump));
            if proved || worked.is_some_and(|entries| entries.len() >= ENTRIES_PER_JUMP) {
                return None;
            }
            let mut passing: Vec<usize> = (0..runner.corpus.len())
                .filter(|idx| {
                    let entry = &runner.corpus[*idx];
                    entry.overrides.depth() < MAX_WAY_DEPTH
                        && covers_offset(&entry.covered, branch.offset)
                        && !worked.is_some_and(|entries| entries.contains(idx))
                })
                .collect();
            passing.sort_by_key(|idx| runner.corpus[*idx].overrides.depth() >= MAX_OVERRIDE_DEPTH);
            passing.first().map(|idx| (*branch, *idx))
        });
        let Some((branch, idx)) = next else {
            break;
        };
        budget.worked.entry(branch.offset).or_default().push(idx);
        let goal = Goal::new(runner, branch, runner.corpus[idx].seed, ways, &branches);
        let base_ov = runner.corpus[idx].overrides.clone();
        let mut traces = budget.direct;
        let came = direct(
            runner,
            emulator,
            &goal,
            &base_ov,
            &mut traces,
            &mut budget.history,
        );
        budget.direct = traces;
        match came {
            Move::Ended(Some(diff)) => return Some(diff),
            Move::Onward(runs) if !runs.is_empty() => budget.waiting.push(Waiting {
                offset: branch.offset,
                seed: goal.seed,
                runs: runs
                    .into_iter()
                    .map(|run| (run.overrides, run.sent))
                    .collect(),
            }),
            Move::Ended(None) | Move::Onward(_) => {}
        }
    }
    while runner.beyond_left() && budget.back > 0 && !budget.waiting.is_empty() {
        let waiting = budget.waiting.remove(0);
        let tracker = &runner.acc.tracker;
        let open = cfg.branches.iter().find(|branch| {
            branch.offset == waiting.offset
                && branch.has_unreached_side(|side| tracker.is_reached(side))
        });
        let Some(branch) = open else {
            continue;
        };
        let mut goal = Goal::new(runner, branch, waiting.seed, ways, &branches);
        // All starting runs together: a run of one start often leads on from where a run of
        // another left.
        let share = (budget.back / (budget.waiting.len() + 1))
            .clamp(BACK_TRACES_AT_LEAST, BACK_TRACES_PER_JUMP)
            .min(budget.back);
        let mut traces = share;
        let level = starting_runs(runner, emulator, &goal, &waiting.runs, &mut traces);
        let level = furthest_first(level, FIRST_RUNS_WORKED);
        let mut diff = way_back(
            runner,
            emulator,
            &goal,
            level,
            &mut traces,
            &mut budget.trials,
        );
        budget.back -= share - traces;
        // Then each starting run on a share of its own, so that none crowds the others out; what
        // one leaves over goes to those after it. A long chain is walked here.
        let open = diff.is_none() && !runner.acc.tracker.is_reached(goal.wanted_offset);
        if open && runner.beyond_left() && budget.back > 0 {
            goal.lean = true;
            let share = share.min(budget.back);
            let mut left = share;
            let mut starts: Vec<Run> = Vec::new();
            for run in starting_runs(runner, emulator, &goal, &waiting.runs, &mut left) {
                let twice = |kept: &Run| kept.left_at == run.left_at && kept.came == run.came;
                if !starts.iter().any(twice) {
                    starts.push(run);
                }
            }
            let starts = furthest_first(starts, FIRST_RUNS_WORKED);
            let count = starts.len();
            for (nth, start) in starts.into_iter().enumerate() {
                if left == 0 || runner.acc.tracker.is_reached(goal.wanted_offset) {
                    break;
                }
                let own = left / (count - nth);
                let mut traces = own;
                diff = way_back(
                    runner,
                    emulator,
                    &goal,
                    vec![start],
                    &mut traces,
                    &mut budget.trials,
                );
                left -= own - traces;
                if diff.is_some() {
                    break;
                }
            }
            budget.back -= share - left;
        }
        if diff.is_some() {
            return diff;
        }
    }
    None
}
