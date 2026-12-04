//! The moves of the way search for one open jump: the inputs for the jump itself, and for a run
//! that left the ways to it the inputs that bring it back, move after move.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use super::explain;
use super::search::{GuidedDiff, GuidedRunner, canonical_overrides};
use super::trial_solver::{Branch, turn};
use super::way_mend::mend;
use super::way_moves::{
    Fate, WAY_TRACE_STEPS, bases_without_an_input, candidates_of, deciding_jumps, fate,
    pointer_fixes, side_taken, steps_on_the_ways,
};
use crate::engines::binary::disasm::{CondBranch, Ways};
use crate::engines::emulator::{Emulator, Overrides, TracedRun};

/// Most moves on the way back from a run that left to a run that takes the open side.
const MAX_MOVES: usize = 12;

/// Most inputs made for the open jump itself, and for a jump on the way back, from one run.
const CANDIDATES_FIRST: usize = 64;
const CANDIDATES_PER_RUN: usize = 48;

/// Most runs kept that left the ways at the same jump, and most runs kept for one move.
const RUNS_PER_PLACE: usize = 3;
const RUNS_PER_MOVE: usize = 8;

/// How many of one move's runs that take the open side and do not count are mended.
const MENDS_PER_MOVE: usize = 2;

/// Most runs kept for one move that came on from a jump before the one they left at.
const RUNS_ASTRAY: usize = 4;

/// For another history of one open jump: most game traces from one corpus entry, most inputs
/// made for one deciding jump, and most runs kept.
const HISTORY_TRACES_PER_JUMP: usize = 400;
const HISTORY_CANDIDATES: usize = 24;
const HISTORY_RUNS: usize = 12;

/// The same for the inputs of the open jump itself: which of them turns it shows only once
/// its run comes back.
const FIRST_RUNS_PER_PLACE: usize = 4;
const FIRST_RUNS: usize = 10;

/// How many jumps before the one a run left at are tried when that one cannot be sent the
/// other way: its input may be the very one that turns the open jump.
const JUMPS_BEFORE: usize = 3;

/// The open jump being worked on.
pub(super) struct Goal<'g> {
    pub(super) function: u64,
    pub(super) seed: u64,
    /// The jump, the side to reach, and that side as an offset of the function.
    pub(super) jump: u64,
    pub(super) wanted: u64,
    pub(super) wanted_offset: u64,
    /// The instructions from which the jump can be reached.
    pub(super) to_jump: HashSet<u64>,
    /// The function's conditional jumps by address.
    branches: &'g HashMap<u64, &'g CondBranch>,
    /// Whether one run is enough of those that left at the same jump after as many
    /// instructions: they took the same way. Set where each starting run is worked alone, so
    /// that a long chain does not double at every step.
    pub(super) lean: bool,
}

impl<'g> Goal<'g> {
    pub(super) fn new(
        runner: &GuidedRunner<'_, '_>,
        branch: &CondBranch,
        seed: u64,
        ways: &Ways,
        branches: &'g HashMap<u64, &'g CondBranch>,
    ) -> Self {
        let function = runner.ctx.address;
        let wanted_offset = branch.side_to_reach(|side| runner.acc.tracker.is_reached(side));
        Self {
            function,
            seed,
            jump: function + branch.offset,
            wanted: function + wanted_offset,
            wanted_offset,
            to_jump: ways.to(function + branch.offset),
            branches,
            lean: false,
        }
    }
}

/// A run that left the ways to the jump.
pub(super) struct Run {
    pub(super) overrides: Overrides,
    pub(super) traced: TracedRun,
    /// The jump it left at.
    pub(super) left_at: u64,
    /// The jumps already sent the other way to come here.
    pub(super) sent: Vec<u64>,
    /// How many instructions it ran before it left: as a rule, the more, the nearer it came
    /// to the open jump.
    pub(super) came: usize,
}

/// Which runs that left the ways are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keep {
    /// Any: the inputs were made for the open jump itself.
    Any,
    /// One that left at another jump, not yet dealt with, through an input aimed at the
    /// target's compare or after sending the target the other way.
    Further,
    /// Also one that still leaves at the target: its compared cell can now be set.
    Fixed,
    /// One that sent the target the other way and then left: the target is a jump before the
    /// open one, sent the other way for another history.
    History,
}

/// What following a list of inputs comes to.
pub(super) enum Move {
    /// The open side is reached, or a run differed.
    Ended(Option<GuidedDiff>),
    /// The runs that left the ways and are kept.
    Onward(Vec<Run>),
}

/// Traces the game with each of `made`, inputs for the jump at `target` of the run `from`,
/// which has the jumps of `sent` behind it; the first `aimed` of them are aimed at that jump's
/// compare. An input whose trace takes the open side is run as a check. One whose trace leaves
/// the ways is kept as `keep` says.
#[allow(clippy::too_many_arguments)]
fn follow(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    goal: &Goal<'_>,
    made: Vec<Overrides>,
    aimed: usize,
    from: &TracedRun,
    sent: &[u64],
    target: u64,
    keep: Keep,
    seen: &mut HashSet<Overrides>,
    traces: &mut usize,
) -> Move {
    let before = side_taken(&from.exec_steps, target);
    let (per_place, most) = match keep {
        Keep::Any => (FIRST_RUNS_PER_PLACE, FIRST_RUNS),
        Keep::Further | Keep::Fixed | Keep::History => (RUNS_PER_PLACE, RUNS_PER_MOVE),
    };
    let mut onward: Vec<Run> = Vec::new();
    let (mut traced_count, mut turned, mut mended) = (0usize, 0usize, 0usize);
    let mut ended = None;
    for (index, ov) in made.into_iter().enumerate() {
        if *traces == 0 || !runner.beyond_left() {
            break;
        }
        if !seen.insert(ov.clone()) {
            continue;
        }
        *traces -= 1;
        traced_count += 1;
        let traced = runner.trace_game_steps(emulator, goal.seed, &ov, Some(WAY_TRACE_STEPS));
        match fate(&traced.exec_steps, goal.jump, goal.wanted, &goal.to_jump) {
            Fate::Turned => {
                turned += 1;
                // The run is on top of the stage's allowance: it takes none from the other passes.
                runner.beyond_limit += 1;
                let diff = runner.try_run_beyond(emulator, vec![(goal.seed, ov.clone())]);
                if diff.is_some() || runner.acc.tracker.is_reached(goal.wanted_offset) {
                    ended = Some(diff);
                    break;
                }
                // The run takes the open side and does not count: it faults behind the jump.
                if mended < MENDS_PER_MOVE {
                    mended += 1;
                    if let Some(end) = mend(runner, emulator, goal, ov, traced, seen, traces) {
                        ended = Some(end);
                        break;
                    }
                }
            }
            Fate::Left(at) => {
                let now = side_taken(&traced.exec_steps, target);
                let kept = match keep {
                    Keep::Any => true,
                    // An aimed input may set the target right and leave at a test before it.
                    Keep::Further => {
                        let turned_target = now.is_some() && now != before;
                        at != target && !sent.contains(&at) && (index < aimed || turned_target)
                    }
                    Keep::Fixed => !sent.contains(&at),
                    Keep::History => at != target && now.is_some() && now != before,
                };
                let came = steps_on_the_ways(&traced.exec_steps, &goal.to_jump);
                let same = |run: &&Run| run.left_at == at;
                let twice = goal.lean && onward.iter().filter(same).any(|run| run.came == came);
                let room =
                    onward.len() < most && onward.iter().filter(same).count() < per_place && !twice;
                if kept && room {
                    let mut sent = sent.to_vec();
                    if matches!(keep, Keep::Further | Keep::History) {
                        sent.push(target);
                    }
                    onward.push(Run {
                        overrides: ov,
                        traced,
                        left_at: at,
                        sent,
                        came,
                    });
                }
            }
            Fate::Unchanged | Fate::Stopped(_) => {}
        }
    }
    if explain::enabled() {
        let places: Vec<String> = onward
            .iter()
            .map(|run| format!("{:#x}", run.left_at))
            .collect();
        eprintln!(
            "way fn={:#x} branch={:#x} target={target:#x} {keep:?}: traced={traced_count}, \
             turned={turned}, reached={}, kept=[{}]",
            goal.function,
            goal.jump,
            ended.is_some(),
            places.join(", "),
        );
    }
    if let Some(diff) = ended {
        return Move::Ended(diff);
    }
    Move::Onward(onward)
}

/// The jumps to send the other way for `run`: the one it left the ways at, then the nearest
/// jumps before it whose other side still leads to the open jump.
fn targets_of<'g>(goal: &Goal<'g>, run: &Run) -> Vec<&'g CondBranch> {
    let steps = &run.traced.exec_steps;
    let mut found: Vec<&'g CondBranch> = Vec::new();
    let Some(left) = steps.windows(2).position(|pair| {
        pair[0].va == run.left_at
            && goal.to_jump.contains(&pair[0].va)
            && !goal.to_jump.contains(&pair[1].va)
    }) else {
        return found;
    };
    for at in (0..=left).rev() {
        if found.len() > JUMPS_BEFORE {
            break;
        }
        let step = &steps[at];
        let Some(&branch) = goal.branches.get(&step.va).filter(|_| step.op_kind == 2) else {
            continue;
        };
        let jumped = branch.target_va(goal.function);
        let fell = goal.function + branch.fallthrough;
        let other = if steps[at + 1].va == jumped {
            fell
        } else {
            jumped
        };
        let new = !run.sent.contains(&step.va) && !found.iter().any(|b| b.offset == branch.offset);
        if new && goal.to_jump.contains(&other) {
            found.push(branch);
        }
    }
    found
}

/// `most` of `runs`, the ones that came furthest first: half the places go to those, the other
/// half to the first found, since the run that leads on is not always the furthest.
pub(super) fn furthest_first(runs: Vec<Run>, most: usize) -> Vec<Run> {
    let mut order: Vec<usize> = (0..runs.len()).collect();
    order.sort_by_key(|&index| Reverse(runs[index].came));
    let mut keep: Vec<usize> = order.iter().copied().take(most / 2).collect();
    for index in 0..runs.len() {
        if keep.len() < most && !keep.contains(&index) {
            keep.push(index);
        }
    }
    let mut kept: Vec<Run> = runs
        .into_iter()
        .enumerate()
        .filter_map(|(index, run)| keep.contains(&index).then_some(run))
        .collect();
    kept.sort_by_key(|run| Reverse(run.came));
    kept
}

/// The first moves for the open jump, from the corpus entry with `base_ov`: its own inputs (the
/// lists as they are, and what they give when one input the entry already sets is theirs to
/// set), then another history, on the allowance `history`.
pub(super) fn direct(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    goal: &Goal<'_>,
    base_ov: &Overrides,
    traces: &mut usize,
    history: &mut usize,
) -> Move {
    let Some(&open) = goal.branches.get(&goal.jump) else {
        return Move::Onward(Vec::new());
    };
    let base = runner.trace_game_steps(emulator, goal.seed, base_ov, Some(WAY_TRACE_STEPS));
    *traces = traces.saturating_sub(1);
    if fate(&base.exec_steps, goal.jump, goal.wanted, &goal.to_jump) != Fate::Unchanged {
        return Move::Onward(Vec::new());
    }
    let mut made = candidates_of(runner, base_ov, &base, open, CANDIDATES_FIRST);
    for without in bases_without_an_input(runner, base_ov, &base, open) {
        let replaced = candidates_of(runner, &without, &base, open, CANDIDATES_PER_RUN);
        let aimed = replaced.list.into_iter().take(replaced.aimed);
        let before = made.list.len();
        made.list.splice(made.aimed..made.aimed, aimed);
        made.aimed += made.list.len() - before;
    }
    let mut seen = HashSet::new();
    let own_aimed = made.aimed;
    let first = follow(
        runner,
        emulator,
        goal,
        made.list,
        made.aimed,
        &base,
        &[],
        goal.jump,
        Keep::Any,
        &mut seen,
        traces,
    );
    let own = match first {
        Move::Ended(diff) => return Move::Ended(diff),
        Move::Onward(runs) => runs,
    };
    // Another history: the jumps that decided where the tested value came from, each sent the
    // other way. The runs that leave after that get their way back with the others.
    let mut others: Vec<Run> = Vec::new();
    let mut left = HISTORY_TRACES_PER_JUMP.min(*history);
    let granted = left;
    for va in deciding_jumps(&base, goal.jump) {
        let Some(&branch) = goal.branches.get(&va) else {
            continue;
        };
        let jumped = branch.target_va(goal.function);
        let fell = goal.function + branch.fallthrough;
        let other = match side_taken(&base.exec_steps, va) {
            Some(side) if side == jumped => fell,
            Some(_) => jumped,
            None => continue,
        };
        if !goal.to_jump.contains(&other) || others.len() >= HISTORY_RUNS {
            continue;
        }
        let made = candidates_of(runner, base_ov, &base, branch, HISTORY_CANDIDATES);
        let aimed: Vec<Overrides> = made.list.into_iter().take(made.aimed).collect();
        let came = follow(
            runner,
            emulator,
            goal,
            aimed,
            0,
            &base,
            &[],
            va,
            Keep::History,
            &mut seen,
            &mut left,
        );
        match came {
            Move::Ended(diff) => {
                *history -= granted - left;
                return Move::Ended(diff);
            }
            Move::Onward(runs) => others.extend(runs),
        }
    }
    *history -= granted - left;
    // Where the lists had nothing aimed at what the jump tests, its own runs only went astray.
    let mut runs = Vec::new();
    if own_aimed == 0 {
        runs.extend(others);
        runs.extend(own);
    } else {
        runs.extend(own);
        runs.extend(others);
    }
    Move::Onward(runs)
}

/// For each run of `level`, which left the ways to the open jump: the inputs for the jump it
/// left at, with what the trial solver finds for it; failing those, an object behind a pointer
/// its compare reads through; failing that, the inputs for the jumps before it. The runs that
/// are kept are worked on in the same way, move after move.
pub(super) fn way_back(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    goal: &Goal<'_>,
    mut level: Vec<Run>,
    traces: &mut usize,
    trials: &mut usize,
) -> Option<GuidedDiff> {
    let mut seen: HashSet<Overrides> = HashSet::new();
    for _ in 0..MAX_MOVES {
        if level.is_empty() || *traces == 0 {
            return None;
        }
        // The runs that came on from the jump they left at, and apart from them the ones that
        // came on from a jump before it, which may only have gone astray earlier.
        let mut next: Vec<Run> = Vec::new();
        let mut astray: Vec<Run> = Vec::new();
        for run in &level {
            for (nth, target) in targets_of(goal, run).into_iter().enumerate() {
                let target_va = goal.function + target.offset;
                let mut made = candidates_of(
                    runner,
                    &run.overrides,
                    &run.traced,
                    target,
                    CANDIDATES_PER_RUN,
                );
                if nth == 0 {
                    // A compare of computed values gives the lists nothing to propose.
                    let branch = Branch::of(target, goal.function);
                    let tried = turn(
                        runner,
                        emulator,
                        goal.seed,
                        &run.overrides,
                        &run.traced,
                        branch,
                        trials,
                    );
                    made.list.extend(tried.map(canonical_overrides));
                }
                let mut came = follow(
                    runner,
                    emulator,
                    goal,
                    made.list,
                    if nth == 0 { made.aimed } else { 0 },
                    &run.traced,
                    &run.sent,
                    target_va,
                    Keep::Further,
                    &mut seen,
                    traces,
                );
                if nth == 0 && matches!(&came, Move::Onward(runs) if runs.is_empty()) {
                    let fixes = pointer_fixes(runner, &run.overrides, &run.traced, target_va);
                    came = follow(
                        runner,
                        emulator,
                        goal,
                        fixes,
                        0,
                        &run.traced,
                        &run.sent,
                        target_va,
                        Keep::Fixed,
                        &mut seen,
                        traces,
                    );
                }
                match came {
                    Move::Ended(diff) => return diff,
                    Move::Onward(runs) if !runs.is_empty() => {
                        if nth == 0 {
                            next.extend(runs);
                        } else {
                            astray.extend(runs);
                        }
                        break;
                    }
                    Move::Onward(_) => {}
                }
            }
        }
        let mut next = furthest_first(next, RUNS_PER_MOVE);
        astray.truncate(RUNS_ASTRAY);
        next.extend(astray);
        level = next;
    }
    None
}
