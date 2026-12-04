//! Self-referential (`base + disp`) and 8-byte pointer-pair mutations for Phase 2 coverage search.
//!
//! Covers Bohemia's inline `StaticArray` / `AutoArray` buffer checks (`*pData == base + 0x14`),
//! circular list sentinels (`node->next == this`), and container pointer pairs (`begin == end`,
//! `m_460 == m_470`) that random arena seeding cannot match by chance.

use std::collections::HashSet;

use super::search::encode_int_le;
use super::targeted_mutations::FrontierHints;
use crate::engines::binary::signature::SlotKind;
use crate::engines::emulator::{Overrides, ReadEvent, TracedRun, ValueSourceBias};

/// Minimum address threshold treating a 64-bit entry argument as a live pointer rather than a small integer.
const MIN_PTR_ARG: u64 = 0x1_0000;
/// Maximum distance between a traced 8-byte field read and an entry pointer argument to treat
/// the field as belonging to that object (covers large structs up to `+0x4000`, e.g. `+0xc40`).
const MAX_OBJECT_FIELD_SPAN: u64 = 0x4000;
/// Maximum byte distance between two 8-byte reads considered a relational pointer pair.
const MAX_QWORD_PAIR_SPAN: u64 = 0x100;

/// Appends self-referential pointer (`base ± disp`), 8-byte relational pointer-pair, and
/// entry-argument pointer-pair overrides into `round1` and `round2`.
#[allow(clippy::too_many_arguments)]
pub(super) fn append_pointer_mutations(
    base: &Overrides,
    traced: &TracedRun,
    selected_reads: &[&ReadEvent],
    hints: &FrontierHints,
    overridden_mem: &HashSet<u64>,
    overridden_args: &HashSet<usize>,
    round1: &mut Vec<Overrides>,
    round2: &mut Vec<Overrides>,
) {
    let qword_reads: Vec<&ReadEvent> = selected_reads
        .iter()
        .copied()
        .filter(|r| r.size == 8 && !overridden_mem.contains(&r.address))
        .collect();
    let ptr_args: Vec<(usize, u64)> = traced
        .inputs
        .iter()
        .filter(|a| a.kind == SlotKind::Int && a.bits == 64 && a.value >= MIN_PTR_ARG)
        .map(|a| (a.index, a.value))
        .collect();
    let mut emitted_mem: HashSet<(u64, u64)> = HashSet::new();
    let mut push_mem = |dst: &mut Vec<Overrides>, read: &ReadEvent, val: u64| {
        if val != read.value && emitted_mem.insert((read.address, val)) {
            let mut ov = base.clone();
            ov.mem.push((read.address, encode_int_le(val, 8)));
            dst.push(ov);
        }
    };

    // 1. Self-referential `base + disp` / `base - disp` pointers (e.g. `*pData == base + 0x14`).
    // Iterate all `selected_reads` qwords (<= 24: 16 late + 8 early) so early object-header reads
    // deduplicated before a loop (such as `[this]`) are never truncated behind loop reads.
    for r in &qword_reads {
        for &disp in hints.ptr_offsets.iter().take(6) {
            push_mem(round1, r, r.address.wrapping_add_signed(disp));
            push_mem(round2, r, r.address.wrapping_sub_signed(disp));
        }
        for &(_, arg_ptr) in &ptr_args {
            if r.address.abs_diff(arg_ptr) <= MAX_OBJECT_FIELD_SPAN {
                for &disp in hints.ptr_offsets.iter().take(6) {
                    push_mem(round1, r, arg_ptr.wrapping_add_signed(disp));
                }
                push_mem(round2, r, arg_ptr);
            }
        }
    }

    // 2. Nearby 8-byte pointer-pair equality / offset mutations (`m_460 == m_470`, `begin == end`).
    let mut pairs_tried = 0usize;
    'qpairs: for i in 0..qword_reads.len() {
        for j in (i + 1)..qword_reads.len() {
            let (a, b) = (qword_reads[i], qword_reads[j]);
            if a.address.abs_diff(b.address) > MAX_QWORD_PAIR_SPAN {
                continue;
            }
            if a.value != b.value {
                push_mem(round1, a, b.value);
                push_mem(round2, b, a.value);
            } else {
                push_mem(round2, a, b.value.wrapping_add(0x10));
            }
            for &disp in hints.ptr_offsets.iter().take(3) {
                push_mem(round2, a, b.value.wrapping_add_signed(disp));
                push_mem(round2, b, a.value.wrapping_add_signed(disp));
            }
            pairs_tried += 1;
            if pairs_tried >= 8 {
                break 'qpairs;
            }
        }
    }

    // 3. Entry-argument pointer equality / offset mutations (`arg_i == arg_j + disp`) and
    //    short `[begin, end)` iterator-range spans (`+0x10..+0x40`) with non-zero pointer bias
    //    so container algorithms (`remove_if`, `sort`) iterate 1-4 elements without faulting.
    let mut emitted_arg: HashSet<(usize, u64)> = HashSet::new();
    let ptr_bias = ValueSourceBias {
        zero_pct: Some(0),
        ptr_pct: Some(100),
        real_globals: base.value_bias.real_globals,
        use_extra_ptrs: base.value_bias.use_extra_ptrs,
    };
    for &(idx_i, val_i) in &ptr_args {
        if overridden_args.contains(&idx_i) {
            continue;
        }
        for &(idx_j, val_j) in &ptr_args {
            if idx_i == idx_j {
                continue;
            }
            if val_i != val_j && emitted_arg.insert((idx_i, val_j)) {
                let mut ov = base.clone();
                ov.args.push((idx_i, val_j));
                round2.push(ov);
            }
            let mut spans: Vec<i64> = hints.ptr_offsets.iter().copied().take(4).collect();
            for mult in [2i64, 3] {
                if let Some(&d) = hints.ptr_offsets.first()
                    && d > 0
                    && d <= 0x80
                    && !spans.contains(&(d * mult))
                {
                    spans.push(d * mult);
                }
            }
            for default_span in [0x10i64, 0x20, 0x30] {
                if !spans.contains(&default_span) {
                    spans.push(default_span);
                }
            }
            for disp in spans {
                let target = val_j.wrapping_add_signed(disp);
                if target != val_i && emitted_arg.insert((idx_i, target)) {
                    let mut ov = base.clone();
                    ov.args.push((idx_i, target));
                    round2.push(ov.clone());
                    if disp > 0 && disp <= 0x40 {
                        ov.value_bias = ptr_bias;
                        round1.push(ov);
                    }
                }
            }
        }
    }
}

/// Appends 32-bit relational read-pair overrides (`count == capacity`, `count == capacity ± 1`),
/// coupled `(count, capacity)` `AutoArray` growth pairs (`(0, 64)`, `(1, 64)`, `(64, 64)` plus
/// coupled 32-bit resize-length argument), and 64-bit obfuscated pointer-pair overrides.
#[allow(clippy::too_many_arguments)]
pub(super) fn append_relational_pair_mutations(
    base: &Overrides,
    traced: &TracedRun,
    selected_reads: &[&ReadEvent],
    hints: &FrontierHints,
    overridden_args: &HashSet<usize>,
    round1: &mut Vec<Overrides>,
    round2: &mut Vec<Overrides>,
) {
    let int32_reads: Vec<_> = selected_reads
        .iter()
        .copied()
        .filter(|r| r.size == 4)
        .collect();
    let first_int32_arg = traced
        .inputs
        .iter()
        .find(|a| a.kind == SlotKind::Int && a.bits == 32 && !overridden_args.contains(&a.index))
        .map(|a| a.index);
    let mut pairs_tried = 0usize;
    'pairs: for i in 0..int32_reads.len() {
        for j in (i + 1)..int32_reads.len() {
            let (a, b) = (int32_reads[i], int32_reads[j]);
            if a.address.abs_diff(b.address) > 0x40 {
                continue;
            }
            for target_val in [b.value, b.value.wrapping_add(1), b.value.wrapping_sub(1)] {
                let mut ov = base.clone();
                ov.mem.push((a.address, encode_int_le(target_val, 4)));
                round2.push(ov);
            }
            for target_val in [a.value, a.value.wrapping_add(1), a.value.wrapping_sub(1)] {
                let mut ov = base.clone();
                ov.mem.push((b.address, encode_int_le(target_val, 4)));
                round2.push(ov);
            }
            // Coupled `(count, capacity)` overrides for Bohemia `AutoArray` (`+0x8` count, `+0x10`
            // capacity): hits `capacity >> 1 >= 0x20` cleanly, including the 3-way `AutoArray::Realloc`
            // sandwich `capacity (64) < req (65) < count (66)` with 1 shrink iteration and zero hang.
            if pairs_tried < 2 && a.address.abs_diff(b.address) <= 0x18 {
                let (lo_addr, hi_addr) = if a.address < b.address {
                    (a.address, b.address)
                } else {
                    (b.address, a.address)
                };
                for (cnt, cap) in [(0u64, 64u64), (1, 64), (64, 64), (66, 64), (64, 0), (64, 1)] {
                    let mut ov = base.clone();
                    ov.mem.push((lo_addr, encode_int_le(cnt, 4)));
                    ov.mem.push((hi_addr, encode_int_le(cap, 4)));
                    round2.push(ov);
                }
                if let Some(arg_idx) = first_int32_arg {
                    for (cnt, cap, req) in [
                        (66u64, 64u64, 65u64),
                        (0, 64, 65),
                        (1, 64, 65),
                        (64, 64, 65),
                    ] {
                        let mut ov = base.clone();
                        ov.mem.push((lo_addr, encode_int_le(cnt, 4)));
                        ov.mem.push((hi_addr, encode_int_le(cap, 4)));
                        ov.args.push((arg_idx, req));
                        round1.push(ov);
                    }
                }
            }
            pairs_tried += 1;
            if pairs_tried >= 6 {
                break 'pairs;
            }
        }
    }
    // Obfuscated 64-bit pointer pairs: `([p+off1] + [p+off2]) ^ key == ptr`.
    if !hints.ptrs.is_empty() {
        let keys: Vec<u64> = hints
            .ints
            .iter()
            .filter(|&&v| v.unsigned_abs() > 0x1_0000)
            .map(|&v| v as u64)
            .take(4)
            .collect();
        if !keys.is_empty() {
            let qword_reads: Vec<_> = selected_reads
                .iter()
                .copied()
                .filter(|r| r.size == 8)
                .collect();
            'qpairs: for i in 0..qword_reads.len() {
                for j in (i + 1)..qword_reads.len() {
                    let (a, b) = (qword_reads[i], qword_reads[j]);
                    if a.address.abs_diff(b.address) > 0x20 {
                        continue;
                    }
                    for &ptr in hints.ptrs.iter().take(2) {
                        for &key in &keys {
                            let wanted = ptr ^ key;
                            let mut ov1 = base.clone();
                            ov1.mem
                                .push((a.address, encode_int_le(wanted.wrapping_sub(b.value), 8)));
                            round1.push(ov1);
                            let mut ov2 = base.clone();
                            ov2.mem
                                .push((a.address, encode_int_le(wanted ^ b.value, 8)));
                            round2.push(ov2);
                        }
                    }
                    break 'qpairs;
                }
            }
        }
    }
}
