//! SSE2/SSSE3/SSE4.1 packed integer arithmetic, shuffle, unpack, pack, and insert/extract ops.

use super::super::decode::ir::{FastInsn, Op, Operand};
use super::super::runtime::cpu::CpuState;
use super::super::runtime::memory::FastMemory;
use super::exec_int::{ExecError, read_int_op, write_int_op};
use super::exec_sse::read_xmm128;
use super::flags::{FLAG_CF, FLAG_ZF};
use crate::engines::emulator::core::run_state::TraceBuffer;

#[inline]
fn map_u8(a: u128, b: u128, f: impl Fn(u8, u8) -> u8) -> u128 {
    let ab = a.to_le_bytes();
    let bb = b.to_le_bytes();
    u128::from_le_bytes(std::array::from_fn(|i| f(ab[i], bb[i])))
}

#[inline]
fn map_u16(a: u128, b: u128, f: impl Fn(u16, u16) -> u16) -> u128 {
    let mut out = 0u128;
    for i in 0..8 {
        let s = i * 16;
        out |= u128::from(f((a >> s) as u16, (b >> s) as u16)) << s;
    }
    out
}

#[inline]
fn map_u32(a: u128, b: u128, f: impl Fn(u32, u32) -> u32) -> u128 {
    let mut out = 0u128;
    for i in 0..4 {
        let s = i * 32;
        out |= u128::from(f((a >> s) as u32, (b >> s) as u32)) << s;
    }
    out
}

#[inline]
fn map_u64(a: u128, b: u128, f: impl Fn(u64, u64) -> u64) -> u128 {
    u128::from(f(a as u64, b as u64)) | (u128::from(f((a >> 64) as u64, (b >> 64) as u64)) << 64)
}

#[inline]
fn read_shift_count<const TRACED: bool>(
    cpu: &CpuState,
    mem: &mut FastMemory,
    trace: Option<&mut TraceBuffer>,
    op: Operand,
) -> Result<u64, ExecError> {
    match op {
        Operand::Imm(v) => Ok(v),
        Operand::Xmm(r) => Ok(cpu.xmm[r as usize] as u64),
        Operand::Mem { .. } => Ok(read_xmm128::<TRACED>(cpu, mem, trace, op, true)? as u64),
        _ => Err(ExecError::Fallback("bad sse shift count")),
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn exec_sse_int<const TRACED: bool>(
    insn: &FastInsn,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    match insn.op {
        Op::Pmovmskb => {
            let Operand::Xmm(s) = insn.src else {
                return Err(ExecError::Fallback("pmovmskb"));
            };
            let bytes = cpu.xmm[s as usize].to_le_bytes();
            let mut m = 0u64;
            for (i, b) in bytes.into_iter().enumerate() {
                if (b & 0x80) != 0 {
                    m |= 1 << i;
                }
            }
            return write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, m);
        }
        Op::Pextr => {
            let Operand::Xmm(s) = insn.src else {
                return Err(ExecError::Fallback("pextr"));
            };
            let Operand::Imm(imm) = insn.src2 else {
                return Err(ExecError::Fallback("pextr imm"));
            };
            let w = usize::from(insn.aux);
            let lane = (imm as usize) & ((16 / w) - 1);
            let bytes = cpu.xmm[s as usize].to_le_bytes();
            let mut tmp = [0u8; 8];
            tmp[..w].copy_from_slice(&bytes[lane * w..(lane + 1) * w]);
            let val = u64::from_le_bytes(tmp);
            return write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, val);
        }
        Op::Pinsr => {
            let Operand::Xmm(d) = insn.dst else {
                return Err(ExecError::Fallback("pinsr"));
            };
            let Operand::Imm(imm) = insn.src2 else {
                return Err(ExecError::Fallback("pinsr imm"));
            };
            let w = usize::from(insn.aux);
            let lane = (imm as usize) & ((16 / w) - 1);
            let (raw, _) = read_int_op::<TRACED>(cpu, mem, trace, insn.src)?;
            let mut bytes = cpu.xmm[d as usize].to_le_bytes();
            bytes[lane * w..(lane + 1) * w].copy_from_slice(&raw.to_le_bytes()[..w]);
            cpu.xmm[d as usize] = u128::from_le_bytes(bytes);
            return Ok(());
        }
        Op::Ptest => {
            let Operand::Xmm(d) = insn.dst else {
                return Err(ExecError::Fallback("ptest"));
            };
            let s = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let a = cpu.xmm[d as usize];
            let mut bits = 0u64;
            if (a & s) == 0 {
                bits |= FLAG_ZF;
            }
            if ((!a) & s) == 0 {
                bits |= FLAG_CF;
            }
            cpu.flags.set_materialized(bits);
            return Ok(());
        }
        _ => {}
    }

    let Operand::Xmm(d_reg) = insn.dst else {
        return Err(ExecError::Fallback("sse int dst"));
    };
    let d = d_reg as usize;
    let a = cpu.xmm[d];

    match insn.op {
        Op::Pshufd => {
            let b = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let Operand::Imm(imm) = insn.src2 else {
                return Err(ExecError::Fallback("pshufd"));
            };
            let mut out = 0u128;
            for i in 0..4 {
                let idx = ((imm >> (i * 2)) & 3) as usize;
                out |= u128::from((b >> (idx * 32)) as u32) << (i * 32);
            }
            cpu.xmm[d] = out;
        }
        Op::Pshuflw | Op::Pshufhw => {
            let b = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let Operand::Imm(imm) = insn.src2 else {
                return Err(ExecError::Fallback("pshuflw/hw"));
            };
            let (base_shift, mut out) = if insn.op == Op::Pshuflw {
                (0usize, b & !u128::from(u64::MAX))
            } else {
                (64usize, b & u128::from(u64::MAX))
            };
            for i in 0..4 {
                let idx = ((imm >> (i * 2)) & 3) as usize;
                let w = (b >> (base_shift + idx * 16)) as u16;
                out |= u128::from(w) << (base_shift + i * 16);
            }
            cpu.xmm[d] = out;
        }
        Op::Pshufb => {
            let b = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let ab = a.to_le_bytes();
            let bb = b.to_le_bytes();
            cpu.xmm[d] = u128::from_le_bytes(std::array::from_fn(|i| {
                if (bb[i] & 0x80) != 0 {
                    0
                } else {
                    ab[(bb[i] & 0x0f) as usize]
                }
            }));
        }
        Op::Punpcklbw | Op::Punpckhbw => {
            let b = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let ab = a.to_le_bytes();
            let bb = b.to_le_bytes();
            let off = if insn.op == Op::Punpckhbw { 8 } else { 0 };
            cpu.xmm[d] = u128::from_le_bytes(std::array::from_fn(|i| {
                if i & 1 == 0 {
                    ab[off + (i >> 1)]
                } else {
                    bb[off + (i >> 1)]
                }
            }));
        }
        Op::Punpcklwd | Op::Punpckhwd => {
            let b = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let off = if insn.op == Op::Punpckhwd { 4 } else { 0 };
            let mut out = 0u128;
            for i in 0..4 {
                out |= u128::from((a >> ((off + i) * 16)) as u16) << (i * 32);
                out |= u128::from((b >> ((off + i) * 16)) as u16) << (i * 32 + 16);
            }
            cpu.xmm[d] = out;
        }
        Op::Punpckldq | Op::Punpckhdq => {
            let b = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let off = if insn.op == Op::Punpckhdq { 2 } else { 0 };
            let mut out = 0u128;
            for i in 0..2 {
                out |= u128::from((a >> ((off + i) * 32)) as u32) << (i * 64);
                out |= u128::from((b >> ((off + i) * 32)) as u32) << (i * 64 + 32);
            }
            cpu.xmm[d] = out;
        }
        Op::Punpcklqdq | Op::Punpckhqdq => {
            let b = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let sh = if insn.op == Op::Punpckhqdq { 64 } else { 0 };
            cpu.xmm[d] = u128::from((a >> sh) as u64) | (u128::from((b >> sh) as u64) << 64);
        }
        Op::Pmovzx | Op::Pmovsx => {
            let src_w = usize::from(insn.aux >> 4);
            let dst_w = usize::from(insn.aux & 0x0f);
            let lanes = 16 / dst_w;
            let need = lanes * src_w;
            let mut src_bytes = [0u8; 16];
            match insn.src {
                Operand::Xmm(s) => src_bytes = cpu.xmm[s as usize].to_le_bytes(),
                Operand::Mem { addr, .. } => {
                    mem.read::<TRACED>(cpu.compute_addr(&addr), &mut src_bytes[..need], trace)?;
                }
                _ => return Err(ExecError::Fallback("pmovzx/sx")),
            }
            let signed = insn.op == Op::Pmovsx;
            let mut out = [0u8; 16];
            for i in 0..lanes {
                let v: i64 = match (src_w, signed) {
                    (1, false) => i64::from(src_bytes[i]),
                    (1, true) => i64::from(src_bytes[i] as i8),
                    (2, false) => {
                        i64::from(u16::from_le_bytes([src_bytes[i * 2], src_bytes[i * 2 + 1]]))
                    }
                    (2, true) => {
                        i64::from(i16::from_le_bytes([src_bytes[i * 2], src_bytes[i * 2 + 1]]))
                    }
                    (4, false) => i64::from(u32::from_le_bytes([
                        src_bytes[i * 4],
                        src_bytes[i * 4 + 1],
                        src_bytes[i * 4 + 2],
                        src_bytes[i * 4 + 3],
                    ])),
                    _ => i64::from(i32::from_le_bytes([
                        src_bytes[i * 4],
                        src_bytes[i * 4 + 1],
                        src_bytes[i * 4 + 2],
                        src_bytes[i * 4 + 3],
                    ])),
                };
                out[i * dst_w..(i + 1) * dst_w].copy_from_slice(&v.to_le_bytes()[..dst_w]);
            }
            cpu.xmm[d] = u128::from_le_bytes(out);
        }
        Op::Packsswb | Op::Packuswb => {
            let b = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let unsigned = insn.op == Op::Packuswb;
            let mut out = [0u8; 16];
            for (i, dst) in out.iter_mut().enumerate() {
                let v = if i < 8 {
                    (a >> (i * 16)) as i16
                } else {
                    (b >> ((i - 8) * 16)) as i16
                };
                *dst = if unsigned {
                    v.clamp(0, 255) as u8
                } else {
                    v.clamp(-128, 127) as i8 as u8
                };
            }
            cpu.xmm[d] = u128::from_le_bytes(out);
        }
        Op::Packssdw | Op::Packusdw => {
            let b = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let unsigned = insn.op == Op::Packusdw;
            let mut out = 0u128;
            for i in 0..8 {
                let v = if i < 4 {
                    (a >> (i * 32)) as i32
                } else {
                    (b >> ((i - 4) * 32)) as i32
                };
                let elem: u16 = if unsigned {
                    v.clamp(0, 65535) as u16
                } else {
                    v.clamp(-32768, 32767) as i16 as u16
                };
                out |= u128::from(elem) << (i * 16);
            }
            cpu.xmm[d] = out;
        }
        Op::Palignr => {
            let b = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            let Operand::Imm(imm) = insn.src2 else {
                return Err(ExecError::Fallback("palignr"));
            };
            let mut concat = [0u8; 32];
            concat[..16].copy_from_slice(&b.to_le_bytes());
            concat[16..].copy_from_slice(&a.to_le_bytes());
            let sh = imm as usize;
            let out = std::array::from_fn(|i| concat.get(sh + i).copied().unwrap_or(0));
            cpu.xmm[d] = u128::from_le_bytes(out);
        }
        Op::Pslldq => {
            let Operand::Imm(imm) = insn.src else {
                return Err(ExecError::Fallback("pslldq"));
            };
            cpu.xmm[d] = if imm >= 16 {
                0
            } else {
                a << ((imm as u32) * 8)
            };
        }
        Op::Psrldq => {
            let Operand::Imm(imm) = insn.src else {
                return Err(ExecError::Fallback("psrldq"));
            };
            cpu.xmm[d] = if imm >= 16 {
                0
            } else {
                a >> ((imm as u32) * 8)
            };
        }
        Op::Psllw | Op::Psrlw | Op::Psraw => {
            let cnt = read_shift_count::<TRACED>(cpu, mem, trace, insn.src)?;
            cpu.xmm[d] = map_u16(a, 0, |x, _| match insn.op {
                Op::Psllw => {
                    if cnt >= 16 {
                        0
                    } else {
                        x << cnt
                    }
                }
                Op::Psrlw => {
                    if cnt >= 16 {
                        0
                    } else {
                        x >> cnt
                    }
                }
                Op::Psraw => ((x as i16) >> cnt.min(15)) as u16,
                _ => unreachable!(),
            });
        }
        Op::Pslld | Op::Psrld | Op::Psrad => {
            let cnt = read_shift_count::<TRACED>(cpu, mem, trace, insn.src)?;
            cpu.xmm[d] = map_u32(a, 0, |x, _| match insn.op {
                Op::Pslld => {
                    if cnt >= 32 {
                        0
                    } else {
                        x << cnt
                    }
                }
                Op::Psrld => {
                    if cnt >= 32 {
                        0
                    } else {
                        x >> cnt
                    }
                }
                Op::Psrad => ((x as i32) >> cnt.min(31)) as u32,
                _ => unreachable!(),
            });
        }
        Op::Psllq | Op::Psrlq => {
            let cnt = read_shift_count::<TRACED>(cpu, mem, trace, insn.src)?;
            cpu.xmm[d] = map_u64(a, 0, |x, _| {
                if cnt >= 64 {
                    0
                } else if insn.op == Op::Psllq {
                    x << cnt
                } else {
                    x >> cnt
                }
            });
        }
        _ => {
            let b = read_xmm128::<TRACED>(cpu, mem, trace, insn.src, true)?;
            cpu.xmm[d] = match insn.op {
                Op::Paddb => map_u8(a, b, u8::wrapping_add),
                Op::Paddw => map_u16(a, b, u16::wrapping_add),
                Op::Paddd => map_u32(a, b, u32::wrapping_add),
                Op::Paddq => map_u64(a, b, u64::wrapping_add),
                Op::Psubb => map_u8(a, b, u8::wrapping_sub),
                Op::Psubw => map_u16(a, b, u16::wrapping_sub),
                Op::Psubd => map_u32(a, b, u32::wrapping_sub),
                Op::Psubq => map_u64(a, b, u64::wrapping_sub),
                Op::Pmullw => map_u16(a, b, u16::wrapping_mul),
                Op::Pmulld => map_u32(a, b, u32::wrapping_mul),
                Op::Pmuludq => map_u64(a, b, |x, y| u64::from(x as u32) * u64::from(y as u32)),
                Op::Pmuldq => map_u64(a, b, |x, y| {
                    (i64::from(x as i32) * i64::from(y as i32)) as u64
                }),
                Op::Pmulhw => map_u16(a, b, |x, y| {
                    ((i32::from(x as i16) * i32::from(y as i16)) >> 16) as u16
                }),
                Op::Pmulhuw => map_u16(a, b, |x, y| ((u32::from(x) * u32::from(y)) >> 16) as u16),
                Op::Pcmpeqb => map_u8(a, b, |x, y| if x == y { 0xff } else { 0 }),
                Op::Pcmpeqw => map_u16(a, b, |x, y| if x == y { 0xffff } else { 0 }),
                Op::Pcmpeqd => map_u32(a, b, |x, y| if x == y { u32::MAX } else { 0 }),
                Op::Pcmpeqq => map_u64(a, b, |x, y| if x == y { u64::MAX } else { 0 }),
                Op::Pcmpgtb => map_u8(a, b, |x, y| if (x as i8) > (y as i8) { 0xff } else { 0 }),
                Op::Pcmpgtw => map_u16(
                    a,
                    b,
                    |x, y| if (x as i16) > (y as i16) { 0xffff } else { 0 },
                ),
                Op::Pcmpgtd => map_u32(
                    a,
                    b,
                    |x, y| if (x as i32) > (y as i32) { u32::MAX } else { 0 },
                ),
                Op::Pminub => map_u8(a, b, u8::min),
                Op::Pmaxub => map_u8(a, b, u8::max),
                Op::Pminsw => map_u16(a, b, |x, y| (x as i16).min(y as i16) as u16),
                Op::Pmaxsw => map_u16(a, b, |x, y| (x as i16).max(y as i16) as u16),
                Op::Pminsd => map_u32(a, b, |x, y| (x as i32).min(y as i32) as u32),
                Op::Pmaxsd => map_u32(a, b, |x, y| (x as i32).max(y as i32) as u32),
                Op::Pminud => map_u32(a, b, u32::min),
                Op::Pmaxud => map_u32(a, b, u32::max),
                _ => return Err(ExecError::Fallback("unhandled sse int op")),
            };
        }
    }
    Ok(())
}
