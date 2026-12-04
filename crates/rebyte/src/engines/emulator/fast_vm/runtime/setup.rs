//! Per-run Win64 state setup for `FastVM`, delegating seeding to `core/run_setup.rs`.

use std::sync::Arc;

use super::super::decode::ir::CompiledProgram;
use super::cpu::{CpuState, RCX, WIN64_INT_ARGS};
use super::memory::FastMemory;
use super::stand_in::CallState;
use crate::engines::emulator::core::memory_map::ENTRY_RSP;
use crate::engines::emulator::core::run_result::{InputArg, RunSpec};
use crate::engines::emulator::core::run_setup::{build_entry_frame, sync_values_and_overrides};

#[allow(clippy::too_many_arguments)]
pub(in crate::engines::emulator::fast_vm) fn setup_fast_run(
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    call_state: &mut CallState,
    covered_max: &mut Vec<u32>,
    covered_dirty: &mut Vec<usize>,
    covered_overflow: &mut std::collections::HashSet<(u64, u32)>,
    spec: &RunSpec<'_>,
    capture_trace: bool,
) -> Vec<InputArg> {
    let orig = Arc::clone(mem.orig());
    sync_values_and_overrides(
        &mut mem.values,
        &orig,
        &mut mem.mem_overrides,
        &mut call_state.call_overrides,
        &mut call_state.callee_overrides,
        spec,
    );
    mem.overrides_active = spec.overrides.is_some();
    mem.low = spec.low;
    mem.high = spec.high;
    mem.extra_code.clear();
    mem.extra_code.extend_from_slice(spec.extra);
    if spec.need_coverage {
        let span = spec.high.saturating_sub(spec.low) as usize;
        if span > covered_max.len() {
            covered_max.resize(span, 0);
        }
    }
    covered_dirty.clear();
    covered_overflow.clear();
    call_state.calls.clear();
    call_state.garbage = None;
    call_state.last_recomp_block = None;

    cpu.reset(ENTRY_RSP);

    let frame = build_entry_frame(&mem.values, spec, capture_trace);
    for position in 0..4 {
        cpu.gpr[WIN64_INT_ARGS[position]] = frame.int_args[position];
        cpu.write_xmm_low64_zero_hi(position, frame.xmm_args[position]);
    }
    mem.init_entry_stack(&frame.stack);
    call_state.entry_arg0 = cpu.gpr[RCX];
    frame.inputs
}

/// Decodes scratch-memory code ranges (`extra`) into a reusable [`CompiledProgram`].
pub(in crate::engines::emulator::fast_vm) fn compile_extra_ranges(
    mem: &FastMemory,
    extra: &[(u64, u64)],
) -> CompiledProgram {
    let mut owned: Vec<(u64, Vec<u8>)> = Vec::with_capacity(extra.len());
    for &(lo, hi) in extra {
        if hi > lo {
            let mut buf = vec![0u8; (hi - lo) as usize];
            mem.read_scratch_slice(lo, &mut buf);
            owned.push((lo, buf));
        }
    }
    let slices: Vec<(u64, &[u8])> = owned.iter().map(|(a, b)| (*a, b.as_slice())).collect();
    super::super::decode::decoder::compile_ranges(&slices)
}

/// Cached decoded original-image program keyed by `(orig_id, low, high)`.
pub(in crate::engines::emulator::fast_vm) type CachedOrigProgram =
    (u64, u64, u64, Arc<CompiledProgram>);

/// Cached decoded scratch-recomp program keyed by its extra VA ranges.
pub(in crate::engines::emulator::fast_vm) type CachedRecompProgram =
    (Vec<(u64, u64)>, Arc<CompiledProgram>);

/// Resolves (or caches) the decoded [`CompiledProgram`] for `spec` (orig image, scratch extra, or mixed).
pub(in crate::engines::emulator::fast_vm) fn resolve_program(
    mem: &FastMemory,
    last_orig_prog: &mut Option<CachedOrigProgram>,
    last_recomp_prog: &mut Option<CachedRecompProgram>,
    spec: &RunSpec<'_>,
) -> Arc<CompiledProgram> {
    let has_orig = spec.high > spec.low;
    let has_extra = !spec.extra.is_empty();
    if has_orig && !has_extra {
        let orig_id = mem.orig().id();
        if let Some((id, lo, hi, ref prog)) = *last_orig_prog
            && id == orig_id
            && lo == spec.low
            && hi == spec.high
        {
            return Arc::clone(prog);
        }
        let prog = super::super::compile_orig_cached(mem.orig(), spec.low, spec.high);
        *last_orig_prog = Some((orig_id, spec.low, spec.high, Arc::clone(&prog)));
        return prog;
    }
    if !has_orig && has_extra {
        if let Some((ref ranges, ref prog)) = *last_recomp_prog
            && ranges.as_slice() == spec.extra
        {
            return Arc::clone(prog);
        }
        let prog = Arc::new(compile_extra_ranges(mem, spec.extra));
        *last_recomp_prog = Some((spec.extra.to_vec(), Arc::clone(&prog)));
        return prog;
    }
    let mut owned: Vec<(u64, Vec<u8>)> = Vec::with_capacity(1 + spec.extra.len());
    if has_orig {
        let len = (spec.high - spec.low) as usize;
        owned.push((spec.low, mem.orig().read(spec.low, len)));
    }
    for &(lo, hi) in spec.extra {
        if hi > lo {
            let mut buf = vec![0u8; (hi - lo) as usize];
            mem.read_scratch_slice(lo, &mut buf);
            owned.push((lo, buf));
        }
    }
    let slices: Vec<(u64, &[u8])> = owned.iter().map(|(a, b)| (*a, b.as_slice())).collect();
    Arc::new(super::super::decode::decoder::compile_ranges(&slices))
}

/// Drains dirty basic-block coverage entries into a fresh `HashSet` (or resets them cleanly).
pub(in crate::engines::emulator::fast_vm) fn drain_covered(
    need_coverage: bool,
    covered_max: &mut [u32],
    covered_dirty: &mut Vec<usize>,
    covered_overflow: &mut std::collections::HashSet<(u64, u32)>,
) -> std::collections::HashSet<(u64, u32)> {
    if need_coverage && (!covered_dirty.is_empty() || !covered_overflow.is_empty()) {
        let mut covered =
            std::collections::HashSet::with_capacity(covered_dirty.len() + covered_overflow.len());
        for off in covered_dirty.drain(..) {
            let sz = covered_max[off];
            covered_max[off] = 0;
            if sz > 0 {
                covered.insert((off as u64, sz));
            }
        }
        for entry in covered_overflow.drain() {
            covered.insert(entry);
        }
        covered
    } else {
        for off in covered_dirty.drain(..) {
            covered_max[off] = 0;
        }
        covered_overflow.clear();
        std::collections::HashSet::new()
    }
}
