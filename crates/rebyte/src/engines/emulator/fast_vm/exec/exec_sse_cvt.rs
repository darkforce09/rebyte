//! SSE/SSE2/SSE4.1 floating-point compares, rounding, dot product, conversions, and MXCSR ops.

use super::super::decode::ir::{FastInsn, Op, Operand};
use super::super::runtime::cpu::CpuState;
use super::super::runtime::memory::FastMemory;
use super::exec_int::{ExecError, op_width, read_int_op, write_int_op};
use super::exec_sse::{
    dst_xmm, lanes_f32, lanes_f64, pack_f32, pack_f64, read_f32_op, read_f64_op, read_xmm128,
    set_low_f32, set_low_f64,
};
use super::flags::{FLAG_CF, FLAG_PF, FLAG_ZF, sign_extend};
use crate::engines::emulator::core::run_state::TraceBuffer;

/// Exact Unicorn 2.1.5 / QEMU softfloat `pick_nan` for `f32`: QNaN beats SNaN; within the same
/// NaN class, larger significand wins (ties prefer positive sign); SNaN is silenced on return.
#[inline]
fn pick_nan_f32(a: f32, b: f32) -> f32 {
    let ab = a.to_bits();
    let bb = b.to_bits();
    let a_snan = (ab & 0x0040_0000) == 0;
    let b_snan = (bb & 0x0040_0000) == 0;
    let pick_a = if a_snan != b_snan {
        !a_snan
    } else {
        let af = ab & 0x007f_ffff;
        let bf = bb & 0x007f_ffff;
        af > bf || (af == bf && (ab >> 31) < (bb >> 31))
    };
    let chosen = if pick_a { ab } else { bb };
    f32::from_bits(chosen | 0x0040_0000)
}

/// Exact Unicorn 2.1.5 / QEMU softfloat `pick_nan` for `f64`.
#[inline]
fn pick_nan_f64(a: f64, b: f64) -> f64 {
    let ab = a.to_bits();
    let bb = b.to_bits();
    let a_snan = (ab & 0x0008_0000_0000_0000) == 0;
    let b_snan = (bb & 0x0008_0000_0000_0000) == 0;
    let pick_a = if a_snan != b_snan {
        !a_snan
    } else {
        let af = ab & 0x000f_ffff_ffff_ffff;
        let bf = bb & 0x000f_ffff_ffff_ffff;
        af > bf || (af == bf && (ab >> 63) < (bb >> 63))
    };
    let chosen = if pick_a { ab } else { bb };
    f64::from_bits(chosen | 0x0008_0000_0000_0000)
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn f32_x86_binop(
    a: f32,
    b: f32,
    f: impl FnOnce(f32, f32) -> f32,
) -> f32 {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => pick_nan_f32(a, b),
        (true, false) => f32::from_bits(a.to_bits() | 0x0040_0000),
        (false, true) => f32::from_bits(b.to_bits() | 0x0040_0000),
        (false, false) => {
            let r = f(a, b);
            if r.is_nan() {
                f32::from_bits(0xffc0_0000)
            } else {
                r
            }
        }
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn f32_x86_sqrt(b: f32) -> f32 {
    if b.is_nan() {
        f32::from_bits(b.to_bits() | 0x0040_0000)
    } else if b < 0.0 {
        f32::from_bits(0xffc0_0000)
    } else {
        b.sqrt()
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn f64_x86_binop(
    a: f64,
    b: f64,
    f: impl FnOnce(f64, f64) -> f64,
) -> f64 {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => pick_nan_f64(a, b),
        (true, false) => f64::from_bits(a.to_bits() | 0x0008_0000_0000_0000),
        (false, true) => f64::from_bits(b.to_bits() | 0x0008_0000_0000_0000),
        (false, false) => {
            let r = f(a, b);
            if r.is_nan() {
                f64::from_bits(0xfff8_0000_0000_0000)
            } else {
                r
            }
        }
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn f64_x86_sqrt(b: f64) -> f64 {
    if b.is_nan() {
        f64::from_bits(b.to_bits() | 0x0008_0000_0000_0000)
    } else if b < 0.0 {
        f64::from_bits(0xfff8_0000_0000_0000)
    } else {
        b.sqrt()
    }
}

#[inline]
fn cvt_f32_to_f64(v: f32) -> f64 {
    if v.is_nan() {
        let b = v.to_bits();
        f64::from_bits(
            (u64::from(b & 0x8000_0000) << 32)
                | 0x7ff8_0000_0000_0000
                | (u64::from(b & 0x003f_ffff) << 29),
        )
    } else {
        f64::from(v)
    }
}

#[inline]
fn cvt_f64_to_f32(v: f64) -> f32 {
    if v.is_nan() {
        let b = v.to_bits();
        f32::from_bits(
            ((b >> 32) as u32 & 0x8000_0000) | 0x7fc0_0000 | (((b >> 29) as u32) & 0x003f_ffff),
        )
    } else {
        v as f32
    }
}

#[inline]
fn round_f32_mode(x: f32, mode: u32) -> f32 {
    match mode & 3 {
        0 => x.round_ties_even(),
        1 => x.floor(),
        2 => x.ceil(),
        _ => x.trunc(),
    }
}

#[inline]
fn round_f64_mode(x: f64, mode: u32) -> f64 {
    match mode & 3 {
        0 => x.round_ties_even(),
        1 => x.floor(),
        2 => x.ceil(),
        _ => x.trunc(),
    }
}

#[inline]
fn cmp_f32_pred(a: f32, b: f32, pred: u8) -> bool {
    let unord = a.is_nan() || b.is_nan();
    match pred & 7 {
        0 => !unord && a == b,
        1 => !unord && a < b,
        2 => !unord && a <= b,
        3 => unord,
        4 => unord || a != b,
        5 => unord || a >= b,
        6 => unord || a > b,
        _ => !unord,
    }
}

#[inline]
fn cmp_f64_pred(a: f64, b: f64, pred: u8) -> bool {
    let unord = a.is_nan() || b.is_nan();
    match pred & 7 {
        0 => !unord && a == b,
        1 => !unord && a < b,
        2 => !unord && a <= b,
        3 => unord,
        4 => unord || a != b,
        5 => unord || a >= b,
        6 => unord || a > b,
        _ => !unord,
    }
}

#[inline]
fn f64_to_i32_x86(x: f64) -> i32 {
    if !x.is_finite() || !(-2147483648.0..2147483648.0).contains(&x) {
        i32::MIN
    } else {
        x as i32
    }
}

#[inline]
fn f64_to_i64_x86(x: f64) -> i64 {
    if !x.is_finite() || !(-9223372036854775808.0..9223372036854775808.0).contains(&x) {
        i64::MIN
    } else {
        x as i64
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn exec_sse_cmp_cvt<const TRACED: bool>(
    insn: &FastInsn,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    mut trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    let rm = (cpu.mxcsr >> 13) & 3;
    match insn.op {
        Op::Comiss | Op::Ucomiss => {
            let d = dst_xmm(insn.dst)?;
            let a = f32::from_bits(cpu.xmm[d] as u32);
            let b = read_f32_op::<TRACED>(cpu, mem, trace, insn.src)?;
            let bits = if a.is_nan() || b.is_nan() {
                FLAG_ZF | FLAG_PF | FLAG_CF
            } else if a == b {
                FLAG_ZF
            } else if a < b {
                FLAG_CF
            } else {
                0
            };
            cpu.flags.set_materialized(bits);
            Ok(())
        }
        Op::Comisd | Op::Ucomisd => {
            let d = dst_xmm(insn.dst)?;
            let a = f64::from_bits(cpu.xmm[d] as u64);
            let b = read_f64_op::<TRACED>(cpu, mem, trace, insn.src)?;
            let bits = if a.is_nan() || b.is_nan() {
                FLAG_ZF | FLAG_PF | FLAG_CF
            } else if a == b {
                FLAG_ZF
            } else if a < b {
                FLAG_CF
            } else {
                0
            };
            cpu.flags.set_materialized(bits);
            Ok(())
        }
        Op::Cmpss => {
            let d = dst_xmm(insn.dst)?;
            let a = f32::from_bits(cpu.xmm[d] as u32);
            let b = read_f32_op::<TRACED>(cpu, mem, trace, insn.src)?;
            let Operand::Imm(pred) = insn.src2 else {
                return Err(ExecError::Fallback("cmpss"));
            };
            let mask = if cmp_f32_pred(a, b, pred as u8) {
                u32::MAX
            } else {
                0
            };
            cpu.xmm[d] = (cpu.xmm[d] & !0xffff_ffffu128) | u128::from(mask);
            Ok(())
        }
        Op::Cmpsd => {
            let d = dst_xmm(insn.dst)?;
            let a = f64::from_bits(cpu.xmm[d] as u64);
            let b = read_f64_op::<TRACED>(cpu, mem, trace, insn.src)?;
            let Operand::Imm(pred) = insn.src2 else {
                return Err(ExecError::Fallback("cmpsd"));
            };
            let mask = if cmp_f64_pred(a, b, pred as u8) {
                u64::MAX
            } else {
                0
            };
            cpu.xmm[d] = (cpu.xmm[d] & !u128::from(u64::MAX)) | u128::from(mask);
            Ok(())
        }
        Op::Cmpps => {
            let d = dst_xmm(insn.dst)?;
            let a = lanes_f32(cpu.xmm[d]);
            let b = lanes_f32(read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?);
            let Operand::Imm(pred) = insn.src2 else {
                return Err(ExecError::Fallback("cmpps"));
            };
            let mut out = 0u128;
            for i in 0..4 {
                if cmp_f32_pred(a[i], b[i], pred as u8) {
                    out |= 0xffff_ffffu128 << (i * 32);
                }
            }
            cpu.xmm[d] = out;
            Ok(())
        }
        Op::Cmppd => {
            let d = dst_xmm(insn.dst)?;
            let a = lanes_f64(cpu.xmm[d]);
            let b = lanes_f64(read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?);
            let Operand::Imm(pred) = insn.src2 else {
                return Err(ExecError::Fallback("cmppd"));
            };
            let mut out = 0u128;
            for i in 0..2 {
                if cmp_f64_pred(a[i], b[i], pred as u8) {
                    out |= u128::from(u64::MAX) << (i * 64);
                }
            }
            cpu.xmm[d] = out;
            Ok(())
        }
        Op::Roundss | Op::Roundsd | Op::Roundps | Op::Roundpd => {
            let d = dst_xmm(insn.dst)?;
            let Operand::Imm(imm) = insn.src2 else {
                return Err(ExecError::Fallback("round imm"));
            };
            let mode = if (imm & 4) != 0 { rm } else { (imm & 3) as u32 };
            match insn.op {
                Op::Roundss => {
                    let v = read_f32_op::<TRACED>(cpu, mem, trace, insn.src)?;
                    set_low_f32(&mut cpu.xmm[d], round_f32_mode(v, mode));
                }
                Op::Roundsd => {
                    let v = read_f64_op::<TRACED>(cpu, mem, trace, insn.src)?;
                    set_low_f64(&mut cpu.xmm[d], round_f64_mode(v, mode));
                }
                Op::Roundps => {
                    let b = lanes_f32(read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?);
                    cpu.xmm[d] = pack_f32(std::array::from_fn(|i| round_f32_mode(b[i], mode)));
                }
                Op::Roundpd => {
                    let b = lanes_f64(read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?);
                    cpu.xmm[d] = pack_f64(std::array::from_fn(|i| round_f64_mode(b[i], mode)));
                }
                _ => unreachable!(),
            }
            Ok(())
        }
        Op::Dpps => {
            let d = dst_xmm(insn.dst)?;
            let a = lanes_f32(cpu.xmm[d]);
            let b = lanes_f32(read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?);
            let Operand::Imm(imm) = insn.src2 else {
                return Err(ExecError::Fallback("dpps"));
            };
            let mut sum = 0.0f32;
            for i in 0..4 {
                if (imm & (1 << (4 + i))) != 0 {
                    sum += a[i] * b[i];
                }
            }
            cpu.xmm[d] = pack_f32(std::array::from_fn(|i| {
                if (imm & (1 << i)) != 0 { sum } else { 0.0 }
            }));
            Ok(())
        }
        Op::Cvtsi2ss => {
            let d = dst_xmm(insn.dst)?;
            let (raw, w) = read_int_op::<TRACED>(cpu, mem, trace, insn.src)?;
            set_low_f32(&mut cpu.xmm[d], sign_extend(raw, w) as f32);
            Ok(())
        }
        Op::Cvtsi2sd => {
            let d = dst_xmm(insn.dst)?;
            let (raw, w) = read_int_op::<TRACED>(cpu, mem, trace, insn.src)?;
            set_low_f64(&mut cpu.xmm[d], sign_extend(raw, w) as f64);
            Ok(())
        }
        Op::Cvtss2si | Op::Cvttss2si => {
            let v = read_f32_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
            let f = if insn.op == Op::Cvttss2si {
                f64::from(v.trunc())
            } else {
                f64::from(round_f32_mode(v, rm))
            };
            let res = if op_width(insn.dst) == 8 {
                f64_to_i64_x86(f) as u64
            } else {
                f64_to_i32_x86(f) as u32 as u64
            };
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, res)
        }
        Op::Cvtsd2si | Op::Cvttsd2si => {
            let v = read_f64_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
            let f = if insn.op == Op::Cvttsd2si {
                v.trunc()
            } else {
                round_f64_mode(v, rm)
            };
            let res = if op_width(insn.dst) == 8 {
                f64_to_i64_x86(f) as u64
            } else {
                f64_to_i32_x86(f) as u32 as u64
            };
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, res)
        }
        Op::Cvtss2sd => {
            let d = dst_xmm(insn.dst)?;
            let v = read_f32_op::<TRACED>(cpu, mem, trace, insn.src)?;
            set_low_f64(&mut cpu.xmm[d], cvt_f32_to_f64(v));
            Ok(())
        }
        Op::Cvtsd2ss => {
            let d = dst_xmm(insn.dst)?;
            let v = read_f64_op::<TRACED>(cpu, mem, trace, insn.src)?;
            set_low_f32(&mut cpu.xmm[d], cvt_f64_to_f32(v));
            Ok(())
        }
        Op::Cvtdq2ps => {
            let d = dst_xmm(insn.dst)?;
            let s = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            cpu.xmm[d] = pack_f32(std::array::from_fn(|i| ((s >> (i * 32)) as i32) as f32));
            Ok(())
        }
        Op::Cvtps2dq | Op::Cvttps2dq => {
            let d = dst_xmm(insn.dst)?;
            let s = lanes_f32(read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?);
            let mut out = 0u128;
            for (i, v) in s.into_iter().enumerate() {
                let f = if insn.op == Op::Cvttps2dq {
                    f64::from(v.trunc())
                } else {
                    f64::from(round_f32_mode(v, rm))
                };
                out |= u128::from(f64_to_i32_x86(f) as u32) << (i * 32);
            }
            cpu.xmm[d] = out;
            Ok(())
        }
        Op::Cvtdq2pd | Op::Cvtps2pd => {
            let d = dst_xmm(insn.dst)?;
            let lo = match insn.src {
                Operand::Xmm(s) => cpu.xmm[s as usize] as u64,
                Operand::Mem { addr, .. } => {
                    let mut buf = [0u8; 8];
                    mem.read::<TRACED>(cpu.compute_addr(&addr), &mut buf, trace)?;
                    u64::from_le_bytes(buf)
                }
                _ => return Err(ExecError::Fallback("cvt*2pd")),
            };
            let out = if insn.op == Op::Cvtdq2pd {
                [f64::from(lo as i32), f64::from((lo >> 32) as i32)]
            } else {
                [
                    cvt_f32_to_f64(f32::from_bits(lo as u32)),
                    cvt_f32_to_f64(f32::from_bits((lo >> 32) as u32)),
                ]
            };
            cpu.xmm[d] = pack_f64(out);
            Ok(())
        }
        Op::Cvtpd2ps => {
            let d = dst_xmm(insn.dst)?;
            let s = lanes_f64(read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?);
            cpu.xmm[d] = u128::from(cvt_f64_to_f32(s[0]).to_bits())
                | (u128::from(cvt_f64_to_f32(s[1]).to_bits()) << 32);
            Ok(())
        }
        Op::Cvtpd2dq | Op::Cvttpd2dq => {
            let d = dst_xmm(insn.dst)?;
            let s = lanes_f64(read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?);
            let c = |v: f64| {
                let f = if insn.op == Op::Cvttpd2dq {
                    v.trunc()
                } else {
                    round_f64_mode(v, rm)
                };
                f64_to_i32_x86(f) as u32
            };
            cpu.xmm[d] = u128::from(c(s[0])) | (u128::from(c(s[1])) << 32);
            Ok(())
        }
        Op::Ldmxcsr => {
            let (v, _) = read_int_op::<TRACED>(cpu, mem, trace, insn.dst)?;
            cpu.mxcsr = (v as u32) & 0xffff;
            Ok(())
        }
        Op::Stmxcsr => {
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, u64::from(cpu.mxcsr))
        }
        _ => Err(ExecError::Fallback("unhandled sse fp op")),
    }
}
