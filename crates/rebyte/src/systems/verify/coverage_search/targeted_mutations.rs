//! Traced-run driven branch, value, pointer, and vftable mutations for uncovered blocks.

use std::collections::HashSet;

use super::search::encode_int_le;
use crate::engines::binary::disasm::CondBranch;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::signature::SlotKind;
use crate::engines::emulator::seeded_values::{ARENA, float_bits};
use crate::engines::emulator::{
    CallOverride, Overrides, TracedRun, ValueSourceBias, is_overridable_mem,
};
use crate::systems::verify::emulation_check::SeedContext;

/// How many of a traced run's last calls name the callees that get one answer for all their
/// calls.
const CALLEE_WIDE_CALLS: usize = 8;

pub(super) struct FrontierHints {
    pub(super) ints: Vec<i64>,
    pub(super) floats: Vec<f64>,
    pub(super) ptrs: Vec<u64>,
    pub(super) ptr_offsets: Vec<i64>,
    pub(super) masks: Vec<u64>,
    pub(super) any_float_cmp: bool,
}

pub(super) fn collect_hints(branches: &[&CondBranch]) -> FrontierHints {
    let mut ints = Vec::new();
    let mut floats = Vec::new();
    let mut ptrs = Vec::new();
    let mut ptr_offsets = Vec::new();
    let mut masks = Vec::new();
    let mut any_float_cmp = false;
    for b in branches {
        any_float_cmp |= b.is_float_cmp;
        if let Some(m) = b.bit_mask
            && !masks.contains(&m)
        {
            masks.push(m);
        }
        for &v in &b.block_ints {
            if !ints.contains(&v) {
                ints.push(v);
            }
        }
        for &f in &b.block_floats {
            if !floats.iter().any(|x: &f64| x.to_bits() == f.to_bits()) {
                floats.push(f);
            }
        }
        for &p in &b.block_ptrs {
            if !ptrs.contains(&p) {
                ptrs.push(p);
            }
        }
        for &off in &b.block_ptr_offsets {
            if !ptr_offsets.contains(&off) {
                ptr_offsets.push(off);
            }
        }
    }
    FrontierHints {
        ints,
        floats,
        ptrs,
        ptr_offsets,
        masks,
        any_float_cmp,
    }
}

/// One answer for every stand-in call to a callee, for the callees of the traced run's last
/// calls (nearest the frontier first). A chain of "call, test the answer, leave" steps is walked
/// in one run then; an answer forced by call number holds for one step only, and every step it
/// opens adds calls that move the numbers behind it.
pub(super) fn callee_wide_mutations(base: &Overrides, traced: &TracedRun) -> Vec<Overrides> {
    let mut callees: Vec<u64> = Vec::new();
    let mut mutations = Vec::new();
    for (rev_off, call) in traced
        .run
        .calls
        .iter()
        .enumerate()
        .rev()
        .take(CALLEE_WIDE_CALLS)
    {
        if callees.contains(&call.target) || base.callees.iter().any(|(c, _)| *c == call.target) {
            continue;
        }
        callees.push(call.target);
        for v in [0u64, 1, 2, u64::MAX, ARENA + 0x1_0000] {
            let mut ov = base.clone();
            ov.callees.push((
                call.target,
                CallOverride {
                    rax: Some(v),
                    ..CallOverride::default()
                },
            ));
            mutations.push(ov);
        }
        if traced
            .call_returns
            .get(rev_off)
            .is_some_and(|r| r.kind == SlotKind::Float)
        {
            for f in [0.0f64, 1.0, -1.0] {
                let mut ov = base.clone();
                ov.callees.push((
                    call.target,
                    CallOverride {
                        xmm0: Some(float_bits(f, 32)),
                        ..CallOverride::default()
                    },
                ));
                mutations.push(ov);
            }
        }
    }
    mutations
}

pub(super) fn build_targeted_mutations(
    game: &OrigImage,
    ctx: &SeedContext<'_>,
    base: &Overrides,
    traced: &TracedRun,
    hints: &FrontierHints,
) -> Vec<Overrides> {
    let mut round1: Vec<Overrides> = Vec::new();
    let mut round2: Vec<Overrides> = Vec::new();
    let overridden_calls: HashSet<usize> = base.calls.iter().map(|(i, _)| *i).collect();
    let overridden_mem: HashSet<u64> = base.mem.iter().map(|(a, _)| *a).collect();
    let overridden_args: HashSet<usize> = base.args.iter().map(|(i, _)| *i).collect();

    // Round 1a: Same-seed ValueSourceBias flips (cheap, high-leverage — never starved by later rounds).
    if base.value_bias.is_empty() {
        for bias in [
            ValueSourceBias {
                zero_pct: Some(100),
                ..ValueSourceBias::default()
            },
            ValueSourceBias {
                zero_pct: Some(0),
                ..ValueSourceBias::default()
            },
            ValueSourceBias {
                real_globals: Some(true),
                ..ValueSourceBias::default()
            },
            ValueSourceBias {
                real_globals: Some(false),
                ..ValueSourceBias::default()
            },
        ] {
            let mut ov = base.clone();
            ov.value_bias = bias;
            round1.push(ov);
        }
    }

    // Round 1b: Atomic RMW / write-only locations (Unicorn TCG `lock inc`/`lock xadd` fires
    // MEM_WRITE rather than MEM_READ, so refcount fields like `[rbx + 8]` appear in writes).
    let read_addrs: HashSet<u64> = traced.reads.iter().map(|r| r.address).collect();
    let mut rmw_addrs: Vec<(u64, usize)> = Vec::new();
    for w in traced.writes_ordered.iter().rev() {
        if (w.size == 4 || w.size == 8)
            && !read_addrs.contains(&w.address)
            && !overridden_mem.contains(&w.address)
            && is_overridable_mem(game, w.address, w.size)
            && !rmw_addrs.iter().any(|(a, _)| *a == w.address)
        {
            rmw_addrs.push((w.address, w.size));
            if rmw_addrs.len() >= 12 {
                break;
            }
        }
    }
    for &(addr, size) in &rmw_addrs {
        let vals: &[u64] = if size == 8 {
            &[0, 1, ARENA + 0x3_0000]
        } else {
            &[0, 1, 2, u64::MAX]
        };
        for &v in vals {
            let mut ov = base.clone();
            ov.mem.push((addr, encode_int_le(v, size)));
            round1.push(ov);
        }
    }

    // 1. Call-return and out-param mutations (reverse order: calls nearest the frontier first).
    let n_calls = traced.run.calls.len();
    for call_idx in (0..n_calls).rev().take(8) {
        if overridden_calls.contains(&call_idx) {
            continue;
        }
        // Round 1: core boundary return values (`0`, `1`, `-1`, valid ptr) + out-param steering.
        for v in [0u64, 1, u64::MAX, ARENA + 0x1_0000] {
            let mut ov = base.clone();
            ov.calls.push((
                call_idx,
                CallOverride {
                    rax: Some(v),
                    ..CallOverride::default()
                },
            ));
            round1.push(ov);
        }
        for out_q in [0u64, ARENA + 0x2_0000] {
            let mut ov = base.clone();
            ov.calls.push((
                call_idx,
                CallOverride {
                    out_first_qword: Some(out_q),
                    ..CallOverride::default()
                },
            ));
            round1.push(ov);
        }
        // Round 2: frontier constants and float returns.
        for &imm in hints.ints.iter().take(4) {
            let v = imm as u64;
            if !matches!(v, 0 | 1 | u64::MAX) {
                let mut ov = base.clone();
                ov.calls.push((
                    call_idx,
                    CallOverride {
                        rax: Some(v),
                        ..CallOverride::default()
                    },
                ));
                round2.push(ov);
            }
        }
        for &ptr in hints.ptrs.iter().chain(ctx.extra_ptrs.iter()).take(4) {
            let mut ov = base.clone();
            ov.calls.push((
                call_idx,
                CallOverride {
                    rax: Some(ptr),
                    ..CallOverride::default()
                },
            ));
            round2.push(ov);
        }
        if hints.any_float_cmp
            || traced
                .call_returns
                .get(call_idx)
                .is_some_and(|r| r.kind == SlotKind::Float)
        {
            let mut fvals: Vec<f64> = vec![0.0, 1.0, -1.0];
            for &f in hints.floats.iter().take(4) {
                if !fvals.iter().any(|x| x.to_bits() == f.to_bits()) {
                    fvals.push(f);
                }
            }
            for f in fvals {
                let mut ov = base.clone();
                ov.calls.push((
                    call_idx,
                    CallOverride {
                        xmm0: Some(float_bits(f, 32)),
                        ..CallOverride::default()
                    },
                ));
                round2.push(ov);
            }
        }
    }

    // 2. Writable/lazy memory-read mutations (prioritize late reads near frontier + early guards).
    let valid_reads: Vec<_> = traced
        .reads
        .iter()
        .filter(|r| {
            !overridden_mem.contains(&r.address) && is_overridable_mem(game, r.address, r.size)
        })
        .collect();
    let mut selected_reads = Vec::new();
    for r in valid_reads.iter().rev().take(16) {
        selected_reads.push(*r);
    }
    for r in valid_reads.iter().take(8) {
        if !selected_reads.iter().any(|s| s.address == r.address) {
            selected_reads.push(*r);
        }
    }
    for (r_idx, r) in selected_reads.iter().enumerate() {
        let mut r1_vals: Vec<u64> = Vec::new();
        let mut r2_vals: Vec<u64> = Vec::new();
        let mask = if r.size >= 8 {
            u64::MAX
        } else {
            (1u64 << (r.size * 8)) - 1
        };
        let push_to = |dst: &mut Vec<u64>, other: &[u64], v: u64| {
            let masked = v & mask;
            if masked != (r.value & mask) && !dst.contains(&masked) && !other.contains(&masked) {
                dst.push(masked);
            }
        };
        match r.size {
            1 | 2 | 4 => {
                push_to(&mut r1_vals, &[], 0);
                push_to(&mut r1_vals, &[], 1);
                if r_idx < 8 {
                    for &imm in hints.ints.iter().take(4) {
                        push_to(&mut r1_vals, &[], imm as u64);
                    }
                }
                push_to(&mut r2_vals, &r1_vals, 2);
                push_to(&mut r2_vals, &r1_vals, u64::MAX);
                push_to(&mut r2_vals, &r1_vals, r.value.wrapping_add(1));
                push_to(&mut r2_vals, &r1_vals, r.value.wrapping_sub(1));
                for &m in &hints.masks {
                    push_to(&mut r1_vals, &r2_vals, r.value ^ m);
                    push_to(&mut r2_vals, &r1_vals, r.value & !m);
                    push_to(&mut r2_vals, &r1_vals, r.value | m);
                }
                for &imm in hints.ints.iter().take(8) {
                    push_to(&mut r2_vals, &r1_vals, imm as u64);
                    if r.size == 4 && (2..=128).contains(&imm) {
                        let shifted = (imm as u64) << 1;
                        push_to(&mut r2_vals, &r1_vals, shifted);
                        push_to(&mut r2_vals, &r1_vals, shifted + 2);
                    }
                }
                if r.size == 4 && hints.any_float_cmp {
                    let old_f = f32::from_bits(r.value as u32);
                    push_to(&mut r1_vals, &r2_vals, 0.0f32.to_bits() as u64);
                    push_to(&mut r2_vals, &r1_vals, 1.0f32.to_bits() as u64);
                    push_to(&mut r2_vals, &r1_vals, (-1.0f32).to_bits() as u64);
                    if old_f.is_finite() {
                        push_to(&mut r2_vals, &r1_vals, (-old_f).to_bits() as u64);
                        push_to(&mut r2_vals, &r1_vals, (old_f * 0.5).to_bits() as u64);
                        push_to(&mut r2_vals, &r1_vals, (old_f * 2.0).to_bits() as u64);
                    }
                    for &f in hints.floats.iter().take(6) {
                        push_to(&mut r2_vals, &r1_vals, (f as f32).to_bits() as u64);
                    }
                }
            }
            8 => {
                push_to(&mut r1_vals, &[], 0);
                push_to(&mut r1_vals, &[], ARENA + 0x3_0000);
                for &ptr in hints.ptrs.iter().take(3) {
                    push_to(&mut r1_vals, &[], ptr);
                }
                push_to(&mut r2_vals, &r1_vals, 1);
                for &ptr in hints.ptrs.iter().chain(ctx.extra_ptrs.iter()).take(6) {
                    push_to(&mut r2_vals, &r1_vals, ptr);
                }
            }
            _ => continue,
        }
        for v in r1_vals {
            let mut ov = base.clone();
            ov.mem.push((r.address, encode_int_le(v, r.size)));
            round1.push(ov);
        }
        for v in r2_vals {
            let mut ov = base.clone();
            ov.mem.push((r.address, encode_int_le(v, r.size)));
            round2.push(ov);
        }
    }

    // 2b. Self-referential (`base + disp`) and 8-byte pointer-pair equality mutations.
    super::pointer_mutations::append_pointer_mutations(
        base,
        traced,
        &selected_reads,
        hints,
        &overridden_mem,
        &overridden_args,
        &mut round1,
        &mut round2,
    );

    // 2c. Relational read-pair, coupled `(count, capacity)` container, and obfuscated pointer pairs.
    super::pointer_mutations::append_relational_pair_mutations(
        base,
        traced,
        &selected_reads,
        hints,
        &overridden_args,
        &mut round1,
        &mut round2,
    );

    // 3. Entry-argument mutations (core values in Round 1, extras in Round 2).
    for arg in &traced.inputs {
        if overridden_args.contains(&arg.index) {
            continue;
        }
        let mut r1_vals: Vec<u64> = Vec::new();
        let mut r2_vals: Vec<u64> = Vec::new();
        let mask = if arg.bits >= 64 {
            u64::MAX
        } else {
            (1u64 << arg.bits) - 1
        };
        let push_to = |dst: &mut Vec<u64>, other: &[u64], v: u64| {
            let masked = v & mask;
            if masked != (arg.value & mask) && !dst.contains(&masked) && !other.contains(&masked) {
                dst.push(masked);
            }
        };
        if arg.kind == SlotKind::Float {
            for f in [0.0, 1.0, -1.0] {
                push_to(&mut r1_vals, &[], float_bits(f, arg.bits));
            }
            for &f in hints.floats.iter().take(4) {
                push_to(&mut r1_vals, &[], float_bits(f, arg.bits));
            }
            for f in [0.5, -0.5, 2.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                push_to(&mut r2_vals, &r1_vals, float_bits(f, arg.bits));
            }
            for &f in ctx.extra_floats.iter().take(4) {
                push_to(&mut r2_vals, &r1_vals, float_bits(f, arg.bits));
            }
        } else if arg.bits == 64 {
            push_to(&mut r1_vals, &[], 0);
            push_to(&mut r1_vals, &[], ARENA + 0x4_0000);
            for &ptr in hints.ptrs.iter().take(4) {
                push_to(&mut r1_vals, &[], ptr);
            }
            push_to(&mut r2_vals, &r1_vals, 1);
            for &ptr in ctx.extra_ptrs.iter().take(6) {
                push_to(&mut r2_vals, &r1_vals, ptr);
            }
        } else {
            push_to(&mut r1_vals, &[], 0);
            push_to(&mut r1_vals, &[], 1);
            push_to(&mut r1_vals, &[], u64::MAX);
            for &m in &hints.masks {
                push_to(&mut r1_vals, &[], arg.value ^ m);
            }
            for &imm in hints.ints.iter().take(4) {
                push_to(&mut r1_vals, &[], imm as u64);
            }
            push_to(&mut r2_vals, &r1_vals, 2);
            push_to(&mut r2_vals, &r1_vals, arg.value.wrapping_add(1));
            push_to(&mut r2_vals, &r1_vals, arg.value.wrapping_sub(1));
            push_to(&mut r2_vals, &r1_vals, arg.value ^ 1);
            for &m in &hints.masks {
                push_to(&mut r2_vals, &r1_vals, arg.value & !m);
                push_to(&mut r2_vals, &r1_vals, arg.value | m);
            }
            for &imm in hints.ints.iter().skip(4).take(4) {
                push_to(&mut r2_vals, &r1_vals, imm as u64);
            }
        }
        for v in r1_vals {
            let mut ov = base.clone();
            ov.args.push((arg.index, v));
            round1.push(ov);
        }
        for v in r2_vals {
            let mut ov = base.clone();
            ov.args.push((arg.index, v));
            round2.push(ov);
        }
    }

    round1.extend(round2);
    round1
}
