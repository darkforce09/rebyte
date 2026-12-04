//! Mending a run that takes the open side of a jump and then faults.
//!
//! Behind a jump no run has taken lies code no input was shaped for. It walks the elements of
//! an array or follows a pointer of an object, and in the model those hold nothing valid: the
//! run faults there, and a faulting run counts for nothing. Here the pointer the faulting
//! instruction read through gets an object, the game is traced again, and where the run comes
//! further the same is done at its next fault, a few times over.
//!
//! As everywhere in the way search the traces are the game's alone. A mended run is run and
//! compared like any other and counts only where the two versions agree.

use std::collections::HashSet;

use super::explain;
use super::search::{GuidedDiff, GuidedRunner};
use super::way_back::Goal;
use super::way_moves::{Fate, WAY_TRACE_STEPS, fate, objects_behind};
use crate::engines::emulator::{Emulator, Overrides, Status, TracedRun};

/// Most faults mended one after the other for one run.
const MAX_MENDS: usize = 8;

/// Works on the run with `overrides`, whose trace `traced` takes the open side of the goal's
/// jump while its counted run did not count. `Some` with the end when a mended run reached the
/// open side in a counted run, or a run differed.
pub(super) fn mend(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    goal: &Goal<'_>,
    mut overrides: Overrides,
    mut traced: TracedRun,
    seen: &mut HashSet<Overrides>,
    traces: &mut usize,
) -> Option<Option<GuidedDiff>> {
    if explain::enabled() {
        eprintln!(
            "way fn={:#x} branch={:#x} turned, not counted: the game's run ends {} at {:#x} \
             after {} steps: {}",
            goal.function,
            goal.jump,
            traced.run.status,
            traced.exec_steps.last().map_or(0, |step| step.va),
            traced.exec_steps.len(),
            traced.run.fault,
        );
    }
    for _ in 0..MAX_MENDS {
        if traced.run.status != Status::Fault || traced.exec_steps.is_empty() {
            return None;
        }
        // The trace's last instruction is the one that faulted.
        let faulted = traced.exec_steps.len() - 1;
        let mut further: Option<(Overrides, TracedRun)> = None;
        for fixed in objects_behind(runner, &overrides, &traced, faulted, true) {
            if *traces == 0 || !runner.beyond_left() {
                return None;
            }
            if !seen.insert(fixed.clone()) {
                continue;
            }
            *traces -= 1;
            let again = runner.trace_game_steps(emulator, goal.seed, &fixed, Some(WAY_TRACE_STEPS));
            if fate(&again.exec_steps, goal.jump, goal.wanted, &goal.to_jump) != Fate::Turned {
                continue;
            }
            if again.run.status == Status::Ok {
                runner.beyond_limit += 1;
                let diff = runner.try_run_beyond(emulator, vec![(goal.seed, fixed)]);
                if diff.is_some() || runner.acc.tracker.is_reached(goal.wanted_offset) {
                    return Some(diff);
                }
                continue;
            }
            let longest = further
                .as_ref()
                .map_or(traced.exec_steps.len(), |(_, best)| best.exec_steps.len());
            if again.exec_steps.len() > longest {
                further = Some((fixed, again));
            }
        }
        (overrides, traced) = further?;
    }
    None
}
