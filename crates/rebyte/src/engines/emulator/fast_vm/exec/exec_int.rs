//! Core x86-64 integer data movement, stack, and ALU execution for `FastVM`.

use super::super::decode::ir::{FastInsn, Op, Operand};
use super::super::runtime::cpu::{CpuState, RAX, RBP, RDX, RSP};
use super::super::runtime::memory::{FastMemory, MemError};
use super::exec_mul_div::{exec_div, exec_double_shift, exec_mul, exec_shift_rot};
use super::flags::{sign_extend, width_mask};
use crate::engines::emulator::core::run_state::TraceBuffer;

/// Non-control-flow instruction stop reason.
#[derive(Debug, Clone, Copy)]
pub(in crate::engines::emulator::fast_vm) enum ExecError {
    Mem(MemError),
    Exception,
    Fallback(&'static str),
}

impl From<MemError> for ExecError {
    #[inline]
    fn from(err: MemError) -> Self {
        Self::Mem(err)
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn read_int_op<const TRACED: bool>(
    cpu: &CpuState,
    mem: &mut FastMemory,
    trace: Option<&mut TraceBuffer>,
    op: Operand,
) -> Result<(u64, u8), ExecError> {
    match op {
        Operand::Reg { reg, width } => Ok((cpu.read_gpr(reg, width), width)),
        Operand::Imm(v) => Ok((v, 8)),
        Operand::Mem { addr, width } => {
            let ea = cpu.compute_addr(&addr);
            let mut buf = [0u8; 8];
            let w = usize::from(width.min(8));
            mem.read::<TRACED>(ea, &mut buf[..w], trace)?;
            Ok((u64::from_le_bytes(buf), width))
        }
        _ => Err(ExecError::Fallback("bad int read op")),
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn write_int_op<const TRACED: bool>(
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    trace: Option<&mut TraceBuffer>,
    op: Operand,
    val: u64,
) -> Result<(), ExecError> {
    match op {
        Operand::Reg { reg, width } => {
            cpu.write_gpr(reg, width, val);
            Ok(())
        }
        Operand::Mem { addr, width } => {
            let ea = cpu.compute_addr(&addr);
            let bytes = val.to_le_bytes();
            let w = usize::from(width.min(8));
            mem.write::<TRACED>(ea, &bytes[..w], calls_len, trace)?;
            Ok(())
        }
        _ => Err(ExecError::Fallback("bad int write op")),
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn op_width(op: Operand) -> u8 {
    match op {
        Operand::Reg { width, .. } | Operand::Mem { width, .. } => width,
        _ => 8,
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn push_u64<const TRACED: bool>(
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    trace: Option<&mut TraceBuffer>,
    val: u64,
) -> Result<(), ExecError> {
    let new_rsp = cpu.gpr[RSP].wrapping_sub(8);
    mem.write::<TRACED>(new_rsp, &val.to_le_bytes(), calls_len, trace)?;
    cpu.gpr[RSP] = new_rsp;
    Ok(())
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn pop_u64<const TRACED: bool>(
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    trace: Option<&mut TraceBuffer>,
) -> Result<u64, ExecError> {
    let mut buf = [0u8; 8];
    mem.read::<TRACED>(cpu.gpr[RSP], &mut buf, trace)?;
    cpu.gpr[RSP] = cpu.gpr[RSP].wrapping_add(8);
    Ok(u64::from_le_bytes(buf))
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn exec_int_core<const TRACED: bool>(
    insn: &FastInsn,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    mut trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    match insn.op {
        Op::Nop => Ok(()),
        Op::Mov => {
            let (val, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, val)
        }
        Op::Movzx => {
            let (val, sw) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, val & width_mask(sw))
        }
        Op::Movsx => {
            let (val, sw) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
            write_int_op::<TRACED>(
                cpu,
                mem,
                calls_len,
                trace,
                insn.dst,
                sign_extend(val, sw) as u64,
            )
        }
        Op::Lea => {
            let Operand::Mem { addr, .. } = insn.src else {
                return Err(ExecError::Fallback("lea non-mem"));
            };
            let ea = cpu.compute_addr(&addr);
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, ea)
        }
        Op::Xchg => {
            let (a, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.dst)?;
            let (b, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
            if matches!(insn.src, Operand::Mem { .. }) {
                write_int_op::<TRACED>(cpu, mem, calls_len, trace.as_deref_mut(), insn.src, a)?;
                write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, b)
            } else {
                write_int_op::<TRACED>(cpu, mem, calls_len, trace.as_deref_mut(), insn.dst, b)?;
                write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.src, a)
            }
        }
        Op::Bswap => {
            let (val, w) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.dst)?;
            let swapped = match w {
                4 => u64::from((val as u32).swap_bytes()),
                8 => val.swap_bytes(),
                2 => 0,
                _ => val,
            };
            write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, swapped)
        }
        Op::Cbw => {
            cpu.write_gpr(RAX as u8, 2, (cpu.gpr[RAX] as i8 as i16) as u16 as u64);
            Ok(())
        }
        Op::Cwde => {
            cpu.write_gpr(RAX as u8, 4, (cpu.gpr[RAX] as i16 as i32) as u32 as u64);
            Ok(())
        }
        Op::Cdqe => {
            cpu.gpr[RAX] = (cpu.gpr[RAX] as i32 as i64) as u64;
            Ok(())
        }
        Op::Cwd => {
            let sign = if (cpu.gpr[RAX] as i16) < 0 { 0xffff } else { 0 };
            cpu.write_gpr(RDX as u8, 2, sign);
            Ok(())
        }
        Op::Cdq => {
            let sign = if (cpu.gpr[RAX] as i32) < 0 {
                0xffff_ffff
            } else {
                0
            };
            cpu.write_gpr(RDX as u8, 4, sign);
            Ok(())
        }
        Op::Cqo => {
            cpu.gpr[RDX] = if (cpu.gpr[RAX] as i64) < 0 {
                u64::MAX
            } else {
                0
            };
            Ok(())
        }
        Op::Push => {
            let (val, w) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.dst)?;
            if w == 2 {
                let new_rsp = cpu.gpr[RSP].wrapping_sub(2);
                mem.write::<TRACED>(new_rsp, &(val as u16).to_le_bytes(), calls_len, trace)?;
                cpu.gpr[RSP] = new_rsp;
                Ok(())
            } else {
                push_u64::<TRACED>(cpu, mem, calls_len, trace, val)
            }
        }
        Op::Pop => {
            let w = op_width(insn.dst);
            if w == 2 {
                let mut buf = [0u8; 2];
                mem.read::<TRACED>(cpu.gpr[RSP], &mut buf, trace.as_deref_mut())?;
                cpu.gpr[RSP] = cpu.gpr[RSP].wrapping_add(2);
                write_int_op::<TRACED>(
                    cpu,
                    mem,
                    calls_len,
                    trace,
                    insn.dst,
                    u64::from(u16::from_le_bytes(buf)),
                )
            } else {
                let val = pop_u64::<TRACED>(cpu, mem, trace.as_deref_mut())?;
                write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, val)
            }
        }
        Op::Pushfq => {
            let rf = cpu.flags.materialize_rflags();
            push_u64::<TRACED>(cpu, mem, calls_len, trace, rf)
        }
        Op::Popfq => {
            let rf = pop_u64::<TRACED>(cpu, mem, trace)?;
            cpu.flags.load_rflags(rf);
            Ok(())
        }
        Op::Leave => {
            cpu.gpr[RSP] = cpu.gpr[RBP];
            let saved = pop_u64::<TRACED>(cpu, mem, trace)?;
            cpu.gpr[RBP] = saved;
            Ok(())
        }
        Op::Add | Op::Adc | Op::Sub | Op::Sbb | Op::And | Op::Or | Op::Xor | Op::Cmp | Op::Test => {
            exec_alu2::<TRACED>(insn, cpu, mem, calls_len, trace)
        }
        Op::Inc | Op::Dec | Op::Neg | Op::Not => {
            exec_alu1::<TRACED>(insn, cpu, mem, calls_len, trace)
        }
        Op::Shl | Op::Shr | Op::Sar | Op::Rol | Op::Ror => {
            exec_shift_rot::<TRACED>(insn, cpu, mem, calls_len, trace)
        }
        Op::Shld | Op::Shrd => exec_double_shift::<TRACED>(insn, cpu, mem, calls_len, trace),
        Op::Imul1 | Op::Imul2 | Op::Imul3 | Op::Mul1 => {
            exec_mul::<TRACED>(insn, cpu, mem, calls_len, trace)
        }
        Op::Idiv | Op::Div => exec_div::<TRACED>(insn, cpu, mem, trace),
        _ => Err(ExecError::Fallback("unhandled int core op")),
    }
}

#[inline]
fn exec_alu2<const TRACED: bool>(
    insn: &FastInsn,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    mut trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    let (dst, w) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.dst)?;
    let (raw_src, _) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.src)?;
    let mask = width_mask(w);
    let d = dst & mask;
    let s = raw_src & mask;
    let res = match insn.op {
        Op::Add => {
            let r = d.wrapping_add(s) & mask;
            cpu.flags.set_add(w, d, s, r);
            r
        }
        Op::Adc => {
            let cin = cpu.flags.cf();
            let r = d.wrapping_add(s).wrapping_add(u64::from(cin)) & mask;
            cpu.flags.set_adc(w, d, s, r, cin);
            r
        }
        Op::Sub | Op::Cmp => {
            let r = d.wrapping_sub(s) & mask;
            cpu.flags.set_sub(w, d, s, r);
            if insn.op == Op::Cmp {
                return Ok(());
            }
            r
        }
        Op::Sbb => {
            let cin = cpu.flags.cf();
            let r = d.wrapping_sub(s).wrapping_sub(u64::from(cin)) & mask;
            cpu.flags.set_sbb(w, d, s, r, cin);
            r
        }
        Op::And | Op::Test => {
            let r = d & s;
            cpu.flags.set_logic(w, r);
            if insn.op == Op::Test {
                return Ok(());
            }
            r
        }
        Op::Or => {
            let r = d | s;
            cpu.flags.set_logic(w, r);
            r
        }
        Op::Xor => {
            let r = d ^ s;
            cpu.flags.set_logic(w, r);
            r
        }
        _ => unreachable!(),
    };
    write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, res)
}

#[inline]
fn exec_alu1<const TRACED: bool>(
    insn: &FastInsn,
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    calls_len: usize,
    mut trace: Option<&mut TraceBuffer>,
) -> Result<(), ExecError> {
    let (dst, w) = read_int_op::<TRACED>(cpu, mem, trace.as_deref_mut(), insn.dst)?;
    let mask = width_mask(w);
    let d = dst & mask;
    let res = match insn.op {
        Op::Inc => {
            let r = d.wrapping_add(1) & mask;
            cpu.flags.set_inc(w, d, r);
            r
        }
        Op::Dec => {
            let r = d.wrapping_sub(1) & mask;
            cpu.flags.set_dec(w, d, r);
            r
        }
        Op::Neg => {
            let r = 0u64.wrapping_sub(d) & mask;
            cpu.flags.set_neg(w, d, r);
            r
        }
        Op::Not => (!d) & mask,
        _ => unreachable!(),
    };
    write_int_op::<TRACED>(cpu, mem, calls_len, trace, insn.dst, res)
}
