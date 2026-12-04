//! Debugging aid (`REBYTE_TRACE_CALLS`): what the two runs of each seed of one function did.

use std::collections::HashSet;
use std::sync::OnceLock;

use super::seed_eval::{SeedOutcome, indirect_hints_from_calls};
use crate::engines::emulator::{Call, Emulator, RunSpec, STACK_LOW, STACK_TOP, TracedRun};

/// Room for executed instructions in the traces of two runs that end differently.
const APART_TRACE_STEPS: usize = 1 << 17;

/// How many reads and jumps of each run are printed for two runs that end differently.
const APART_ITEMS: usize = 12;

/// The memory outside the stack a traced run reads: the reading instruction and the address of
/// each eight bytes read, in the order read.
fn reads_of(traced: &TracedRun) -> Vec<(u64, u64)> {
    let mut reads = Vec::new();
    for step in &traced.exec_steps {
        let addr = step.mem_read_addr;
        if addr == 0 || (STACK_LOW..STACK_TOP).contains(&addr) {
            continue;
        }
        let last = addr.saturating_add(u64::from(step.mem_width.max(1)) - 1);
        let mut qword = addr & !7;
        while qword <= last {
            reads.push((step.va, qword));
            let Some(next) = qword.checked_add(8) else {
                break;
            };
            qword = next;
        }
    }
    reads
}

/// The first reads of `mine` at addresses `theirs` never reads, as `instruction:address`.
fn only_reads(mine: &[(u64, u64)], theirs: &[(u64, u64)]) -> String {
    let known: HashSet<u64> = theirs.iter().map(|(_, addr)| *addr).collect();
    let mut seen = HashSet::new();
    mine.iter()
        .filter(|(_, addr)| !known.contains(addr) && seen.insert(*addr))
        .take(APART_ITEMS)
        .map(|(va, addr)| format!("{va:#x}:{addr:#x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The last conditional jumps of a traced run, each once and in the order passed, with the two
/// values its compare saw the last time: where a run that does not end goes round.
fn last_jumps(traced: &TracedRun) -> String {
    let steps = &traced.exec_steps;
    let mut jumps: Vec<(u64, u64, u64)> = Vec::new();
    for at in (0..steps.len()).rev() {
        let va = steps[at].va;
        if steps[at].op_kind != 2 || jumps.iter().any(|(seen, _, _)| *seen == va) {
            continue;
        }
        let compare = steps[at.saturating_sub(4)..at]
            .iter()
            .rev()
            .find(|step| matches!(step.op_kind, 1 | 5));
        let (lhs, rhs) = compare.map_or((0, 0), |step| (step.lhs_val, step.rhs_val));
        jumps.push((va, lhs, rhs));
        if jumps.len() == APART_ITEMS {
            break;
        }
    }
    jumps
        .iter()
        .rev()
        .map(|(va, lhs, rhs)| format!("{va:#x}:{lhs:#x}?{rhs:#x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// For two runs of one seed that end or are judged differently: how long each trace is, the
/// first memory each version alone reads, and the jumps each passed last. Both versions get the
/// same inputs, so the first address only one of them reads is where their ways part.
fn runs_apart(emulator: &mut Emulator, game_spec: &RunSpec<'_>, our_spec: &RunSpec<'_>) -> String {
    let game = emulator.run_traced_steps(game_spec, APART_TRACE_STEPS);
    let ours = emulator.run_traced_steps(our_spec, APART_TRACE_STEPS);
    let (game_reads, our_reads) = (reads_of(&game), reads_of(&ours));
    format!(
        " game_steps={} our_steps={} game_only_reads=[{}] our_only_reads=[{}] game_last_jumps=[{}] our_last_jumps=[{}]",
        game.exec_steps.len(),
        ours.exec_steps.len(),
        only_reads(&game_reads, &our_reads),
        only_reads(&our_reads, &game_reads),
        last_jumps(&game),
        last_jumps(&ours)
    )
}

/// What each call of a run got in the four integer argument registers and, where the call site
/// is known, how far a stand-in may write through each slot: a stand-in writes through every
/// argument that points at the stack, so two runs whose frames lie differently part here.
fn arguments_of(side: &str, calls: &[Call]) -> String {
    let lines: Vec<String> = calls
        .iter()
        .enumerate()
        .map(|(at, call)| {
            format!(
                "
  {side} #{at} {:#x} ints={:x?} caps={:?}",
                call.target, call.raw_ints, call.site_stack_write_caps
            )
        })
        .collect();
    lines.concat()
}

/// The function `REBYTE_TRACE_CALLS` names, and the callee it narrows the output to.
fn traced_function() -> Option<(u64, Option<u64>)> {
    static WANTED: OnceLock<Option<(u64, Option<u64>)>> = OnceLock::new();
    *WANTED.get_or_init(|| {
        let text = rebyte_core::config::env().trace_calls?;
        let mut parts = text
            .split(':')
            .map(|part| u64::from_str_radix(part.trim().trim_start_matches("0x"), 16).ok());
        Some((parts.next().flatten()?, parts.next().flatten()))
    })
}

/// Debugging aid (`REBYTE_TRACE_CALLS`): runs both versions once more for this seed, the game's
/// code with the trace on, and prints how the seed was judged, how each run ended, what each
/// stand-in call answered (`target=rax` in call order), the inputs the guided search forced and,
/// when the two runs end differently or the seed is judged to differ, where they part
/// ([`runs_apart`]); for a seed judged to differ also the arguments of every call
/// ([`arguments_of`]).
pub(super) fn trace_seed(
    emulator: &mut Emulator,
    game_spec: &RunSpec<'_>,
    our_spec: &RunSpec<'_>,
    outcome: &SeedOutcome,
) {
    let Some((function, callee)) = traced_function() else {
        return;
    };
    if function != game_spec.entry {
        return;
    }
    let ours = emulator.run(our_spec);
    let hints = if our_spec.call_sites.is_some() {
        indirect_hints_from_calls(&ours.calls)
    } else {
        Vec::new()
    };
    let traced = emulator.run_traced(&RunSpec {
        indirect_hints: &hints,
        ..*game_spec
    });
    let answers: Vec<String> = traced
        .run
        .calls
        .iter()
        .zip(&traced.call_returns)
        .filter(|(call, _)| callee.is_none_or(|wanted| call.target == wanted))
        .map(|(call, answer)| format!("{:#x}={:#x}", call.target, answer.rax))
        .collect();
    let judged = match outcome {
        SeedOutcome::Skipped { .. } => "skipped",
        SeedOutcome::Agreed { .. } => "agreed",
        SeedOutcome::Differs { .. } => "differs",
    };
    let forced = game_spec
        .overrides
        .map(|overrides| format!(" forced={overrides:?}"))
        .unwrap_or_default();
    let our_targets: Vec<String> = ours
        .calls
        .iter()
        .filter(|call| callee.is_none_or(|wanted| call.target == wanted))
        .map(|call| format!("{:#x}", call.target))
        .collect();
    let differs = matches!(outcome, SeedOutcome::Differs { .. });
    let apart = if differs || traced.run.status != ours.status {
        let game_spec = RunSpec {
            indirect_hints: &hints,
            ..*game_spec
        };
        let mut apart = runs_apart(emulator, &game_spec, our_spec);
        if differs {
            apart.push_str(&arguments_of("game", &traced.run.calls));
            apart.push_str(&arguments_of("ours", &ours.calls));
        }
        apart
    } else {
        String::new()
    };
    eprintln!(
        "trace seed={} guided={} outcome={judged} game={:?} ours={:?} fault={:?} calls={}: {} ours_fault={:?} ours_calls={}: {}{forced}{apart}",
        game_spec.seed,
        game_spec.overrides.is_some(),
        traced.run.status,
        ours.status,
        traced.run.fault,
        traced.run.calls.len(),
        answers.join(" "),
        ours.fault,
        ours.calls.len(),
        our_targets.join(" ")
    );
}
