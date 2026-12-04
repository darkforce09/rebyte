//! Concolic frontier solver backed by `FastVM`'s traced instruction & dataflow log.
//!
//! Inspects concrete operands of flag-setting `cmp` / `test` / `ucomis*` / `lock xadd`
//! instructions immediately preceding unreached frontier branches, slices backward to the
//! originating memory read, call return, or entry argument, and synthesizes exact
//! [`Overrides`] to flip the branch cleanly (especially stub-return checks and RefCount
//! destructor branches that random fuzzing misses).

use std::collections::HashSet;

use super::search::encode_int_le;
use crate::engines::binary::disasm::CondBranch;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::emulator::{
    CallOverride, ExecTraceStep, Overrides, STACK_LOW, STACK_TOP, SliceTarget, TracedRun,
    backward_slice_steps, is_overridable_mem,
};
use crate::systems::verify::emulation_check::SeedContext;

const MAX_CONCOLIC_OVERRIDES: usize = 64;

/// Synthesizes targeted [`Overrides`] by inspecting concrete operands of flag-setting
/// instructions right before each frontier branch in `traced.exec_steps` and tracing backward
/// to their originating input memory cell, stubbed call return, or entry argument.
pub(super) fn build_concolic_overrides(
    orig: &OrigImage,
    ctx: &SeedContext<'_>,
    base_ov: &Overrides,
    traced: &TracedRun,
    frontiers: &[&CondBranch],
) -> Vec<Overrides> {
    concolic_overrides(orig, ctx, base_ov, traced, frontiers, false)
}

/// Whether a traced step of kind `op_kind` sets the flags a branch reads: `cmp`/`test`/`ucomis*`
/// (1), `lock xadd` (4) and, with `arithmetic`, `sub`/`dec`/`add`/`inc` (5) as well.
pub(super) fn is_flag_setter(op_kind: u8, arithmetic: bool) -> bool {
    matches!(op_kind, 1 | 4) || (arithmetic && op_kind == 5)
}

/// How far back from a jump the instruction that set its flags is looked for.
const MAX_FLAG_DISTANCE: usize = 32;

/// The step whose flags the conditional jump at step `jump` reads, when `accepts` takes its
/// kind for a compare: the nearest such step among the four before the jump, or else the
/// nearest step before the jump that sets flags, however many moves and loads stand between.
pub(super) fn compare_of(
    steps: &[ExecTraceStep],
    jump: usize,
    accepts: impl Fn(u8) -> bool,
) -> Option<usize> {
    let jump = jump.min(steps.len());
    let near = (jump.saturating_sub(4)..jump)
        .rev()
        .find(|&k| accepts(steps[k].op_kind));
    if near.is_some() {
        return near;
    }
    let setter = (jump.saturating_sub(MAX_FLAG_DISTANCE)..jump)
        .rev()
        .find(|&k| steps[k].sets_flags)?;
    accepts(steps[setter].op_kind).then_some(setter)
}

/// [`build_concolic_overrides`] with the choice of flag setters: see [`is_flag_setter`]. With
/// `arithmetic`, the compare of a jump is also found further back: see [`compare_of`].
pub(super) fn concolic_overrides(
    orig: &OrigImage,
    ctx: &SeedContext<'_>,
    base_ov: &Overrides,
    traced: &TracedRun,
    frontiers: &[&CondBranch],
    arithmetic: bool,
) -> Vec<Overrides> {
    if traced.exec_steps.is_empty() || frontiers.is_empty() {
        return Vec::new();
    }
    let frontier_vas: HashSet<u64> = frontiers
        .iter()
        .map(|b| ctx.address.saturating_add(b.offset))
        .collect();
    let mut out: Vec<Overrides> = Vec::new();
    let mut seen_branch_vas = HashSet::new();

    for (idx, step) in traced.exec_steps.iter().enumerate() {
        if out.len() >= MAX_CONCOLIC_OVERRIDES {
            break;
        }
        if step.op_kind != 2 || !frontier_vas.contains(&step.va) {
            continue;
        }
        if !seen_branch_vas.insert(step.va) {
            continue;
        }
        // Locate the closest flag-setting instruction (`cmp`/`test`/`ucomis*` or `lock xadd`) within 4 steps.
        let lookback_start = idx.saturating_sub(4);
        let found = if arithmetic {
            compare_of(&traced.exec_steps, idx, |kind| is_flag_setter(kind, true))
        } else {
            (lookback_start..idx)
                .rev()
                .find(|&k| is_flag_setter(traced.exec_steps[k].op_kind, false))
        };
        let Some(cmp_idx) = found else {
            continue;
        };
        let cmp_step = traced.exec_steps[cmp_idx];
        let target_vals = candidate_flip_values(&cmp_step);
        if target_vals.is_empty() {
            continue;
        }

        // Case 1: Compare/atomic directly reads a non-stack memory cell.
        if cmp_step.mem_read_addr != 0 {
            let width = usize::from(cmp_step.mem_width.clamp(1, 8));
            if is_overridable_mem(orig, cmp_step.mem_read_addr, width) {
                for &val in &target_vals {
                    push_mem_override(&mut out, base_ov, cmp_step.mem_read_addr, width, val);
                }
            }
        }

        // Case 2: Slice backward to find originating memory read, call return, or entry arg.
        let slice = backward_slice_steps(&traced.exec_steps, SliceTarget::StepIndex(cmp_idx), 20);
        for origin in &slice {
            if out.len() >= MAX_CONCOLIC_OVERRIDES {
                break;
            }
            if origin.mem_read_addr != 0 && origin.va != cmp_step.va {
                let width = usize::from(origin.mem_width.clamp(1, 8));
                if is_overridable_mem(orig, origin.mem_read_addr, width) {
                    for &val in &target_vals {
                        push_mem_override(&mut out, base_ov, origin.mem_read_addr, width, val);
                    }
                    // Affine `base + disp` repair: if the loaded value was shifted by a small
                    // constant `delta` before reaching `cmp`, solve `origin = other - delta`.
                    if let Some(read_ev) = traced
                        .reads
                        .iter()
                        .find(|r| r.address == origin.mem_read_addr && r.size == width)
                    {
                        for (this_side, other_side) in [
                            (cmp_step.lhs_val, cmp_step.rhs_val),
                            (cmp_step.rhs_val, cmp_step.lhs_val),
                        ] {
                            let delta = this_side.wrapping_sub(read_ev.value) as i64;
                            if delta != 0 && delta.unsigned_abs() <= 0x4000 {
                                let solved = other_side.wrapping_sub(delta as u64);
                                push_mem_override(
                                    &mut out,
                                    base_ov,
                                    origin.mem_read_addr,
                                    width,
                                    solved,
                                );
                            }
                        }
                    }
                }
            }
            // Originated directly from a stubbed call's return value (op_kind == 3 or after_calls > 0).
            if origin.op_kind == 3 && (origin.after_calls as usize) < traced.run.calls.len() {
                let call_idx = origin.after_calls as usize;
                let is_float = (cmp_step.reads_regs >> 16) != 0;
                for &val in &target_vals {
                    push_call_override(&mut out, base_ov, call_idx, val, is_float);
                }
            }
        }

        // Case 2b: 2-register affine `base + disp` `cmp` repair (e.g. `lea rsi, [rcx + k]; cmp rsi, rax`).
        // Checks entry-register args whose live bit flows into the comparison without intervening
        // overwrite, solving both `arg = other` and `arg = other - delta`.
        let is_two_reg_cmp =
            cmp_step.mem_read_addr == 0 && (cmp_step.reads_regs & 0xffff).count_ones() >= 2;
        if is_two_reg_cmp {
            let mut live_entry_regs = 0u32;
            let mut written_before = 0u32;
            for step in &slice {
                live_entry_regs |= step.reads_regs & !written_before;
                written_before |= step.writes_regs;
            }
            for (slot_idx, reg_bit_pos) in [(0usize, 1u32), (1, 2), (2, 8), (3, 9)] {
                if (live_entry_regs & (1u32 << reg_bit_pos)) == 0
                    || base_ov.args.iter().any(|(i, _)| *i == slot_idx)
                {
                    continue;
                }
                let Some(arg_ev) = traced.inputs.iter().find(|a| a.index == slot_idx) else {
                    continue;
                };
                for (this_side, other_side) in [
                    (cmp_step.lhs_val, cmp_step.rhs_val),
                    (cmp_step.rhs_val, cmp_step.lhs_val),
                ] {
                    let delta = this_side.wrapping_sub(arg_ev.value) as i64;
                    if delta.unsigned_abs() <= 0x4000 {
                        let solved = other_side.wrapping_sub(delta as u64);
                        if solved != arg_ev.value {
                            push_arg_override(&mut out, base_ov, slot_idx, solved, false);
                        }
                    }
                }
            }
        }

        // Case 3: If slice starts at function entry without an intervening load/call, mutate entry args.
        let root_step = slice.first().copied().unwrap_or(cmp_step);
        let direct_from_entry = root_step.after_calls == 0
            && cmp_step.mem_read_addr == 0
            && !slice.iter().any(|s| s.mem_read_addr != 0 || s.op_kind == 3);
        if direct_from_entry {
            let mut entry_regs = 0u32;
            let mut written_before = 0u32;
            for step in &slice {
                entry_regs |= step.reads_regs & !written_before;
                written_before |= step.writes_regs;
            }
            for (slot_idx, reg_bit_pos) in [(0usize, 1u32), (1, 2), (2, 8), (3, 9)] {
                if (entry_regs & (1u32 << reg_bit_pos)) != 0
                    && !base_ov.args.iter().any(|(i, _)| *i == slot_idx)
                {
                    for &val in &target_vals {
                        push_arg_override(&mut out, base_ov, slot_idx, val, false);
                    }
                }
            }
            // Check XMM0..XMM3 entry float args (`bits 16..20`).
            for slot_idx in 0..4usize {
                if (entry_regs & (1u32 << (16 + slot_idx))) != 0
                    && !base_ov.args.iter().any(|(i, _)| *i == slot_idx)
                {
                    for &val in &target_vals {
                        push_arg_override(&mut out, base_ov, slot_idx, val, true);
                    }
                }
            }
        }
    }
    out
}

pub(super) fn candidate_flip_values(step: &ExecTraceStep) -> Vec<u64> {
    let mut vals = Vec::new();
    let mut add = |v: u64| {
        if !vals.contains(&v) {
            vals.push(v);
        }
    };
    if step.op_kind == 4 {
        // Atomic `lock xadd` / `lock cmpxchg` (RefCount release checks old == 1 -> new == 0).
        add(1);
        add(2);
        add(0);
        add(step.lhs_val);
        return vals;
    }
    // General `cmp` / `test` / `ucomis*`: match RHS, neighbors, shifted thresholds, zero, and 1.
    add(step.rhs_val);
    add(step.rhs_val.wrapping_sub(1));
    add(step.rhs_val.wrapping_add(1));
    if (2..=256).contains(&step.rhs_val) {
        add(step.rhs_val << 1);
        add((step.rhs_val << 1) + 2);
    }
    add(0);
    add(1);
    if step.lhs_val != step.rhs_val {
        add(step.lhs_val);
    }
    vals
}

pub(super) fn push_arg_override(
    out: &mut Vec<Overrides>,
    base_ov: &Overrides,
    slot_idx: usize,
    val: u64,
    is_float: bool,
) {
    if out.len() >= MAX_CONCOLIC_OVERRIDES
        || (!is_float && (STACK_LOW..STACK_TOP).contains(&val))
        || base_ov.args.iter().any(|(i, _)| *i == slot_idx)
    {
        return;
    }
    let mut ov = base_ov.clone();
    ov.args.push((slot_idx, val));
    out.push(ov);
}

pub(super) fn push_mem_override(
    out: &mut Vec<Overrides>,
    base_ov: &Overrides,
    addr: u64,
    width: usize,
    val: u64,
) {
    if out.len() >= MAX_CONCOLIC_OVERRIDES
        || (STACK_LOW..STACK_TOP).contains(&val)
        || base_ov.mem.iter().any(|(a, _)| *a == addr)
    {
        return;
    }
    let mut ov = base_ov.clone();
    ov.mem.push((addr, encode_int_le(val, width)));
    out.push(ov);
}

pub(super) fn push_call_override(
    out: &mut Vec<Overrides>,
    base_ov: &Overrides,
    call_idx: usize,
    val: u64,
    is_float: bool,
) {
    if out.len() >= MAX_CONCOLIC_OVERRIDES
        || (!is_float && (STACK_LOW..STACK_TOP).contains(&val))
        || base_ov.calls.iter().any(|(i, _)| *i == call_idx)
    {
        return;
    }
    let mut ov = base_ov.clone();
    let co = if is_float {
        CallOverride {
            xmm0: Some(val),
            ..CallOverride::default()
        }
    } else {
        CallOverride {
            rax: Some(val),
            ..CallOverride::default()
        }
    };
    ov.calls.push((call_idx, co));
    out.push(ov);
}
