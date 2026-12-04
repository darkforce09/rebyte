//! SSE/SSE2/SSE4.1 vector data movement, shuffle, bitwise, and floating-point arithmetic.

use super::super::decode::ir::{FastInsn, Op, Operand};
use super::super::runtime::cpu::CpuState;
use super::super::runtime::memory::FastMemory;
use super::exec_int::{ExecError, read_int_op, write_int_op};
use super::exec_sse_cvt::{
    exec_sse_cmp_cvt, f32_x86_binop, f32_x86_sqrt, f64_x86_binop, f64_x86_sqrt,
};
use crate::engines::emulator::core::run_state::TraceBuffer;

#[inline]
pub(in crate::engines::emulator::fast_vm) fn read_xmm128<const TRACED: bool>(
    cpu: &CpuState,
    mem: &mut FastMemory,
    trace: Option<&mut TraceBuffer>,
    op: Operand,
    _aligned: bool,
) -> Result<u128, ExecError> {
    match op {
        Operand::Xmm(r) => Ok(cpu.xmm[r as usize]),
        Operand::Mem { addr, .. } => {
            let ea = cpu.compute_addr(&addr);
            let mut buf = [0u8; 16];
            mem.read::<TRACED>(ea, &mut buf, trace)?;
            Ok(u128::from_le_bytes(buf))
        }
        _ => Err(ExecError::Fallback("bad xmm128 read")),
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn read_f32_op<const TRACED: bool>(
    cpu: &CpuState,
    mem: &mut FastMemory,
    trace: Option<&mut TraceBuffer>,
    op: Operand,
) -> Result<f32, ExecError> {
    match op {
        Operand::Xmm(r) => Ok(f32::from_bits(cpu.xmm[r as usize] as u32)),
        Operand::Mem { addr, .. } => {
            let mut buf = [0u8; 4];
            mem.read::<TRACED>(cpu.compute_addr(&addr), &mut buf, trace)?;
            Ok(f32::from_le_bytes(buf))
        }
        _ => Err(ExecError::Fallback("bad f32 read")),
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn read_f64_op<const TRACED: bool>(
    cpu: &CpuState,
    mem: &mut FastMemory,
    trace: Option<&mut TraceBuffer>,
    op: Operand,
) -> Result<f64, ExecError> {
    match op {
        Operand::Xmm(r) => Ok(f64::from_bits(cpu.xmm[r as usize] as u64)),
        Operand::Mem { addr, .. } => {
            let mut buf = [0u8; 8];
            mem.read::<TRACED>(cpu.compute_addr(&addr), &mut buf, trace)?;
            Ok(f64::from_le_bytes(buf))
        }
        _ => Err(ExecError::Fallback("bad f64 read")),
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn set_low_f32(reg: &mut u128, val: f32) {
    *reg = (*reg & !0xffff_ffffu128) | u128::from(val.to_bits());
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn set_low_f64(reg: &mut u128, val: f64) {
    *reg = (*reg & !u128::from(u64::MAX)) | u128::from(val.to_bits());
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn lanes_f32(v: u128) -> [f32; 4] {
    [
        f32::from_bits(v as u32),
        f32::from_bits((v >> 32) as u32),
        f32::from_bits((v >> 64) as u32),
        f32::from_bits((v >> 96) as u32),
    ]
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn pack_f32(l: [f32; 4]) -> u128 {
    u128::from(l[0].to_bits())
        | (u128::from(l[1].to_bits()) << 32)
        | (u128::from(l[2].to_bits()) << 64)
        | (u128::from(l[3].to_bits()) << 96)
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn lanes_f64(v: u128) -> [f64; 2] {
    [f64::from_bits(v as u64), f64::from_bits((v >> 64) as u64)]
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn pack_f64(l: [f64; 2]) -> u128 {
    u128::from(l[0].to_bits()) | (u128::from(l[1].to_bits()) << 64)
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn dst_xmm(op: Operand) -> Result<usize, ExecError> {
    match op {
        Operand::Xmm(r) => Ok(r as usize),
        _ => Err(ExecError::Fallback("expected xmm dst")),
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn exec_sse_fp<const TRACED: bool>(
    insn: &FastInsn,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    match insn.op {
        Op::Movss => match (insn.dst, insn.src) {
            (Operand::Xmm(d), Operand::Xmm(s)) => {
                let low = cpu.xmm[s as usize] as u32;
                cpu.xmm[d as usize] = (cpu.xmm[d as usize] & !0xffff_ffffu128) | u128::from(low);
                Ok(())
            }
            (Operand::Xmm(d), Operand::Mem { addr, .. }) => {
                let mut buf = [0u8; 4];
                mem.read::<TRACED>(cpu.compute_addr(&addr), &mut buf, trace)?;
                cpu.xmm[d as usize] = u128::from(u32::from_le_bytes(buf));
                Ok(())
            }
            (Operand::Mem { addr, .. }, Operand::Xmm(s)) => {
                let bytes = (cpu.xmm[s as usize] as u32).to_le_bytes();
                mem.write::<TRACED>(cpu.compute_addr(&addr), &bytes, calls_len, trace)?;
                Ok(())
            }
            _ => Err(ExecError::Fallback("movss")),
        },
        Op::Movsd => match (insn.dst, insn.src) {
            (Operand::Xmm(d), Operand::Xmm(s)) => {
                let low = cpu.xmm[s as usize] as u64;
                cpu.xmm[d as usize] =
                    (cpu.xmm[d as usize] & !u128::from(u64::MAX)) | u128::from(low);
                Ok(())
            }
            (Operand::Xmm(d), Operand::Mem { addr, .. }) => {
                let mut buf = [0u8; 8];
                mem.read::<TRACED>(cpu.compute_addr(&addr), &mut buf, trace)?;
                cpu.xmm[d as usize] = u128::from(u64::from_le_bytes(buf));
                Ok(())
            }
            (Operand::Mem { addr, .. }, Operand::Xmm(s)) => {
                let bytes = (cpu.xmm[s as usize] as u64).to_le_bytes();
                mem.write::<TRACED>(cpu.compute_addr(&addr), &bytes, calls_len, trace)?;
                Ok(())
            }
            _ => Err(ExecError::Fallback("movsd")),
        },
        Op::Movaps | Op::Movdqa | Op::Movups | Op::Movdqu => {
            let aligned = matches!(insn.op, Op::Movaps | Op::Movdqa);
            match (insn.dst, insn.src) {
                (Operand::Xmm(d), src) => {
                    cpu.xmm[d as usize] = read_xmm128::<TRACED>(cpu, mem, trace, src, aligned)?;
                    Ok(())
                }
                (Operand::Mem { addr, .. }, Operand::Xmm(s)) => {
                    let ea = cpu.compute_addr(&addr);
                    let bytes = cpu.xmm[s as usize].to_le_bytes();
                    mem.write::<TRACED>(ea, &bytes, calls_len, trace)?;
                    Ok(())
                }
                _ => Err(ExecError::Fallback("mov128")),
            }
        }
        Op::Movd => match (insn.dst, insn.src) {
            (Operand::Xmm(d), src) => {
                let (v, _) = read_int_op::<TRACED>(cpu, mem, trace, src)?;
                cpu.xmm[d as usize] = u128::from(v as u32);
                Ok(())
            }
            (dst, Operand::Xmm(s)) => write_int_op::<TRACED>(
                cpu,
                mem,
                calls_len,
                trace,
                dst,
                cpu.xmm[s as usize] as u32 as u64,
            ),
            _ => Err(ExecError::Fallback("movd")),
        },
        Op::Movq => match (insn.dst, insn.src) {
            (Operand::Xmm(d), Operand::Xmm(s)) => {
                cpu.xmm[d as usize] = u128::from(cpu.xmm[s as usize] as u64);
                Ok(())
            }
            (Operand::Xmm(d), src) => {
                let (v, _) = read_int_op::<TRACED>(cpu, mem, trace, src)?;
                cpu.xmm[d as usize] = u128::from(v);
                Ok(())
            }
            (dst, Operand::Xmm(s)) => {
                write_int_op::<TRACED>(cpu, mem, calls_len, trace, dst, cpu.xmm[s as usize] as u64)
            }
            _ => Err(ExecError::Fallback("movq")),
        },
        Op::Movlps | Op::Movhps => {
            let hi = insn.op == Op::Movhps;
            match (insn.dst, insn.src) {
                (Operand::Xmm(d), Operand::Mem { addr, .. }) => {
                    let mut buf = [0u8; 8];
                    mem.read::<TRACED>(cpu.compute_addr(&addr), &mut buf, trace)?;
                    let v = u64::from_le_bytes(buf);
                    if hi {
                        cpu.xmm[d as usize] =
                            (cpu.xmm[d as usize] & u128::from(u64::MAX)) | (u128::from(v) << 64);
                    } else {
                        cpu.xmm[d as usize] =
                            (cpu.xmm[d as usize] & !u128::from(u64::MAX)) | u128::from(v);
                    }
                    Ok(())
                }
                (Operand::Mem { addr, .. }, Operand::Xmm(s)) => {
                    let v = if hi {
                        (cpu.xmm[s as usize] >> 64) as u64
                    } else {
                        cpu.xmm[s as usize] as u64
                    };
                    mem.write::<TRACED>(
                        cpu.compute_addr(&addr),
                        &v.to_le_bytes(),
                        calls_len,
                        trace,
                    )?;
                    Ok(())
                }
                _ => Err(ExecError::Fallback("movlps/hps")),
            }
        }
        Op::Movlhps => {
            let d = dst_xmm(insn.dst)?;
            let Operand::Xmm(s) = insn.src else {
                return Err(ExecError::Fallback("movlhps"));
            };
            cpu.xmm[d] = (cpu.xmm[d] & u128::from(u64::MAX))
                | ((cpu.xmm[s as usize] & u128::from(u64::MAX)) << 64);
            Ok(())
        }
        Op::Movhlps => {
            let d = dst_xmm(insn.dst)?;
            let Operand::Xmm(s) = insn.src else {
                return Err(ExecError::Fallback("movhlps"));
            };
            cpu.xmm[d] = (cpu.xmm[d] & !u128::from(u64::MAX)) | (cpu.xmm[s as usize] >> 64);
            Ok(())
        }
        Op::Shufps => {
            let d = dst_xmm(insn.dst)?;
            let s = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let Operand::Imm(imm) = insn.src2 else {
                return Err(ExecError::Fallback("shufps"));
            };
            let dl = lanes_f32(cpu.xmm[d]);
            let sl = lanes_f32(s);
            let i = imm as usize;
            cpu.xmm[d] = pack_f32([
                dl[i & 3],
                dl[(i >> 2) & 3],
                sl[(i >> 4) & 3],
                sl[(i >> 6) & 3],
            ]);
            Ok(())
        }
        Op::Shufpd => {
            let d = dst_xmm(insn.dst)?;
            let s = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let Operand::Imm(imm) = insn.src2 else {
                return Err(ExecError::Fallback("shufpd"));
            };
            let dl = lanes_f64(cpu.xmm[d]);
            let sl = lanes_f64(s);
            let i = imm as usize;
            cpu.xmm[d] = pack_f64([dl[i & 1], sl[(i >> 1) & 1]]);
            Ok(())
        }
        Op::Unpcklps | Op::Unpckhps => {
            let d = dst_xmm(insn.dst)?;
            let s = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let dl = lanes_f32(cpu.xmm[d]);
            let sl = lanes_f32(s);
            cpu.xmm[d] = if insn.op == Op::Unpcklps {
                pack_f32([dl[0], sl[0], dl[1], sl[1]])
            } else {
                pack_f32([dl[2], sl[2], dl[3], sl[3]])
            };
            Ok(())
        }
        Op::Unpcklpd | Op::Unpckhpd => {
            let d = dst_xmm(insn.dst)?;
            let s = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let dl = lanes_f64(cpu.xmm[d]);
            let sl = lanes_f64(s);
            cpu.xmm[d] = if insn.op == Op::Unpcklpd {
                pack_f64([dl[0], sl[0]])
            } else {
                pack_f64([dl[1], sl[1]])
            };
            Ok(())
        }
        Op::Movmskps => {
            let Operand::Xmm(s) = insn.src else {
                return Err(ExecError::Fallback("movmskps"));
            };
            let v = cpu.xmm[s as usize];
            let mut m = 0u64;
            for i in 0..4 {
                if ((v >> (i * 32 + 31)) & 1) != 0 {
                    m |= 1 << i;
                }
            }
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, m)
        }
        Op::Movmskpd => {
            let Operand::Xmm(s) = insn.src else {
                return Err(ExecError::Fallback("movmskpd"));
            };
            let v = cpu.xmm[s as usize];
            let m = (((v >> 63) & 1) | (((v >> 127) & 1) << 1)) as u64;
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, m)
        }
        Op::Insertps => {
            let d = dst_xmm(insn.dst)?;
            let Operand::Imm(imm) = insn.src2 else {
                return Err(ExecError::Fallback("insertps"));
            };
            let src_lane = match insn.src {
                Operand::Xmm(s) => lanes_f32(cpu.xmm[s as usize])[((imm >> 6) & 3) as usize],
                Operand::Mem { addr, .. } => {
                    let mut buf = [0u8; 4];
                    mem.read::<TRACED>(cpu.compute_addr(&addr), &mut buf, trace)?;
                    f32::from_le_bytes(buf)
                }
                _ => return Err(ExecError::Fallback("insertps src")),
            };
            let mut dl = lanes_f32(cpu.xmm[d]);
            dl[((imm >> 4) & 3) as usize] = src_lane;
            for (i, lane) in dl.iter_mut().enumerate() {
                if (imm & (1 << i)) != 0 {
                    *lane = 0.0;
                }
            }
            cpu.xmm[d] = pack_f32(dl);
            Ok(())
        }
        Op::Extractps => {
            let Operand::Xmm(s) = insn.src else {
                return Err(ExecError::Fallback("extractps"));
            };
            let Operand::Imm(imm) = insn.src2 else {
                return Err(ExecError::Fallback("extractps imm"));
            };
            let bits = (cpu.xmm[s as usize] >> (((imm & 3) * 32) as u32)) as u32;
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, u64::from(bits))
        }
        Op::Andps | Op::Andnps | Op::Orps | Op::Xorps => {
            let d = dst_xmm(insn.dst)?;
            let s = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            cpu.xmm[d] = match insn.op {
                Op::Andps => cpu.xmm[d] & s,
                Op::Andnps => (!cpu.xmm[d]) & s,
                Op::Orps => cpu.xmm[d] | s,
                Op::Xorps => cpu.xmm[d] ^ s,
                _ => unreachable!(),
            };
            Ok(())
        }
        Op::Addss | Op::Subss | Op::Mulss | Op::Divss | Op::Sqrtss | Op::Minss | Op::Maxss => {
            let d = dst_xmm(insn.dst)?;
            let a = f32::from_bits(cpu.xmm[d] as u32);
            let b = read_f32_op::<TRACED>(cpu, mem, trace, insn.src)?;
            let res = match insn.op {
                Op::Addss => f32_x86_binop(a, b, |x, y| x + y),
                Op::Subss => f32_x86_binop(a, b, |x, y| x - y),
                Op::Mulss => f32_x86_binop(a, b, |x, y| x * y),
                Op::Divss => f32_x86_binop(a, b, |x, y| x / y),
                Op::Sqrtss => f32_x86_sqrt(b),
                Op::Minss => {
                    if a < b {
                        a
                    } else {
                        b
                    }
                }
                Op::Maxss => {
                    if a > b {
                        a
                    } else {
                        b
                    }
                }
                _ => unreachable!(),
            };
            set_low_f32(&mut cpu.xmm[d], res);
            Ok(())
        }
        Op::Addsd | Op::Subsd | Op::Mulsd | Op::Divsd | Op::Sqrtsd | Op::Minsd | Op::Maxsd => {
            let d = dst_xmm(insn.dst)?;
            let a = f64::from_bits(cpu.xmm[d] as u64);
            let b = read_f64_op::<TRACED>(cpu, mem, trace, insn.src)?;
            let res = match insn.op {
                Op::Addsd => f64_x86_binop(a, b, |x, y| x + y),
                Op::Subsd => f64_x86_binop(a, b, |x, y| x - y),
                Op::Mulsd => f64_x86_binop(a, b, |x, y| x * y),
                Op::Divsd => f64_x86_binop(a, b, |x, y| x / y),
                Op::Sqrtsd => f64_x86_sqrt(b),
                Op::Minsd => {
                    if a < b {
                        a
                    } else {
                        b
                    }
                }
                Op::Maxsd => {
                    if a > b {
                        a
                    } else {
                        b
                    }
                }
                _ => unreachable!(),
            };
            set_low_f64(&mut cpu.xmm[d], res);
            Ok(())
        }
        Op::Addps | Op::Subps | Op::Mulps | Op::Divps | Op::Sqrtps | Op::Minps | Op::Maxps => {
            let d = dst_xmm(insn.dst)?;
            let a = lanes_f32(cpu.xmm[d]);
            let b = lanes_f32(read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?);
            cpu.xmm[d] = pack_f32(std::array::from_fn(|i| match insn.op {
                Op::Addps => f32_x86_binop(a[i], b[i], |x, y| x + y),
                Op::Subps => f32_x86_binop(a[i], b[i], |x, y| x - y),
                Op::Mulps => f32_x86_binop(a[i], b[i], |x, y| x * y),
                Op::Divps => f32_x86_binop(a[i], b[i], |x, y| x / y),
                Op::Sqrtps => f32_x86_sqrt(b[i]),
                Op::Minps => {
                    if a[i] < b[i] {
                        a[i]
                    } else {
                        b[i]
                    }
                }
                Op::Maxps => {
                    if a[i] > b[i] {
                        a[i]
                    } else {
                        b[i]
                    }
                }
                _ => unreachable!(),
            }));
            Ok(())
        }
        Op::Addpd | Op::Subpd | Op::Mulpd | Op::Divpd | Op::Sqrtpd | Op::Minpd | Op::Maxpd => {
            let d = dst_xmm(insn.dst)?;
            let a = lanes_f64(cpu.xmm[d]);
            let b = lanes_f64(read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?);
            cpu.xmm[d] = pack_f64(std::array::from_fn(|i| match insn.op {
                Op::Addpd => f64_x86_binop(a[i], b[i], |x, y| x + y),
                Op::Subpd => f64_x86_binop(a[i], b[i], |x, y| x - y),
                Op::Mulpd => f64_x86_binop(a[i], b[i], |x, y| x * y),
                Op::Divpd => f64_x86_binop(a[i], b[i], |x, y| x / y),
                Op::Sqrtpd => f64_x86_sqrt(b[i]),
                Op::Minpd => {
                    if a[i] < b[i] {
                        a[i]
                    } else {
                        b[i]
                    }
                }
                Op::Maxpd => {
                    if a[i] > b[i] {
                        a[i]
                    } else {
                        b[i]
                    }
                }
                _ => unreachable!(),
            }));
            Ok(())
        }
        _ => exec_sse_cmp_cvt::<TRACED>(insn, cpu, mem, calls_len, trace),
    }
}
