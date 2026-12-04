//! Shift, rotate, double-shift, multiply, and divide execution for `FastVM`.

use super::super::decode::ir::{FastInsn, Op};
use super::super::runtime::cpu::{CpuState, RAX, RDX};
use super::super::runtime::memory::FastMemory;
use super::exec_int::{ExecError, op_width, read_int_op, write_int_op};
use super::flags::{LazyOp, sign_bit, sign_extend, width_mask};
use crate::engines::emulator::core::run_state::TraceBuffer;

#[inline]
pub(in crate::engines::emulator::fast_vm) fn exec_shift_rot<const TRACED: bool>(
    insn: &FastInsn,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    mut trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    let (dst, w) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.dst)?;
    let (raw_cnt, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
    let count = (raw_cnt as u32) & if w == 8 { 63 } else { 31 };
    if count == 0 {
        return Ok(());
    }
    let bits = u32::from(w) * 8;
    let mask = width_mask(w);
    let d = dst & mask;
    let res = match insn.op {
        Op::Shl => {
            let r = if count >= bits {
                0
            } else {
                (d << count) & mask
            };
            cpu.flags.set_shift(LazyOp::Shl, w, d, u64::from(count), r);
            r
        }
        Op::Shr => {
            let r = if count >= bits { 0 } else { d >> count };
            cpu.flags.set_shift(LazyOp::Shr, w, d, u64::from(count), r);
            r
        }
        Op::Sar => {
            let signed = sign_extend(d, w);
            let r = if count >= bits {
                if signed < 0 { mask } else { 0 }
            } else {
                ((signed >> count) as u64) & mask
            };
            cpu.flags.set_shift(LazyOp::Sar, w, d, u64::from(count), r);
            r
        }
        Op::Rol => {
            let rot = count & (bits - 1);
            let r = if rot == 0 {
                d
            } else {
                ((d << rot) | (d >> (bits - rot))) & mask
            };
            let cf = (r & 1) != 0;
            let of = ((r & sign_bit(w)) != 0) ^ cf;
            cpu.flags.set_cf_of_only(cf, of);
            r
        }
        Op::Ror => {
            let rot = count & (bits - 1);
            let r = if rot == 0 {
                d
            } else {
                ((d >> rot) | (d << (bits - rot))) & mask
            };
            let cf = (r & sign_bit(w)) != 0;
            let second_msb = ((r >> (bits - 2)) & 1) != 0;
            cpu.flags.set_cf_of_only(cf, cf ^ second_msb);
            r
        }
        _ => unreachable!(),
    };
    write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, res)
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn exec_double_shift<const TRACED: bool>(
    insn: &FastInsn,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    mut trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    let (dst, w) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.dst)?;
    let (src, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
    let (raw_cnt, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src2)?;
    let count = (raw_cnt as u32) & if w == 8 { 63 } else { 31 };
    if count == 0 {
        return Ok(());
    }
    let bits = u32::from(w) * 8;
    if count >= bits {
        return Err(ExecError::Fallback("16-bit shld/shrd count >= 16"));
    }
    let mask = width_mask(w);
    let d = dst & mask;
    let s = src & mask;
    let (res, cf) = if insn.op == Op::Shld {
        let r = ((d << count) | (s >> (bits - count))) & mask;
        let cf = ((d >> (bits - count)) & 1) != 0;
        (r, cf)
    } else {
        let r = ((d >> count) | (s << (bits - count))) & mask;
        let cf = ((d >> (count - 1)) & 1) != 0;
        (r, cf)
    };
    let of = ((res ^ d) & sign_bit(w)) != 0;
    cpu.flags.set_szp_cf_of(w, res, cf, of);
    write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, res)
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn exec_mul<const TRACED: bool>(
    insn: &FastInsn,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    mut trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    match insn.op {
        Op::Mul1 => {
            let (s, w) = read_int_op::<TRACED>(cpu, mem, trace, insn.dst)?;
            let a = cpu.read_gpr(RAX as u8, w);
            let full = u128::from(a) * u128::from(s & width_mask(w));
            let ovf = match w {
                1 => {
                    cpu.write_gpr(RAX as u8, 2, full as u64);
                    (full >> 8) != 0
                }
                2 => {
                    cpu.write_gpr(RAX as u8, 2, full as u64);
                    cpu.write_gpr(RDX as u8, 2, (full >> 16) as u64);
                    (full >> 16) != 0
                }
                4 => {
                    cpu.write_gpr(RAX as u8, 4, full as u64);
                    cpu.write_gpr(RDX as u8, 4, (full >> 32) as u64);
                    (full >> 32) != 0
                }
                _ => {
                    cpu.gpr[RAX] = full as u64;
                    cpu.gpr[RDX] = (full >> 64) as u64;
                    (full >> 64) != 0
                }
            };
            cpu.flags.set_cf_of_only(ovf, ovf);
            Ok(())
        }
        Op::Imul1 => {
            let (s, w) = read_int_op::<TRACED>(cpu, mem, trace, insn.dst)?;
            let a = sign_extend(cpu.read_gpr(RAX as u8, w), w);
            let b = sign_extend(s, w);
            let full = i128::from(a) * i128::from(b);
            let ovf = match w {
                1 => {
                    cpu.write_gpr(RAX as u8, 2, full as u64);
                    full != i128::from(full as i8)
                }
                2 => {
                    cpu.write_gpr(RAX as u8, 2, full as u64);
                    cpu.write_gpr(RDX as u8, 2, (full >> 16) as u64);
                    full != i128::from(full as i16)
                }
                4 => {
                    cpu.write_gpr(RAX as u8, 4, full as u64);
                    cpu.write_gpr(RDX as u8, 4, (full >> 32) as u64);
                    full != i128::from(full as i32)
                }
                _ => {
                    cpu.gpr[RAX] = full as u64;
                    cpu.gpr[RDX] = (full >> 64) as u64;
                    full != i128::from(full as i64)
                }
            };
            cpu.flags.set_cf_of_only(ovf, ovf);
            Ok(())
        }
        Op::Imul2 | Op::Imul3 => {
            let w = op_width(insn.dst);
            let (a_raw, b_raw) = if insn.op == Op::Imul2 {
                let (d, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.dst)?;
                let (s, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
                (d, s)
            } else {
                let (s, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
                let (s2, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src2)?;
                (s, s2)
            };
            let full = i128::from(sign_extend(a_raw, w)) * i128::from(sign_extend(b_raw, w));
            let res = (full as u64) & width_mask(w);
            let ovf = full != i128::from(sign_extend(res, w));
            cpu.flags.set_cf_of_only(ovf, ovf);
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, res)
        }
        _ => unreachable!(),
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn exec_div<const TRACED: bool>(
    insn: &FastInsn,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    let (raw_div, w) = read_int_op::<TRACED>(cpu, mem, trace, insn.dst)?;
    let d_u = raw_div & width_mask(w);
    if d_u == 0 {
        return Err(ExecError::Exception);
    }
    if insn.op == Op::Div {
        let d = u128::from(d_u);
        match w {
            1 => {
                let num = u128::from(cpu.read_gpr(RAX as u8, 2));
                let (q, r) = (num / d, num % d);
                if q > u128::from(u8::MAX) {
                    return Err(ExecError::Exception);
                }
                cpu.write_gpr(RAX as u8, 2, (q as u64) | ((r as u64) << 8));
            }
            2 => {
                let num = (u128::from(cpu.read_gpr(RDX as u8, 2)) << 16)
                    | u128::from(cpu.read_gpr(RAX as u8, 2));
                let (q, r) = (num / d, num % d);
                if q > u128::from(u16::MAX) {
                    return Err(ExecError::Exception);
                }
                cpu.write_gpr(RAX as u8, 2, q as u64);
                cpu.write_gpr(RDX as u8, 2, r as u64);
            }
            4 => {
                let num = (u128::from(cpu.read_gpr(RDX as u8, 4)) << 32)
                    | u128::from(cpu.read_gpr(RAX as u8, 4));
                let (q, r) = (num / d, num % d);
                if q > u128::from(u32::MAX) {
                    return Err(ExecError::Exception);
                }
                cpu.write_gpr(RAX as u8, 4, q as u64);
                cpu.write_gpr(RDX as u8, 4, r as u64);
            }
            _ => {
                let num = (u128::from(cpu.gpr[RDX]) << 64) | u128::from(cpu.gpr[RAX]);
                let (q, r) = (num / d, num % d);
                if q > u128::from(u64::MAX) {
                    return Err(ExecError::Exception);
                }
                cpu.gpr[RAX] = q as u64;
                cpu.gpr[RDX] = r as u64;
            }
        }
    } else {
        let d = i128::from(sign_extend(d_u, w));
        match w {
            1 => {
                let num = i128::from(cpu.read_gpr(RAX as u8, 2) as i16);
                let (q, r) = (num / d, num % d);
                if q < i128::from(i8::MIN) || q > i128::from(i8::MAX) {
                    return Err(ExecError::Exception);
                }
                cpu.write_gpr(RAX as u8, 2, u64::from(q as u8) | (u64::from(r as u8) << 8));
            }
            2 => {
                let raw = ((cpu.read_gpr(RDX as u8, 2) as u32) << 16)
                    | (cpu.read_gpr(RAX as u8, 2) as u32);
                let num = i128::from(raw as i32);
                let (q, r) = (num / d, num % d);
                if q < i128::from(i16::MIN) || q > i128::from(i16::MAX) {
                    return Err(ExecError::Exception);
                }
                cpu.write_gpr(RAX as u8, 2, q as u16 as u64);
                cpu.write_gpr(RDX as u8, 2, r as u16 as u64);
            }
            4 => {
                let raw = (cpu.read_gpr(RDX as u8, 4) << 32) | cpu.read_gpr(RAX as u8, 4);
                let num = i128::from(raw as i64);
                let (q, r) = (num / d, num % d);
                if q < i128::from(i32::MIN) || q > i128::from(i32::MAX) {
                    return Err(ExecError::Exception);
                }
                cpu.write_gpr(RAX as u8, 4, q as u32 as u64);
                cpu.write_gpr(RDX as u8, 4, r as u32 as u64);
            }
            _ => {
                let num = ((cpu.gpr[RDX] as i128) << 64) | i128::from(cpu.gpr[RAX]);
                if num == i128::MIN && d == -1 {
                    return Err(ExecError::Exception);
                }
                let (q, r) = (num / d, num % d);
                if q < i128::from(i64::MIN) || q > i128::from(i64::MAX) {
                    return Err(ExecError::Exception);
                }
                cpu.gpr[RAX] = q as u64;
                cpu.gpr[RDX] = r as u64;
            }
        }
    }
    Ok(())
}
