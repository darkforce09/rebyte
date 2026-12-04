//! Trace-only `FastVM` region checkpoints and hang back-edge localization.
//!
//! Every entry point in this module is called strictly inside `if TRACED` branches of
//! `FastVm::exec_loop` and `FastMemory::record_non_stack_write`, so LLVM dead-code-eliminates
//! all checkpoint work on `TRACED == false` runs (0 ns overhead on normal 5,000-seed verification).

use super::super::decode::ir::{FastInsn, Op, Operand};
use super::cpu::{CpuState, RCX, RSP};
use crate::engines::emulator::core::run_result::{
    HangHotLoop, RegionCheckpoint, TRACE_CHECKPOINT_LIMIT,
};
use crate::engines::emulator::core::run_state::TraceBuffer;

/// Maximum distinct back-edges tracked per traced run to bound memory usage.
const MAX_BACK_EDGES: usize = 256;

/// Straight-line basic-block sampling cadence when no call or loop boundary occurs.
pub(in crate::engines::emulator::fast_vm) const BLOCK_CHECKPOINT_STRIDE: u64 = 64;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[inline]
fn fnv_mix_u64(mut hash: u64, value: u64) -> u64 {
    if hash == 0 {
        hash = FNV_OFFSET;
    }
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Folds one non-stack write `(addr, size, value)` into the traced run's rolling write digest.
#[inline]
pub(in crate::engines::emulator::fast_vm) fn note_traced_write(
    buf: &mut TraceBuffer,
    addr: u64,
    size: usize,
    value: u64,
) {
    buf.write_count = buf.write_count.saturating_add(1);
    let mut h = fnv_mix_u64(buf.write_hash, addr);
    h = fnv_mix_u64(h, size as u64);
    buf.write_hash = fnv_mix_u64(h, value);
}

/// Computes a deterministic hash of architectural GPRs + rolling non-stack write digest.
#[inline]
pub(in crate::engines::emulator::fast_vm) fn hash_regs_rsp_writes(
    cpu: &CpuState,
    write_hash: u64,
) -> u64 {
    let mut h = fnv_mix_u64(FNV_OFFSET, write_hash);
    for &reg in &cpu.gpr {
        h = fnv_mix_u64(h, reg);
    }
    h
}

/// Records one [`RegionCheckpoint`] into `buf.checkpoints` while preserving early milestones
/// and keeping the latest boundary when the buffer reaches [`TRACE_CHECKPOINT_LIMIT`].
#[inline]
pub(in crate::engines::emulator::fast_vm) fn record_checkpoint(
    block_va: u64,
    calls_len: usize,
    block_step: u64,
    cpu: &CpuState,
    buf: &mut TraceBuffer,
) {
    let cp = RegionCheckpoint {
        block_va,
        call_index: calls_len.min(u16::MAX as usize) as u16,
        block_step: block_step.min(u32::MAX as u64) as u32,
        write_count: buf.write_count,
        write_hash: buf.write_hash,
        rsp: cpu.gpr[RSP],
        state_hash: hash_regs_rsp_writes(cpu, buf.write_hash),
    };
    if buf.checkpoints.len() < TRACE_CHECKPOINT_LIMIT {
        buf.checkpoints.push(cp);
    } else if let Some(last) = buf.checkpoints.last_mut() {
        // Keep the first 63 milestones intact for earliest-divergence alignment, updating the
        // tail slot so final state before hang/exit is still observable.
        *last = cp;
    }
}

/// Extracts a candidate loop induction / exit-test GPR index (`0..=15`) and its concrete value
/// from a compare, test, decrement, or `loop` instruction executed just before a branch.
#[inline]
pub(in crate::engines::emulator::fast_vm) fn track_loop_reg(
    insn: &FastInsn,
    cpu: &CpuState,
    last_reg: &mut u8,
    last_val: &mut u64,
) {
    match insn.op {
        Op::Cmp | Op::Test | Op::Sub | Op::Add | Op::Dec | Op::Inc => {
            if let Operand::Reg { reg, width } = insn.dst
                && reg < 16
            {
                *last_reg = reg;
                *last_val = cpu.read_gpr(reg, width);
            } else if let Operand::Reg { reg, width } = insn.src
                && reg < 16
            {
                *last_reg = reg;
                *last_val = cpu.read_gpr(reg, width);
            }
        }
        Op::Loop | Op::Loope | Op::Loopne | Op::Jrcxz => {
            *last_reg = RCX as u8;
            *last_val = cpu.gpr[RCX];
        }
        _ => {}
    }
}

/// Records one backward branch (`target_va <= latch_va`) in the back-edge hit histogram and
/// samples a checkpoint at powers-of-two iterations (`1, 2, 4, 8, ...`).
#[inline]
#[allow(clippy::too_many_arguments)]
pub(in crate::engines::emulator::fast_vm) fn record_back_edge(
    latch_va: u64,
    target_va: u64,
    calls_len: usize,
    block_step: u64,
    cpu: &CpuState,
    induction_reg: u8,
    induction_val: u64,
    buf: &mut TraceBuffer,
) {
    let key = (latch_va, target_va);
    let hits = if let Some(entry) = buf.back_edges.get_mut(&key) {
        entry.0 = entry.0.saturating_add(1);
        entry.1 = induction_reg;
        entry.2 = induction_val;
        entry.0
    } else if buf.back_edges.len() < MAX_BACK_EDGES {
        buf.back_edges
            .insert(key, (1, induction_reg, induction_val));
        1
    } else {
        return;
    };
    if hits.is_power_of_two() {
        record_checkpoint(target_va, calls_len, block_step, cpu, buf);
    }
}

/// Records the final checkpoint and extracts top-3 hot loops when a traced run hangs.
#[inline]
pub(in crate::engines::emulator::fast_vm) fn record_hang(
    va: u64,
    calls_len: usize,
    block_step: u64,
    cpu: &CpuState,
    trace: Option<&mut TraceBuffer>,
) {
    if let Some(buf) = trace {
        record_checkpoint(va, calls_len, block_step, cpu, buf);
        finalize_hang_loops(buf);
    }
}

/// Extracts up to 3 hottest backward-branch loops on `Status::Hang` (sorted deterministically
/// by `iterations DESC, target_va ASC, latch_va ASC`).
pub(in crate::engines::emulator::fast_vm) fn finalize_hang_loops(buf: &mut TraceBuffer) {
    if buf.back_edges.is_empty() {
        return;
    }
    let mut ranked: Vec<HangHotLoop> = buf
        .back_edges
        .iter()
        .map(
            |(&(latch_va, target_va), &(iterations, induction_reg, induction_val))| HangHotLoop {
                latch_va,
                target_va,
                iterations,
                induction_reg,
                induction_val,
            },
        )
        .collect();
    ranked.sort_by(|a, b| {
        b.iterations
            .cmp(&a.iterations)
            .then_with(|| a.target_va.cmp(&b.target_va))
            .then_with(|| a.latch_va.cmp(&b.latch_va))
    });
    ranked.truncate(3);
    buf.hang_loops = ranked;
}
