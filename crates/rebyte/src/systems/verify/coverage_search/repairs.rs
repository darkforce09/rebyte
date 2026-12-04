//! Breakthrough repair passes for faulting and hanging coverage-search runs.
//!
//! A faulting or hanging run NEVER counts toward coverage, yet when its dynamic trace crosses
//! into previously unreached instructions (e.g. a virtual call through a null object pointer,
//! a deep pointer chain like `this+0xc40`, or an `AutoArray::Grow` loop whose un-clamped element
//! count hits `BLOCK_LIMIT`), targeted repairs on that exact witness input turn it into an
//! agreeing coverage-increasing run.

use super::search::{GuidedDiff, GuidedRunner, encode_int_le};
use crate::engines::binary::signature::SlotKind;
use crate::engines::emulator::seeded_values::ARENA;
use crate::engines::emulator::{
    CallOverride, Emulator, Overrides, STACK_LOW, STACK_TOP, SliceTarget, Status, ValueSourceBias,
    backward_slice_steps, is_overridable_mem,
};

/// Maximum total faulting/hanging breakthrough repair attempts per function.
pub(super) const MAX_BREAKTHROUGH_REPAIRS: usize = 12;

fn looks_bad_ptr(val: u64) -> bool {
    !(0x1_0000..0x0000_8000_0000_0000).contains(&val)
}

/// Repairs a run that crossed into unreached instructions and then faulted downstream
/// (null vtable, deep pointer chain, or unmapped dereference).
pub(super) fn repair_faulting_breakthrough(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    seed: u64,
    overrides: &Overrides,
) -> Option<GuidedDiff> {
    if runner.repairs_used >= MAX_BREAKTHROUGH_REPAIRS {
        return None;
    }
    runner.repairs_used += 1;

    let non_zero_ptr_bias = ValueSourceBias {
        zero_pct: Some(0),
        ptr_pct: Some(100),
        real_globals: overrides.value_bias.real_globals,
        use_extra_ptrs: overrides.value_bias.use_extra_ptrs,
    };
    let mut attempts: Vec<(u64, Overrides)> = Vec::new();
    // 1. Same seed/overrides with non-zero pointer-heavy pool profile.
    let mut ov_bias = overrides.clone();
    ov_bias.value_bias = non_zero_ptr_bias;
    attempts.push((seed, ov_bias.clone()));

    // 2. If a memory override lives near the start of a page/object (e.g. refcount at 0x8),
    //    seed a valid vtable pointer at offset 0 of that object (`base`) so virtual calls succeed.
    let valid_vtable = (ARENA + 0x5_0000).to_le_bytes().to_vec();
    for &(addr, _) in &overrides.mem {
        let page_base = addr & !0xfff;
        let cand_bases = [page_base, addr.saturating_sub(8)];
        for base in cand_bases {
            if base < addr
                && addr - base <= 0x20
                && !overrides.mem.iter().any(|(a, _)| *a == base)
                && is_overridable_mem(runner.orig, base, 8)
            {
                let mut ov_vt = overrides.clone();
                ov_vt.mem.push((base, valid_vtable.clone()));
                attempts.push((seed, ov_vt.clone()));
                ov_vt.value_bias = non_zero_ptr_bias;
                attempts.push((seed, ov_vt));
            }
        }
    }

    // 3. Fault-driven pointer-chain repair: trace the faulting witness once, backward-slice
    //    from the faulting instruction, and seed null/non-canonical pointer sources with fresh
    //    writable arena pages.
    let traced = runner.trace_game(emulator, seed, overrides);
    if traced.run.status == Status::Fault {
        let fresh_ptrs = [ARENA + 0x5_0000, ARENA + 0x6_0000];
        let mut repaired_addrs: Vec<u64> = Vec::new();
        if !traced.exec_steps.is_empty() {
            let last_idx = traced.exec_steps.len() - 1;
            let slice =
                backward_slice_steps(&traced.exec_steps, SliceTarget::StepIndex(last_idx), 6);
            for step in slice.iter().rev() {
                if step.mem_read_addr != 0
                    && step.mem_width == 8
                    && !overrides.mem.iter().any(|(a, _)| *a == step.mem_read_addr)
                    && !repaired_addrs.contains(&step.mem_read_addr)
                    && is_overridable_mem(runner.orig, step.mem_read_addr, 8)
                {
                    repaired_addrs.push(step.mem_read_addr);
                    for &ptr in &fresh_ptrs {
                        let mut ov = ov_bias.clone();
                        ov.mem.push((step.mem_read_addr, encode_int_le(ptr, 8)));
                        attempts.push((seed, ov));
                    }
                    if repaired_addrs.len() >= 4 {
                        break;
                    }
                }
                if step.op_kind == 3 && (step.after_calls as usize) < traced.run.calls.len() {
                    let call_idx = step.after_calls as usize;
                    if !overrides.calls.iter().any(|(i, _)| *i == call_idx) {
                        let mut ov = ov_bias.clone();
                        ov.calls.push((
                            call_idx,
                            CallOverride {
                                rax: Some(fresh_ptrs[0]),
                                ..CallOverride::default()
                            },
                        ));
                        attempts.push((seed, ov));
                    }
                }
            }
        }
        // Also repair up to 4 late traced 8-byte reads that held null or non-canonical values.
        for r in traced.reads.iter().rev() {
            if repaired_addrs.len() >= 6 {
                break;
            }
            if r.size == 8
                && looks_bad_ptr(r.value)
                && !overrides.mem.iter().any(|(a, _)| *a == r.address)
                && !repaired_addrs.contains(&r.address)
                && is_overridable_mem(runner.orig, r.address, 8)
            {
                repaired_addrs.push(r.address);
                let mut ov = ov_bias.clone();
                ov.mem.push((r.address, encode_int_le(fresh_ptrs[0], 8)));
                attempts.push((seed, ov));
            }
        }
        // Repair null/non-canonical 64-bit entry pointer args.
        for arg in &traced.inputs {
            if arg.kind == SlotKind::Int
                && arg.bits == 64
                && looks_bad_ptr(arg.value)
                && !overrides.args.iter().any(|(i, _)| *i == arg.index)
            {
                let mut ov = ov_bias.clone();
                ov.args.push((arg.index, fresh_ptrs[1]));
                attempts.push((seed, ov));
            }
        }
    }

    // 4. Also try 3 nearby seeds with the non-zero pointer bias.
    for delta in 1..=3u64 {
        attempts.push((seed.wrapping_add(delta), ov_bias.clone()));
    }

    for (s, ov) in attempts {
        if let Some(diff) = runner.try_run_without_repair(emulator, s, ov) {
            return Some(diff);
        }
        if !runner.budget_left() {
            return None;
        }
    }
    None
}

/// Repairs a run that crossed into unreached instructions and then hit `Status::Hang`
/// (typically an `AutoArray::Grow` / loop where an un-overridden `count` or 32-bit length
/// parameter produced thousands of iterations).
pub(super) fn repair_hanging_breakthrough(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    seed: u64,
    overrides: &Overrides,
) -> Option<GuidedDiff> {
    if runner.repairs_used >= MAX_BREAKTHROUGH_REPAIRS {
        return None;
    }
    runner.repairs_used += 1;

    let zero_bias = ValueSourceBias {
        zero_pct: Some(100),
        ptr_pct: overrides.value_bias.ptr_pct,
        real_globals: overrides.value_bias.real_globals,
        use_extra_ptrs: overrides.value_bias.use_extra_ptrs,
    };
    let zero_ptr_bias = ValueSourceBias {
        zero_pct: Some(100),
        ptr_pct: Some(100),
        real_globals: overrides.value_bias.real_globals,
        use_extra_ptrs: overrides.value_bias.use_extra_ptrs,
    };

    let mut attempts: Vec<(u64, Overrides)> = Vec::new();
    let mut ov_zero = overrides.clone();
    ov_zero.value_bias = zero_bias;
    attempts.push((seed, ov_zero.clone()));

    let mut ov_zptr = overrides.clone();
    ov_zptr.value_bias = zero_ptr_bias;
    attempts.push((seed, ov_zptr));

    // Collect small 4-byte override values already present (e.g. `max_n = 64`).
    let mut small_ov_vals: Vec<u64> = Vec::new();
    for (_, bytes) in &overrides.mem {
        if bytes.len() == 4 {
            let v = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as u64;
            if (1..=256).contains(&v) && !small_ov_vals.contains(&v) {
                small_ov_vals.push(v);
            }
        }
    }

    // Trace the hanging run once to clamp adjacent 4-byte counts and 32-bit entry lengths.
    let traced = runner.trace_game(emulator, seed, overrides);
    let mut clamp_addrs: Vec<u64> = Vec::new();
    for r in &traced.reads {
        if r.size != 4
            || overrides.mem.iter().any(|(a, _)| *a == r.address)
            || clamp_addrs.contains(&r.address)
            || !is_overridable_mem(runner.orig, r.address, 4)
        {
            continue;
        }
        let near_existing = overrides
            .mem
            .iter()
            .any(|(a, _)| a.abs_diff(r.address) <= 0x40);
        if near_existing || clamp_addrs.len() < 6 {
            clamp_addrs.push(r.address);
            if clamp_addrs.len() >= 10 {
                break;
            }
        }
    }
    for addr in clamp_addrs {
        let mut vals = vec![0u64, 1, 2, 4, 8];
        for &v in &small_ov_vals {
            for cand in [v, v.saturating_sub(1), v.saturating_add(1)] {
                if !vals.contains(&cand) {
                    vals.push(cand);
                }
            }
        }
        for v in vals {
            let mut ov = overrides.clone();
            ov.mem.push((addr, encode_int_le(v, 4)));
            attempts.push((seed, ov));
        }
    }
    for arg in &traced.inputs {
        if arg.kind == SlotKind::Int
            && arg.bits == 32
            && !overrides.args.iter().any(|(i, _)| *i == arg.index)
        {
            let mut vals = vec![0u64, 1, 2, 32, 64, 65];
            for &v in &small_ov_vals {
                for cand in [v, v.saturating_add(1)] {
                    if !vals.contains(&cand) {
                        vals.push(cand);
                    }
                }
            }
            for v in vals {
                if (STACK_LOW..STACK_TOP).contains(&v) {
                    continue;
                }
                let mut ov = ov_zero.clone();
                ov.args.push((arg.index, v));
                attempts.push((seed, ov));
            }
        }
    }

    for delta in 1..=2u64 {
        attempts.push((seed.wrapping_add(delta), ov_zero.clone()));
    }

    for (s, ov) in attempts {
        if let Some(diff) = runner.try_run_without_repair(emulator, s, ov) {
            return Some(diff);
        }
        if !runner.budget_left() {
            return None;
        }
    }
    None
}
