//! Overrides that send a run through the other cases of a `switch` it passes.
//!
//! The compiler turns a dense `switch` into a range check and a jump through a table. No
//! conditional branch tells the cases apart, so the solver, which works on the compare before a
//! branch, proposes the bound and its neighbours at most. Here every index the range check lets
//! through is tried.

use super::search::encode_int_le;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::emulator::{
    CallOverride, ExecTraceStep, Overrides, STACK_LOW, STACK_TOP, SliceTarget, TracedRun,
    backward_slice_steps, is_overridable_mem,
};

/// Largest index a jump table's range check may admit for all its cases to be tried.
const MAX_CASE_INDEX: u64 = 255;

/// How many executed instructions before the jump the range check is looked for in.
const RANGE_CHECK_WINDOW: usize = 16;

/// Largest constant between the checked index and the value it was made from (`x - 38`).
const MAX_INDEX_SHIFT: u64 = 0x4000;

/// Most overrides for one `switch` of one traced run.
const MAX_SWITCH_OVERRIDES: usize = 768;

/// The range check of the indirect jump at step `jump`: the nearest compare before it, when a
/// conditional branch follows that compare and its right side is a small bound the left side
/// lies within.
fn range_check(steps: &[ExecTraceStep], jump: usize) -> Option<usize> {
    let nearest = (jump.saturating_sub(RANGE_CHECK_WINDOW)..jump)
        .rev()
        .find(|&k| steps[k].op_kind == 1)?;
    let check = &steps[nearest];
    let branch_follows = steps.get(nearest + 1).is_some_and(|next| next.op_kind == 2);
    (branch_follows && check.rhs_val <= MAX_CASE_INDEX && check.lhs_val <= check.rhs_val)
        .then_some(nearest)
}

/// The values of an origin that give each other index up to `bound`, when the origin held
/// `value` and reached the range check as `index`, a small constant apart within `mask`.
fn other_indices(index: u64, bound: u64, value: u64, mask: u64) -> Vec<u64> {
    let shift = index.wrapping_sub(value) & mask;
    let negated = shift.wrapping_neg() & mask;
    if shift.min(negated) > MAX_INDEX_SHIFT {
        return Vec::new();
    }
    (0..=bound)
        .filter(|&case| case != index)
        .map(|case| case.wrapping_sub(shift) & mask)
        .collect()
}

fn width_mask(width: usize) -> u64 {
    if width >= 8 {
        u64::MAX
    } else {
        (1u64 << (8 * width)) - 1
    }
}

/// For the indirect jump at `jump_va` that `traced` passes: one override for each index its
/// range check admits and the run did not take, made through whatever the index comes from: a
/// memory cell outside the stack, a stand-in call's answer, or an integer entry argument.
pub(super) fn switch_overrides(
    orig: &OrigImage,
    base_ov: &Overrides,
    traced: &TracedRun,
    jump_va: u64,
) -> Vec<Overrides> {
    let steps = &traced.exec_steps;
    let Some(jump) = steps.iter().position(|step| step.va == jump_va) else {
        return Vec::new();
    };
    let Some(check) = range_check(steps, jump) else {
        return Vec::new();
    };
    let cmp = steps[check];
    let (index, bound) = (cmp.lhs_val, cmp.rhs_val);
    let slice = backward_slice_steps(steps, SliceTarget::StepIndex(check), 20);
    let mut out: Vec<Overrides> = Vec::new();
    let mut push = |ov: Overrides| {
        if out.len() < MAX_SWITCH_OVERRIDES {
            out.push(ov);
        }
    };
    for origin in &slice {
        let addr = origin.mem_read_addr;
        let width = usize::from(origin.mem_width.clamp(1, 8));
        if addr != 0
            && !(STACK_LOW..STACK_TOP).contains(&addr)
            && is_overridable_mem(orig, addr, width)
            && !base_ov.mem.iter().any(|(a, _)| *a == addr)
            && let Some(read) = traced
                .reads
                .iter()
                .find(|r| r.address == addr && r.size == width)
        {
            for solved in other_indices(index, bound, read.value, width_mask(width)) {
                let mut ov = base_ov.clone();
                ov.mem.push((addr, encode_int_le(solved, width)));
                push(ov);
            }
        }
        let call_idx = origin.after_calls as usize;
        if origin.op_kind == 3
            && !base_ov.calls.iter().any(|(i, _)| *i == call_idx)
            && let Some(answer) = traced.call_returns.get(call_idx)
        {
            for solved in other_indices(index, bound, answer.rax, 0xffff_ffff) {
                let mut ov = base_ov.clone();
                ov.calls.push((
                    call_idx,
                    CallOverride {
                        rax: Some(solved),
                        ..CallOverride::default()
                    },
                ));
                push(ov);
            }
        }
    }
    // An index made from entry registers only, with no load and no call between.
    let root = slice.first().copied().unwrap_or(cmp);
    let from_entry = root.after_calls == 0
        && !slice
            .iter()
            .any(|step| step.mem_read_addr != 0 || step.op_kind == 3);
    if from_entry {
        let mut entry_regs = 0u32;
        let mut written_before = 0u32;
        for step in &slice {
            entry_regs |= step.reads_regs & !written_before;
            written_before |= step.writes_regs;
        }
        for (slot, register_bit) in [(0usize, 1u32), (1, 2), (2, 8), (3, 9)] {
            if (entry_regs & (1u32 << register_bit)) == 0
                || base_ov.args.iter().any(|(i, _)| *i == slot)
            {
                continue;
            }
            let Some(input) = traced.inputs.iter().find(|a| a.index == slot) else {
                continue;
            };
            for solved in other_indices(index, bound, input.value, 0xffff_ffff) {
                let mut ov = base_ov.clone();
                ov.args.push((slot, solved));
                push(ov);
            }
        }
    }
    out
}
