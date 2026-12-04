//! Debugging aid (`REBYTE_EXPLAIN_UNREACHED`): for each reached conditional branch that still
//! has an unreached side when the search ends, what the jump depends on.
//!
//! It reads the same trace the concolic solver reads and changes no run and no verdict. Its
//! lines go to stderr, one per branch:
//! `unreached fn=0x… branch=0x… <always|never> taken: <kind> on <sources>`.

use std::sync::OnceLock;

use super::call_writes::{call_that_received, receiver_among};
use super::concolic::{compare_of, is_flag_setter};
use super::search::{GuidedRunner, active_frontiers, covers_offset};
use crate::engines::binary::disasm::{CondBranch, FunctionCfg};
use crate::engines::emulator::seeded_values::ARENA;
use crate::engines::emulator::{
    ENTRY_RSP, Emulator, ExecTraceStep, STACK_LOW, STACK_TOP, SliceTarget, TracedRun,
    backward_slice_steps,
};

/// Whether `REBYTE_EXPLAIN_UNREACHED` is set.
pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| rebyte_core::config::env().explain_unreached)
}

/// Names where the memory `step` reads lives: a stack object a call filled, a value the function
/// stored on its stack, an argument passed on the stack, object memory, or a global.
fn place(traced: &TracedRun, step: &ExecTraceStep, before: usize) -> String {
    let addr = step.mem_read_addr;
    if (STACK_LOW..STACK_TOP).contains(&addr) {
        let width = u64::from(step.mem_width.clamp(1, 8));
        let earlier = &traced.exec_steps[..before.min(traced.exec_steps.len())];
        let last_store = earlier.iter().rposition(|store| {
            store.mem_write_addr != 0
                && store.mem_write_addr < addr + width
                && addr < store.mem_write_addr + u64::from(store.mem_width.max(1))
        });
        if call_that_received(traced, step, before).is_some() {
            "a local object a call filled".to_string()
        } else if let Some(at) = last_store {
            stored_local(traced, &earlier[at], step)
        } else if addr >= ENTRY_RSP + 0x28 {
            // The fifth argument and those after it lie above the caller's home space.
            "an entry argument passed on the stack".to_string()
        } else {
            "stack memory it never wrote".to_string()
        }
    } else if (ARENA..ARENA + (1 << 40)).contains(&addr) {
        "object memory".to_string()
    } else {
        "a global".to_string()
    }
}

/// For a stack slot the function stored into at `store` and reads at `read`: where it stored
/// what, and whether a stand-in call received the slot's object between the two, so that a real
/// callee could have changed the slot.
fn stored_local(traced: &TracedRun, store: &ExecTraceStep, read: &ExecTraceStep) -> String {
    let received = receiver_among(
        traced,
        read.mem_read_addr,
        store.after_calls as usize,
        read.after_calls as usize,
    );
    let then = match received {
        Some((call, position, offset)) => {
            format!("call {call} then received it (argument {position}, offset {offset:#x})")
        }
        None => "no call received it after that".to_string(),
    };
    format!(
        "a value it stored on its stack [{:#x} at {:#x} into rsp{:+#x}; {then}]",
        store.rhs_val,
        store.va,
        read.mem_read_addr as i64 - ENTRY_RSP as i64
    )
}

/// What the conditional branch at step `idx` of `traced` depends on.
fn describe(traced: &TracedRun, idx: usize) -> String {
    let steps = &traced.exec_steps;
    let Some(cmp_idx) = compare_of(steps, idx, |kind| is_flag_setter(kind, true) || kind == 6)
    else {
        return "no compare found before the jump".to_string();
    };
    let cmp = steps[cmp_idx];
    let kind = match cmp.op_kind {
        4 => "reference count",
        5 => "arithmetic",
        6 => "bit test",
        _ if (cmp.reads_regs >> 16) != 0 => "float compare",
        _ => "compare",
    };
    let on_stack = |value: u64| (STACK_LOW..STACK_TOP).contains(&value);
    if cmp.op_kind == 1 && cmp.mem_read_addr == 0 && on_stack(cmp.lhs_val) != on_stack(cmp.rhs_val)
    {
        // One side is an address in the function's frame, the other a pointer from elsewhere:
        // the test an inlined assignment makes before it copies onto itself.
        return "a pointer compared with the address of a local of its own".to_string();
    }
    let mut sources: Vec<String> = Vec::new();
    if cmp.mem_read_addr != 0 {
        sources.push(place(traced, &cmp, cmp_idx));
    }
    let slice = backward_slice_steps(steps, SliceTarget::StepIndex(cmp_idx), 20);
    for origin in &slice {
        if origin.mem_read_addr != 0 && origin.va != cmp.va {
            sources.push(place(traced, origin, cmp_idx));
        }
        if origin.op_kind == 3 {
            sources.push("a call's result".to_string());
        }
    }
    if sources.is_empty() {
        let root = slice.first().copied().unwrap_or(cmp);
        let from = if root.after_calls == 0 {
            "an entry argument"
        } else {
            "a computed value"
        };
        sources.push(from.to_string());
    }
    sources.sort_unstable();
    sources.dedup();
    format!("{kind} on {}", sources.join(" + "))
}

/// Prints one line for each of `frontiers`, the branches of the function at `function` that
/// were reached with one side still unreached, from the first of `traced_runs` that passes it.
/// `is_reached` tells whether the instruction at an offset of the function ran in a counted run.
pub(super) fn explain_unreached(
    function: u64,
    frontiers: &[&CondBranch],
    traced_runs: &[TracedRun],
    is_reached: impl Fn(u64) -> bool,
) {
    for branch in frontiers {
        let va = function.saturating_add(branch.offset);
        let side = if branch.leaves || is_reached(branch.target) {
            "always taken"
        } else {
            "never taken"
        };
        let text = traced_runs
            .iter()
            .find_map(|traced| {
                traced
                    .exec_steps
                    .iter()
                    .position(|step| step.op_kind == 2 && step.va == va)
                    .map(|idx| describe(traced, idx))
            })
            .unwrap_or_else(|| {
                // A trace stops recording at its step limit, so its length tells whether the
                // jump lies past the end of every trace.
                let longest = traced_runs.iter().map(|run| run.exec_steps.len()).max();
                format!(
                    "not in a traced run (longest trace: {} steps)",
                    longest.unwrap_or(0)
                )
            });
        eprintln!("unreached fn={function:#x} branch={va:#x} {side}: {text}");
    }
}

/// Prints the report for the function `runner` searched, when it is asked for and something is
/// left unreached: from the stages' traces and, for a branch none of them passes, from the trace
/// of a corpus entry that covers it.
pub(super) fn report(
    runner: &GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    cfg: &FunctionCfg,
    traced_cache: Vec<(usize, TracedRun)>,
) {
    if !enabled() || runner.acc.tracker.all_reached() {
        return;
    }
    let frontiers = active_frontiers(cfg, &runner.acc.tracker);
    let mut traced: Vec<TracedRun> = traced_cache.into_iter().map(|(_, run)| run).collect();
    let mut added = 0usize;
    for branch in &frontiers {
        let va = runner.ctx.address.saturating_add(branch.offset);
        let passed = traced.iter().any(|run| {
            run.exec_steps
                .iter()
                .any(|step| step.op_kind == 2 && step.va == va)
        });
        let entry = runner
            .corpus
            .iter()
            .find(|entry| covers_offset(&entry.covered, branch.offset))
            .map(|entry| (entry.seed, entry.overrides.clone()));
        if let (false, true, Some((seed, overrides))) = (passed, added < 32, entry) {
            traced.push(runner.trace_game(emulator, seed, &overrides));
            added += 1;
        }
    }
    explain_unreached(runner.ctx.address, &frontiers, &traced, |offset| {
        runner.acc.tracker.is_reached(offset)
    });
    super::candidate_report::report(runner, emulator, &frontiers);
}
