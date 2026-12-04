//! Trace-only bounded backward dataflow slicer for `FastVM` divergence diagnosis and concolic
//! branch analysis.
//!
//! Invoked strictly inside `exec_loop::<NEED_COV, true>` (the single failing diagnostic seed or
//! coverage frontier trace); LLVM completely dead-code-eliminates all calls when `TRACED == false`,
//! ensuring 0 ns overhead on normal 5,000-seed verification runs.

use std::collections::HashSet;

use super::super::decode::ir::{FastInsn, MemAddr, Op, Operand, REG_NONE, REG_RIP};
use super::cpu::{CpuState, RAX, RCX, RDX, RSP};
use crate::engines::emulator::core::memory_map::TEB_BASE;
use crate::engines::emulator::core::run_result::ExecTraceStep;
use crate::engines::emulator::core::run_state::TraceBuffer;

/// Target value or memory cell from which to compute a backward causal dataflow slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliceTarget {
    /// Register at function end (`0..=15` GPR, `16..=31` XMM).
    Reg(u8),
    /// Non-stack memory byte/word address written before return.
    Mem(u64),
    /// Argument register passed to outgoing call `#call_index` (`0..=15` GPR, `16..=31` XMM).
    CallArg { call_index: usize, reg: u8 },
    /// Specific instruction step index (used by concolic frontier analysis).
    StepIndex(usize),
}

/// Computes the effective virtual address of `mem` against the current `cpu` state.
#[inline]
pub(in crate::engines::emulator::fast_vm) fn eval_mem_addr(mem: MemAddr, cpu: &CpuState) -> u64 {
    if mem.base == REG_RIP {
        let ea = mem.disp as u64;
        return if mem.gs_seg {
            ea.wrapping_add(TEB_BASE)
        } else {
            ea
        };
    }
    let mut ea = mem.disp as u64;
    if mem.base != REG_NONE {
        ea = ea.wrapping_add(cpu.gpr[usize::from(mem.base)]);
    }
    if mem.index != REG_NONE {
        let idx = cpu.gpr[usize::from(mem.index)] << mem.scale_shift;
        ea = ea.wrapping_add(idx);
    }
    if mem.addr32 {
        ea &= 0xffff_ffff;
    }
    if mem.gs_seg {
        ea = ea.wrapping_add(TEB_BASE);
    }
    ea
}

#[inline]
fn reg_bit(reg: u8, is_xmm: bool) -> u32 {
    if is_xmm {
        if reg < 16 { 1u32 << (16 + reg) } else { 0 }
    } else if reg < 16 {
        1u32 << reg
    } else if (16..20).contains(&reg) {
        1u32 << (reg - 16)
    } else {
        0
    }
}

fn op_read_regs(op: Operand) -> u32 {
    match op {
        Operand::None | Operand::Imm(_) => 0,
        Operand::Reg { reg, .. } => reg_bit(reg, false),
        Operand::Xmm(x) => reg_bit(x, true),
        Operand::Mem { addr, .. } => {
            let mut m = 0u32;
            if addr.base < 16 {
                m |= reg_bit(addr.base, false);
            }
            if addr.index < 16 {
                m |= reg_bit(addr.index, false);
            }
            m
        }
    }
}

fn op_write_regs(op: Operand) -> u32 {
    match op {
        Operand::Reg { reg, .. } => reg_bit(reg, false),
        Operand::Xmm(x) => reg_bit(x, true),
        Operand::None | Operand::Imm(_) | Operand::Mem { .. } => 0,
    }
}

fn read_op_concrete(op: Operand, cpu: &CpuState) -> u64 {
    match op {
        Operand::None => 0,
        Operand::Imm(v) => v,
        Operand::Reg { reg, width } => {
            let raw = if reg < 16 {
                cpu.gpr[usize::from(reg)]
            } else if (16..20).contains(&reg) {
                (cpu.gpr[usize::from(reg - 16)] >> 8) & 0xff
            } else {
                0
            };
            match width {
                1 => raw & 0xff,
                2 => raw & 0xffff,
                4 => raw & 0xffff_ffff,
                _ => raw,
            }
        }
        Operand::Xmm(x) => cpu.read_xmm_low64(usize::from(x)),
        Operand::Mem { addr, .. } => eval_mem_addr(addr, cpu),
    }
}

fn is_pure_overwrite(op: Op) -> bool {
    matches!(
        op,
        Op::Mov
            | Op::Movzx
            | Op::Movsx
            | Op::Lea
            | Op::Pop
            | Op::Setcc(_)
            | Op::Bsf
            | Op::Bsr
            | Op::Popcnt
            | Op::Movss
            | Op::Movsd
            | Op::Movaps
            | Op::Movups
            | Op::Movdqa
            | Op::Movdqu
            | Op::Movd
            | Op::Movq
            | Op::Cvtsi2ss
            | Op::Cvtsi2sd
            | Op::Cvtss2si
            | Op::Cvttss2si
            | Op::Cvtsd2si
            | Op::Cvttsd2si
            | Op::Cvtss2sd
            | Op::Cvtsd2ss
            | Op::Cvtdq2ps
            | Op::Cvtps2dq
            | Op::Cvttps2dq
            | Op::Cvtdq2pd
            | Op::Cvtps2pd
            | Op::Cvtpd2ps
            | Op::Cvtpd2dq
            | Op::Cvttpd2dq
            | Op::Sqrtss
            | Op::Sqrtsd
    )
}

fn is_compare_op(op: Op) -> bool {
    matches!(
        op,
        Op::Cmp
            | Op::Test
            | Op::Bt
            | Op::Ucomiss
            | Op::Comiss
            | Op::Ucomisd
            | Op::Comisd
            | Op::Ptest
    )
}

/// Whether `op` leaves the condition flags a later conditional jump reads other than it found
/// them. A call counts: behind it the flags are its callee's.
fn sets_flags(op: Op) -> bool {
    is_compare_op(op)
        || matches!(
            op,
            Op::Add
                | Op::Adc
                | Op::Sub
                | Op::Sbb
                | Op::Inc
                | Op::Dec
                | Op::Neg
                | Op::And
                | Op::Or
                | Op::Xor
                | Op::Shl
                | Op::Shr
                | Op::Sar
                | Op::Rol
                | Op::Ror
                | Op::Shld
                | Op::Shrd
                | Op::Imul1
                | Op::Imul2
                | Op::Imul3
                | Op::Mul1
                | Op::Idiv
                | Op::Div
                | Op::Bts
                | Op::Btr
                | Op::Btc
                | Op::Bsf
                | Op::Bsr
                | Op::Popcnt
                | Op::Clc
                | Op::Stc
                | Op::Cmc
                | Op::Sahf
                | Op::Popfq
                | Op::Xadd
                | Op::Cmpxchg
                | Op::CallDirect
                | Op::CallIndirect
        )
}

/// Records one executed instruction into `trace.exec_steps` during a traced diagnostic run.
#[inline]
pub(in crate::engines::emulator::fast_vm) fn record_trace_step(
    insn: &FastInsn,
    cpu: &CpuState,
    calls_len: usize,
    trace: &mut TraceBuffer,
) {
    if trace.exec_steps.len() >= trace.step_limit {
        return;
    }
    let op = insn.op;
    let cmp_like = is_compare_op(op);
    let pure_overwrite = is_pure_overwrite(op);
    let mut reads = op_read_regs(insn.src) | op_read_regs(insn.src2);
    let mut writes = if cmp_like
        || matches!(
            op,
            Op::Push | Op::JmpDirect | Op::JmpIndirect | Op::Jcc(_) | Op::Jrcxz | Op::Ret | Op::Nop
        ) {
        0
    } else {
        op_write_regs(insn.dst)
    };
    if !pure_overwrite {
        reads |= op_read_regs(insn.dst);
    } else if let Operand::Mem { .. } = insn.dst {
        reads |= op_read_regs(insn.dst);
    }
    // Implicit register effects for common x86-64 instructions.
    match op {
        Op::Cdq | Op::Cqo | Op::Cwd => {
            reads |= reg_bit(RAX as u8, false);
            writes |= reg_bit(RDX as u8, false);
        }
        Op::Cdqe | Op::Cwde | Op::Cbw => {
            reads |= reg_bit(RAX as u8, false);
            writes |= reg_bit(RAX as u8, false);
        }
        Op::Imul1 | Op::Mul1 | Op::Idiv | Op::Div => {
            reads |= reg_bit(RAX as u8, false) | reg_bit(RDX as u8, false);
            writes |= reg_bit(RAX as u8, false) | reg_bit(RDX as u8, false);
        }
        Op::Shl | Op::Shr | Op::Sar | Op::Rol | Op::Ror | Op::Shld | Op::Shrd => {
            if matches!(insn.src, Operand::Reg { reg, .. } if reg as usize == RCX) {
                reads |= reg_bit(RCX as u8, false);
            }
        }
        Op::Xadd | Op::Xchg => {
            writes |= op_write_regs(insn.src);
            reads |= op_read_regs(insn.dst) | op_read_regs(insn.src);
        }
        Op::Cmpxchg => {
            reads |= reg_bit(RAX as u8, false) | op_read_regs(insn.dst) | op_read_regs(insn.src);
            writes |= reg_bit(RAX as u8, false) | op_write_regs(insn.dst);
        }
        Op::Push | Op::Pop => {
            reads |= reg_bit(RSP as u8, false);
            writes |= reg_bit(RSP as u8, false);
        }
        Op::CallDirect | Op::CallIndirect => {
            // Win64 volatile return registers clobbered/produced by calls.
            writes |= reg_bit(RAX as u8, false) | reg_bit(0, true);
        }
        _ => {}
    }

    let mut mem_read_addr = 0u64;
    let mut mem_write_addr = 0u64;
    let mut mem_width = 0u8;
    if let Operand::Mem { addr, width } = insn.src
        && op != Op::Lea
    {
        mem_read_addr = eval_mem_addr(addr, cpu);
        mem_width = width;
    }
    if let Operand::Mem { addr, width } = insn.dst {
        let ea = eval_mem_addr(addr, cpu);
        mem_width = width;
        if cmp_like {
            mem_read_addr = ea;
        } else {
            mem_write_addr = ea;
            if !pure_overwrite {
                mem_read_addr = ea;
            }
        }
    }

    let op_kind = if cmp_like {
        1
    } else if matches!(
        op,
        Op::Jcc(_) | Op::Jrcxz | Op::Loop | Op::Loope | Op::Loopne
    ) {
        2
    } else if matches!(op, Op::CallDirect | Op::CallIndirect) {
        3
    } else if matches!(op, Op::Xadd | Op::Cmpxchg) {
        4
    } else if matches!(op, Op::Sub | Op::Dec | Op::Add | Op::Inc) {
        5
    } else if op == Op::And {
        6
    } else {
        0
    };

    let lhs_val = read_op_concrete(insn.dst, cpu);
    // For arithmetic a branch may test, the right side is the value the left side must have
    // for a zero result, as it is for `cmp`.
    let width_mask = match insn.dst {
        Operand::Reg { width: 1, .. } | Operand::Mem { width: 1, .. } => 0xff,
        Operand::Reg { width: 2, .. } | Operand::Mem { width: 2, .. } => 0xffff,
        Operand::Reg { width: 4, .. } | Operand::Mem { width: 4, .. } => 0xffff_ffff,
        _ => u64::MAX,
    };
    let rhs_val = match op {
        Op::Dec => 1,
        Op::Inc => width_mask,
        Op::Add => read_op_concrete(insn.src, cpu).wrapping_neg() & width_mask,
        _ => read_op_concrete(insn.src, cpu),
    };
    // A branch behind `and` tests the result: it is recorded sign-extended, against zero.
    let (lhs_val, rhs_val) = if op == Op::And {
        let shift = 64 - width_mask.count_ones();
        let result = lhs_val & rhs_val & width_mask;
        ((((result << shift) as i64) >> shift) as u64, 0)
    } else {
        (lhs_val, rhs_val)
    };
    trace.exec_steps.push(ExecTraceStep {
        va: insn.va,
        len: insn.len,
        reads_regs: reads,
        writes_regs: writes,
        mem_read_addr,
        mem_write_addr,
        mem_width,
        after_calls: calls_len.min(u16::MAX as usize) as u16,
        op_kind,
        lhs_val,
        rhs_val,
        sets_flags: sets_flags(op),
    });
}

/// Computes a bounded backward causal dataflow slice (in chronological execution order) from
/// `target` across `steps`, returning up to `max_steps` defining instructions.
pub fn backward_slice_steps(
    steps: &[ExecTraceStep],
    target: SliceTarget,
    max_steps: usize,
) -> Vec<ExecTraceStep> {
    if steps.is_empty() || max_steps == 0 {
        return Vec::new();
    }
    let mut tainted_regs = 0u32;
    let mut tainted_mem: HashSet<u64> = HashSet::new();
    let start_idx = match target {
        SliceTarget::Reg(r) => {
            if r < 32 {
                tainted_regs |= 1u32 << r;
            }
            steps.len()
        }
        SliceTarget::Mem(addr) => {
            tainted_mem.insert(addr & !3);
            tainted_mem.insert(addr);
            steps.len()
        }
        SliceTarget::CallArg { call_index, reg } => {
            if reg < 32 {
                tainted_regs |= 1u32 << reg;
            }
            let cap = call_index.min(u16::MAX as usize) as u16;
            steps
                .iter()
                .position(|s| s.after_calls > cap)
                .unwrap_or(steps.len())
        }
        SliceTarget::StepIndex(idx) => {
            let clamped = idx.min(steps.len() - 1);
            let s = steps[clamped];
            tainted_regs |= s.reads_regs;
            if s.mem_read_addr != 0 {
                tainted_mem.insert(s.mem_read_addr);
                tainted_mem.insert(s.mem_read_addr & !3);
            }
            let mut out = vec![s];
            let mut rest = collect_backward(
                &steps[..clamped],
                &mut tainted_regs,
                &mut tainted_mem,
                max_steps.saturating_sub(1),
            );
            rest.append(&mut out);
            return rest;
        }
    };
    collect_backward(
        &steps[..start_idx],
        &mut tainted_regs,
        &mut tainted_mem,
        max_steps,
    )
}

fn collect_backward(
    steps: &[ExecTraceStep],
    tainted_regs: &mut u32,
    tainted_mem: &mut HashSet<u64>,
    max_steps: usize,
) -> Vec<ExecTraceStep> {
    let mut picked = Vec::new();
    for step in steps.iter().rev() {
        if picked.len() >= max_steps || (*tainted_regs == 0 && tainted_mem.is_empty()) {
            break;
        }
        let hits_reg = (step.writes_regs & *tainted_regs) != 0;
        let hits_mem = step.mem_write_addr != 0
            && (tainted_mem.contains(&step.mem_write_addr)
                || tainted_mem.contains(&(step.mem_write_addr & !3)));
        if !hits_reg && !hits_mem {
            continue;
        }
        picked.push(*step);
        if hits_reg {
            *tainted_regs &= !step.writes_regs;
        }
        if hits_mem {
            tainted_mem.remove(&step.mem_write_addr);
            tainted_mem.remove(&(step.mem_write_addr & !3));
        }
        // Propagate taint backward to the defining instruction's inputs (excluding pure RSP).
        let rsp_bit = 1u32 << (RSP as u8);
        *tainted_regs |= step.reads_regs & !rsp_bit;
        if step.mem_read_addr != 0 {
            tainted_mem.insert(step.mem_read_addr);
            tainted_mem.insert(step.mem_read_addr & !3);
        }
    }
    picked.reverse();
    picked
}
