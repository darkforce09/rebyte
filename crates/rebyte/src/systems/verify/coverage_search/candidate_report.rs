//! Debugging aid (`REBYTE_EXPLAIN_UNREACHED`): for each jump the search leaves open, what became
//! of the inputs it makes for it.
//!
//! For the first corpus entries that pass the jump, the last stage's candidates are made anew
//! and the game's function is traced with each. A trace passes the jump to the side no counted
//! run has taken, passes it as before, or no longer comes to it; then the last instruction it
//! ran from which the jump can still be reached is where it left the ways to it. A candidate
//! that turns the jump is run as a check runs it, to tell why it did not count.
//!
//! Nothing here changes a counted run or a verdict. One line per jump goes to stderr:
//! `candidates fn=0x… branch=0x…: entries=…, made=…: turned=…, unchanged=…, left=…, stopped=…`.

use std::collections::BTreeMap;

use super::search::{CorpusEntry, GuidedRunner, MAX_OVERRIDE_DEPTH, carries_guess, covers_offset};
use super::way_moves::{Fate, WAY_TRACE_STEPS, candidates_of, fate};
use crate::engines::binary::disasm::{CondBranch, Ways};
use crate::engines::emulator::{Emulator, ExecTraceStep, Overrides};
use crate::systems::verify::emulation_check::{SeedOutcome, eval_seed_with_overrides};

/// How many corpus entries the candidates of one jump are made from.
const ENTRIES_PER_JUMP: usize = 2;

/// Most candidates traced for one corpus entry.
const CANDIDATES_PER_ENTRY: usize = 64;

/// Most candidates of one jump that are run as a check runs them.
const RUNS_PER_JUMP: usize = 4;

/// The counts for one jump.
#[derive(Default)]
struct Tally {
    made: usize,
    not_traced: usize,
    unchanged: usize,
    left: BTreeMap<u64, usize>,
    stopped: BTreeMap<u64, usize>,
    /// What became of the candidates that turned the jump, by name.
    turned: BTreeMap<String, usize>,
}

/// `places` as text, the most frequent first: `0x… ×n, 0x… ×m`.
fn places(counts: &BTreeMap<u64, usize>) -> String {
    let mut sorted: Vec<(&u64, &usize)> = counts.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let shown: Vec<String> = sorted
        .iter()
        .take(4)
        .map(|(place, count)| format!("{place:#x} ×{count}"))
        .collect();
    shown.join(", ")
}

/// The last stage's candidates for `branch` from the run of `seed` with `base_ov`, or `None`
/// when the trace of that run does not pass the jump.
fn candidates(
    runner: &GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    seed: u64,
    base_ov: &Overrides,
    branch: &CondBranch,
) -> Option<Vec<Overrides>> {
    let jump = runner.ctx.address.saturating_add(branch.offset);
    let traced = runner.trace_game_steps(emulator, seed, base_ov, Some(WAY_TRACE_STEPS));
    let passes = |step: &ExecTraceStep| step.op_kind == 2 && step.va == jump;
    traced
        .exec_steps
        .iter()
        .any(passes)
        .then(|| candidates_of(runner, base_ov, &traced, branch, CANDIDATES_PER_ENTRY).list)
}

/// What a check's run of `seed` with `ov`, which turns the jump in the game's trace, comes to.
fn counted_run(
    runner: &GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    seed: u64,
    ov: &Overrides,
    wanted_offset: u64,
) -> String {
    match eval_seed_with_overrides(emulator, runner.ctx, seed, Some(ov), true) {
        SeedOutcome::Agreed { covered, .. } if covers_offset(&covered, wanted_offset) => {
            "agrees".to_string()
        }
        SeedOutcome::Agreed { .. } => "agrees without the side".to_string(),
        SeedOutcome::Skipped { status, .. } => status.to_string(),
        SeedOutcome::Differs { .. } if carries_guess(&runner.guessed, ov) => {
            "guess dropped".to_string()
        }
        SeedOutcome::Differs { .. } => "DIFFERS".to_string(),
    }
}

/// Prints one line for each of `frontiers`: how many corpus entries pass the jump and how deep
/// their overrides are, and what became of the candidates made from the first of them.
pub(super) fn report(
    runner: &GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    frontiers: &[&CondBranch],
) {
    let function = runner.ctx.address;
    let ways = Ways::of(&runner.orig.read(function, runner.ctx.size), function);
    for branch in frontiers {
        let jump = function.saturating_add(branch.offset);
        let wanted_offset = branch.side_to_reach(|side| runner.acc.tracker.is_reached(side));
        let wanted = function.saturating_add(wanted_offset);
        let to_jump = ways.as_ref().map(|ways| ways.to(jump)).unwrap_or_default();
        let mut passing: Vec<&CorpusEntry> = runner
            .corpus
            .iter()
            .filter(|entry| covers_offset(&entry.covered, branch.offset))
            .collect();
        let depths: Vec<usize> = passing.iter().map(|e| e.overrides.depth()).collect();
        let workable = depths.iter().filter(|d| **d < MAX_OVERRIDE_DEPTH).count();
        // The entries the passes work on first: those below the depth limit.
        passing.sort_by_key(|entry| entry.overrides.depth() >= MAX_OVERRIDE_DEPTH);
        let mut tally = Tally::default();
        let mut runs = 0usize;
        for entry in passing.into_iter().take(ENTRIES_PER_JUMP) {
            let made = candidates(runner, emulator, entry.seed, &entry.overrides, branch);
            let Some(made) = made else {
                tally.not_traced += 1;
                continue;
            };
            for ov in made {
                tally.made += 1;
                let traced =
                    runner.trace_game_steps(emulator, entry.seed, &ov, Some(WAY_TRACE_STEPS));
                match fate(&traced.exec_steps, jump, wanted, &to_jump) {
                    Fate::Unchanged => tally.unchanged += 1,
                    Fate::Left(at) => *tally.left.entry(at).or_insert(0) += 1,
                    Fate::Stopped(at) => *tally.stopped.entry(at).or_insert(0) += 1,
                    Fate::Turned => {
                        let name = if runs < RUNS_PER_JUMP {
                            runs += 1;
                            counted_run(runner, emulator, entry.seed, &ov, wanted_offset)
                        } else {
                            "not run".to_string()
                        };
                        *tally.turned.entry(name).or_insert(0) += 1;
                    }
                }
            }
        }
        let turned: usize = tally.turned.values().sum();
        let turned_as: Vec<String> = tally
            .turned
            .iter()
            .map(|(name, count)| format!("{name} ×{count}"))
            .collect();
        let left: usize = tally.left.values().sum();
        let stopped: usize = tally.stopped.values().sum();
        eprintln!(
            "candidates fn={function:#x} branch={jump:#x}: entries={} (below depth \
             {MAX_OVERRIDE_DEPTH}: {workable}; depth {}..{}; not traced: {}), made={}: \
             turned={turned} [{}], unchanged={}, left={left} [{}], stopped={stopped} [{}]{}",
            depths.len(),
            depths.iter().min().copied().unwrap_or(0),
            depths.iter().max().copied().unwrap_or(0),
            tally.not_traced,
            tally.made,
            turned_as.join(", "),
            tally.unchanged,
            places(&tally.left),
            places(&tally.stopped),
            if ways.is_none() { " (no ways map)" } else { "" },
        );
    }
}
