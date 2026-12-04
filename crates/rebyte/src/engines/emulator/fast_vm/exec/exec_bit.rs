//! Bit test/scan, conditional move/set, lock atomic, string, and flag instructions for `FastVM`.

use super::super::decode::ir::{FastInsn, Op, Operand};
use super::super::runtime::cpu::{CpuState, RAX, RCX, RDI, RSI};
use super::super::runtime::memory::FastMemory;
use super::exec_int::{ExecError, op_width, read_int_op, write_int_op};
use super::flags::{FLAG_AF, FLAG_CF, FLAG_OF, FLAG_PF, FLAG_SF, FLAG_ZF, sign_extend, width_mask};
use crate::engines::emulator::core::run_state::TraceBuffer;

#[inline]
pub(in crate::engines::emulator::fast_vm) fn exec_int_ext<const TRACED: bool>(
    insn: &FastInsn,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    mut trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    match insn.op {
        Op::Bt | Op::Bts | Op::Btr | Op::Btc => exec_bt::<TRACED>(insn, cpu, mem, calls_len, trace),
        Op::Bsf | Op::Bsr => {
            let (raw, w) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
            let val = raw & width_mask(w);
            if val == 0 {
                cpu.flags.set_zf_only(true);
                return Ok(());
            }
            let idx = if insn.op == Op::Bsf {
                u64::from(val.trailing_zeros())
            } else {
                u64::from(63 - val.leading_zeros())
            };
            cpu.flags.set_zf_only(false);
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, idx)
        }
        Op::Popcnt => {
            let (raw, w) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
            let val = raw & width_mask(w);
            let cnt = u64::from(val.count_ones());
            cpu.flags
                .set_materialized(if val == 0 { FLAG_ZF } else { 0 });
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, cnt)
        }
        Op::Cmov(cc) => {
            // x86-64: always evaluate memory source (faults even if cc is false), and 32-bit
            // cmovcc zero-extends the upper 32 bits of dst even when cc is false.
            let (val, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
            if cpu.flags.eval_cc(cc) {
                write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, val)
            } else if let Operand::Reg { reg, width: 4 } = insn.dst {
                let cur = cpu.read_gpr(reg, 4);
                cpu.write_gpr(reg, 4, cur);
                Ok(())
            } else {
                Ok(())
            }
        }
        Op::Setcc(cc) => {
            let bit = u64::from(cpu.flags.eval_cc(cc));
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, bit)
        }
        Op::Clc => {
            cpu.flags.set_cf_only(false);
            Ok(())
        }
        Op::Stc => {
            cpu.flags.set_cf_only(true);
            Ok(())
        }
        Op::Cmc => {
            let cf = !cpu.flags.cf();
            cpu.flags.set_cf_only(cf);
            Ok(())
        }
        Op::Cld => {
            cpu.flags.df = false;
            Ok(())
        }
        Op::Std => {
            cpu.flags.df = true;
            Ok(())
        }
        Op::Sahf => {
            let ah = (cpu.gpr[RAX] >> 8) & 0xff;
            let old_of = cpu.flags.of();
            let mut bits = ah & (FLAG_SF | FLAG_ZF | FLAG_AF | FLAG_PF | FLAG_CF);
            if old_of {
                bits |= FLAG_OF;
            }
            cpu.flags.set_materialized(bits);
            Ok(())
        }
        Op::Lahf => {
            let low = (cpu.flags.materialize_arith() & 0xd5) | 0x02;
            cpu.gpr[RAX] = (cpu.gpr[RAX] & !0xff00) | (low << 8);
            Ok(())
        }
        Op::Xadd => {
            let (d, w) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.dst)?;
            let (s, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
            let mask = width_mask(w);
            let sum = (d & mask).wrapping_add(s & mask) & mask;
            // Write destination first so a faulting memory store leaves `src` and flags untouched.
            write_int_op::<TRACED>(cpu, mem, calls_len, trace.as_deref_mut(), insn.dst, sum)?;
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.src, d & mask)?;
            cpu.flags.set_add(w, d & mask, s & mask, sum);
            Ok(())
        }
        Op::Cmpxchg => {
            let (d_raw, w) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.dst)?;
            let (s_raw, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
            let mask = width_mask(w);
            let acc = cpu.read_gpr(RAX as u8, w) & mask;
            let d = d_raw & mask;
            let diff = acc.wrapping_sub(d) & mask;
            cpu.flags.set_sub(w, acc, d, diff);
            if acc == d {
                write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, s_raw & mask)
            } else {
                cpu.write_gpr(RAX as u8, w, d);
                Ok(())
            }
        }
        Op::Stos => exec_stos::<TRACED>(insn.aux, cpu, mem, calls_len, trace),
        Op::Movs => exec_movs::<TRACED>(insn.aux, cpu, mem, calls_len, trace),
        _ => Err(ExecError::Fallback("unhandled int ext op")),
    }
}

#[inline]
fn exec_bt<const TRACED: bool>(
    insn: &FastInsn,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    mut trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    let w = op_width(insn.dst);
    let bits = i64::from(w) * 8;
    match insn.dst {
        Operand::Reg { reg, width } => {
            let (raw_idx, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
            let bit = (raw_idx as u32) & (u32::from(width) * 8 - 1);
            let val = cpu.read_gpr(reg, width);
            let old = ((val >> bit) & 1) != 0;
            cpu.flags.set_cf_only(old);
            let next = match insn.op {
                Op::Bt => return Ok(()),
                Op::Bts => val | (1u64 << bit),
                Op::Btr => val & !(1u64 << bit),
                Op::Btc => val ^ (1u64 << bit),
                _ => unreachable!(),
            };
            cpu.write_gpr(reg, width, next);
            Ok(())
        }
        Operand::Mem { addr, width } => {
            let base_ea = cpu.compute_addr(&addr);
            let (ea, bit) = match insn.src {
                Operand::Imm(imm) => (base_ea, (imm as u32) & (u32::from(width) * 8 - 1)),
                Operand::Reg { reg, width: rw } => {
                    let signed_idx = sign_extend(cpu.read_gpr(reg, rw), rw);
                    let word_off = signed_idx.div_euclid(bits);
                    let bit_off = signed_idx.rem_euclid(bits) as u32;
                    let ea = base_ea.wrapping_add((word_off.wrapping_mul(i64::from(width))) as u64);
                    (ea, bit_off)
                }
                _ => return Err(ExecError::Fallback("bt bad src")),
            };
            let mut buf = [0u8; 8];
            let sz = usize::from(width.min(8));
            mem.read::<TRACED>(ea, &mut buf[..sz], trace.as_deref_mut())?;
            let val = u64::from_le_bytes(buf);
            let old = ((val >> bit) & 1) != 0;
            cpu.flags.set_cf_only(old);
            let next = match insn.op {
                Op::Bt => return Ok(()),
                Op::Bts => val | (1u64 << bit),
                Op::Btr => val & !(1u64 << bit),
                Op::Btc => val ^ (1u64 << bit),
                _ => unreachable!(),
            };
            mem.write::<TRACED>(ea, &next.to_le_bytes()[..sz], calls_len, trace)?;
            Ok(())
        }
        _ => Err(ExecError::Fallback("bt bad dst")),
    }
}

fn exec_stos<const TRACED: bool>(
    aux: u8,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    mut trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    let rep = (aux & 0x10) != 0;
    let w = usize::from(aux & 0x0f);
    let step = if cpu.flags.df {
        (w as u64).wrapping_neg()
    } else {
        w as u64
    };
    let val = cpu.gpr[RAX].to_le_bytes();
    if !rep {
        let dst = cpu.gpr[RDI];
        mem.write::<TRACED>(dst, &val[..w], calls_len, trace)?;
        cpu.gpr[RDI] = dst.wrapping_add(step);
        return Ok(());
    }
    while cpu.gpr[RCX] != 0 {
        let dst = cpu.gpr[RDI];
        mem.write::<TRACED>(dst, &val[..w], calls_len, trace.as_deref_mut())?;
        cpu.gpr[RDI] = dst.wrapping_add(step);
        cpu.gpr[RCX] = cpu.gpr[RCX].wrapping_sub(1);
    }
    Ok(())
}

fn exec_movs<const TRACED: bool>(
    aux: u8,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    mut trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    let rep = (aux & 0x10) != 0;
    let w = usize::from(aux & 0x0f);
    let step = if cpu.flags.df {
        (w as u64).wrapping_neg()
    } else {
        w as u64
    };
    let mut buf = [0u8; 8];
    if !rep {
        let src = cpu.gpr[RSI];
        let dst = cpu.gpr[RDI];
        mem.read::<TRACED>(src, &mut buf[..w], trace.as_deref_mut())?;
        mem.write::<TRACED>(dst, &buf[..w], calls_len, trace)?;
        cpu.gpr[RSI] = src.wrapping_add(step);
        cpu.gpr[RDI] = dst.wrapping_add(step);
        return Ok(());
    }
    while cpu.gpr[RCX] != 0 {
        let src = cpu.gpr[RSI];
        let dst = cpu.gpr[RDI];
        mem.read::<TRACED>(src, &mut buf[..w], trace.as_deref_mut())?;
        mem.write::<TRACED>(dst, &buf[..w], calls_len, trace.as_deref_mut())?;
        cpu.gpr[RSI] = src.wrapping_add(step);
        cpu.gpr[RDI] = dst.wrapping_add(step);
        cpu.gpr[RCX] = cpu.gpr[RCX].wrapping_sub(1);
    }
    Ok(())
}
