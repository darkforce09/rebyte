//! One-time `iced-x86` decoder compiling x86-64 machine code into dense [`CompiledProgram`].

use iced_x86::{Code, Decoder, DecoderOptions, Instruction, Mnemonic, OpKind, Register};

use super::decode_sse::map_sse_op;
use super::ir::{
    CompiledCode, CompiledProgram, CondCode, FastInsn, MemAddr, Op, OpGroup, Operand, REG_NONE,
    REG_RIP, TARGET_OUTSIDE,
};
use crate::engines::emulator::core::fast_hash::FastMap;

/// Decodes one or more `(base_va, bytes)` code slices once into a [`CompiledProgram`].
pub(in crate::engines::emulator::fast_vm) fn compile_ranges(
    slices: &[(u64, &[u8])],
) -> CompiledProgram {
    let mut insns: Vec<FastInsn> = Vec::new();
    let mut va_to_idx: FastMap<u64, u32> = FastMap::default();

    for &(base_va, bytes) in slices {
        if bytes.is_empty() {
            continue;
        }
        let mut decoder = Decoder::with_ip(64, bytes, base_va, DecoderOptions::NONE);
        let mut raw = Instruction::default();
        while decoder.can_decode() {
            decoder.decode_out(&mut raw);
            if raw.is_invalid() {
                let idx = insns.len() as u32;
                va_to_idx.insert(raw.ip(), idx);
                insns.push(FastInsn {
                    va: raw.ip(),
                    len: raw.len().max(1) as u8,
                    aux: 0,
                    group: OpGroup::Control,
                    op: Op::Ud2,
                    target_idx: TARGET_OUTSIDE,
                    block_bytes: raw.len().max(1) as u32,
                    dst: Operand::None,
                    src: Operand::None,
                    src2: Operand::None,
                });
                continue;
            }
            let decoded = match translate_insn(&raw) {
                Ok(insn) => insn,
                Err(_) => return CompiledProgram::Unsupported,
            };
            let idx = insns.len() as u32;
            va_to_idx.insert(decoded.va, idx);
            insns.push(decoded);
        }
    }

    for insn in &mut insns {
        if matches!(
            insn.op,
            Op::JmpDirect
                | Op::Jcc(_)
                | Op::Jrcxz
                | Op::Loop
                | Op::Loope
                | Op::Loopne
                | Op::CallDirect
        ) && let Operand::Imm(target_va) = insn.dst
        {
            insn.target_idx = va_to_idx.get(&target_va).copied().unwrap_or(TARGET_OUTSIDE);
        }
    }

    let n = insns.len();
    for i in (0..n).rev() {
        let cur_va = insns[i].va;
        let cur_len = u32::from(insns[i].len);
        let next_va = cur_va.wrapping_add(u64::from(cur_len));
        if insns[i].group == OpGroup::Control || i + 1 >= n || insns[i + 1].va != next_va {
            insns[i].block_bytes = cur_len;
        } else {
            insns[i].block_bytes = cur_len + insns[i + 1].block_bytes;
        }
    }

    CompiledProgram::Ready(CompiledCode { insns, va_to_idx })
}

fn translate_insn(raw: &Instruction) -> Result<FastInsn, &'static str> {
    if raw.segment_prefix() == Register::FS {
        return Err("fs segment");
    }
    let (op, group) = map_op(raw)?;
    let (dst, src, src2, aux) = map_operands(raw, op)?;
    Ok(FastInsn {
        va: raw.ip(),
        len: raw.len() as u8,
        aux,
        group,
        op,
        target_idx: TARGET_OUTSIDE,
        block_bytes: raw.len() as u32,
        dst,
        src,
        src2,
    })
}

fn map_op(raw: &Instruction) -> Result<(Op, OpGroup), &'static str> {
    use Mnemonic as M;
    use OpGroup::{Control as Ctrl, IntCore as Core, IntExt as Ext};
    match raw.mnemonic() {
        M::Nop
        | M::Pause
        | M::Prefetch
        | M::Prefetcht0
        | M::Prefetcht1
        | M::Prefetcht2
        | M::Prefetchnta
        | M::Prefetchw
        | M::Lfence
        | M::Mfence
        | M::Sfence
        | M::Endbr64 => Ok((Op::Nop, Core)),
        M::Mov => Ok((Op::Mov, Core)),
        M::Movzx => Ok((Op::Movzx, Core)),
        M::Movsx | M::Movsxd => Ok((Op::Movsx, Core)),
        M::Lea => Ok((Op::Lea, Core)),
        M::Xchg => Ok((Op::Xchg, Core)),
        M::Bswap => Ok((Op::Bswap, Core)),
        M::Cbw => Ok((Op::Cbw, Core)),
        M::Cwde => Ok((Op::Cwde, Core)),
        M::Cdqe => Ok((Op::Cdqe, Core)),
        M::Cwd => Ok((Op::Cwd, Core)),
        M::Cdq => Ok((Op::Cdq, Core)),
        M::Cqo => Ok((Op::Cqo, Core)),
        M::Push => Ok((Op::Push, Core)),
        M::Pop => Ok((Op::Pop, Core)),
        M::Pushfq => Ok((Op::Pushfq, Core)),
        M::Popfq => Ok((Op::Popfq, Core)),
        M::Leave => Ok((Op::Leave, Core)),
        M::Add => Ok((Op::Add, Core)),
        M::Adc => Ok((Op::Adc, Core)),
        M::Sub => Ok((Op::Sub, Core)),
        M::Sbb => Ok((Op::Sbb, Core)),
        M::Inc => Ok((Op::Inc, Core)),
        M::Dec => Ok((Op::Dec, Core)),
        M::Neg => Ok((Op::Neg, Core)),
        M::Not => Ok((Op::Not, Core)),
        M::And => Ok((Op::And, Core)),
        M::Or => Ok((Op::Or, Core)),
        M::Xor => Ok((Op::Xor, Core)),
        M::Cmp => Ok((Op::Cmp, Core)),
        M::Test => Ok((Op::Test, Core)),
        M::Shl | M::Sal => Ok((Op::Shl, Core)),
        M::Shr => Ok((Op::Shr, Core)),
        M::Sar => Ok((Op::Sar, Core)),
        M::Rol => Ok((Op::Rol, Core)),
        M::Ror => Ok((Op::Ror, Core)),
        M::Shld => Ok((Op::Shld, Core)),
        M::Shrd => Ok((Op::Shrd, Core)),
        M::Imul => match raw.op_count() {
            1 => Ok((Op::Imul1, Core)),
            2 => Ok((Op::Imul2, Core)),
            3 => Ok((Op::Imul3, Core)),
            _ => Err("imul arity"),
        },
        M::Mul => Ok((Op::Mul1, Core)),
        M::Idiv => Ok((Op::Idiv, Core)),
        M::Div => Ok((Op::Div, Core)),
        M::Bt => Ok((Op::Bt, Ext)),
        M::Bts => Ok((Op::Bts, Ext)),
        M::Btr => Ok((Op::Btr, Ext)),
        M::Btc => Ok((Op::Btc, Ext)),
        M::Bsf => Ok((Op::Bsf, Ext)),
        M::Bsr => Ok((Op::Bsr, Ext)),
        M::Popcnt => Ok((Op::Popcnt, Ext)),
        M::Xadd => Ok((Op::Xadd, Ext)),
        M::Cmpxchg => Ok((Op::Cmpxchg, Ext)),
        M::Stosb | M::Stosw | M::Stosd | M::Stosq => Ok((Op::Stos, Ext)),
        M::Movsb | M::Movsw | M::Movsd
            if matches!(
                raw.code(),
                Code::Movsb_m8_m8 | Code::Movsw_m16_m16 | Code::Movsd_m32_m32
            ) =>
        {
            Ok((Op::Movs, Ext))
        }
        M::Movsq => Ok((Op::Movs, Ext)),
        M::Clc => Ok((Op::Clc, Ext)),
        M::Stc => Ok((Op::Stc, Ext)),
        M::Cmc => Ok((Op::Cmc, Ext)),
        M::Cld => Ok((Op::Cld, Ext)),
        M::Std => Ok((Op::Std, Ext)),
        M::Sahf => Ok((Op::Sahf, Ext)),
        M::Lahf => Ok((Op::Lahf, Ext)),
        M::Jmp => {
            if matches!(
                raw.op0_kind(),
                OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64
            ) {
                Ok((Op::JmpDirect, Ctrl))
            } else {
                Ok((Op::JmpIndirect, Ctrl))
            }
        }
        M::Call => {
            if matches!(
                raw.op0_kind(),
                OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64
            ) {
                Ok((Op::CallDirect, Ctrl))
            } else {
                Ok((Op::CallIndirect, Ctrl))
            }
        }
        M::Ret => Ok((Op::Ret, Ctrl)),
        M::Int3 => Ok((Op::Int3, Ctrl)),
        M::Ud2 => Ok((Op::Ud2, Ctrl)),
        M::Jo => Ok((Op::Jcc(CondCode::O), Ctrl)),
        M::Jno => Ok((Op::Jcc(CondCode::No), Ctrl)),
        M::Jb => Ok((Op::Jcc(CondCode::B), Ctrl)),
        M::Jae => Ok((Op::Jcc(CondCode::Ae), Ctrl)),
        M::Je => Ok((Op::Jcc(CondCode::E), Ctrl)),
        M::Jne => Ok((Op::Jcc(CondCode::Ne), Ctrl)),
        M::Jbe => Ok((Op::Jcc(CondCode::Be), Ctrl)),
        M::Ja => Ok((Op::Jcc(CondCode::A), Ctrl)),
        M::Js => Ok((Op::Jcc(CondCode::S), Ctrl)),
        M::Jns => Ok((Op::Jcc(CondCode::Ns), Ctrl)),
        M::Jp => Ok((Op::Jcc(CondCode::P), Ctrl)),
        M::Jnp => Ok((Op::Jcc(CondCode::Np), Ctrl)),
        M::Jl => Ok((Op::Jcc(CondCode::L), Ctrl)),
        M::Jge => Ok((Op::Jcc(CondCode::Ge), Ctrl)),
        M::Jle => Ok((Op::Jcc(CondCode::Le), Ctrl)),
        M::Jg => Ok((Op::Jcc(CondCode::G), Ctrl)),
        M::Jrcxz | M::Jecxz => Ok((Op::Jrcxz, Ctrl)),
        M::Loop => Ok((Op::Loop, Ctrl)),
        M::Loope => Ok((Op::Loope, Ctrl)),
        M::Loopne => Ok((Op::Loopne, Ctrl)),
        M::Cmovo => Ok((Op::Cmov(CondCode::O), Ext)),
        M::Cmovno => Ok((Op::Cmov(CondCode::No), Ext)),
        M::Cmovb => Ok((Op::Cmov(CondCode::B), Ext)),
        M::Cmovae => Ok((Op::Cmov(CondCode::Ae), Ext)),
        M::Cmove => Ok((Op::Cmov(CondCode::E), Ext)),
        M::Cmovne => Ok((Op::Cmov(CondCode::Ne), Ext)),
        M::Cmovbe => Ok((Op::Cmov(CondCode::Be), Ext)),
        M::Cmova => Ok((Op::Cmov(CondCode::A), Ext)),
        M::Cmovs => Ok((Op::Cmov(CondCode::S), Ext)),
        M::Cmovns => Ok((Op::Cmov(CondCode::Ns), Ext)),
        M::Cmovp => Ok((Op::Cmov(CondCode::P), Ext)),
        M::Cmovnp => Ok((Op::Cmov(CondCode::Np), Ext)),
        M::Cmovl => Ok((Op::Cmov(CondCode::L), Ext)),
        M::Cmovge => Ok((Op::Cmov(CondCode::Ge), Ext)),
        M::Cmovle => Ok((Op::Cmov(CondCode::Le), Ext)),
        M::Cmovg => Ok((Op::Cmov(CondCode::G), Ext)),
        M::Seto => Ok((Op::Setcc(CondCode::O), Ext)),
        M::Setno => Ok((Op::Setcc(CondCode::No), Ext)),
        M::Setb => Ok((Op::Setcc(CondCode::B), Ext)),
        M::Setae => Ok((Op::Setcc(CondCode::Ae), Ext)),
        M::Sete => Ok((Op::Setcc(CondCode::E), Ext)),
        M::Setne => Ok((Op::Setcc(CondCode::Ne), Ext)),
        M::Setbe => Ok((Op::Setcc(CondCode::Be), Ext)),
        M::Seta => Ok((Op::Setcc(CondCode::A), Ext)),
        M::Sets => Ok((Op::Setcc(CondCode::S), Ext)),
        M::Setns => Ok((Op::Setcc(CondCode::Ns), Ext)),
        M::Setp => Ok((Op::Setcc(CondCode::P), Ext)),
        M::Setnp => Ok((Op::Setcc(CondCode::Np), Ext)),
        M::Setl => Ok((Op::Setcc(CondCode::L), Ext)),
        M::Setge => Ok((Op::Setcc(CondCode::Ge), Ext)),
        M::Setle => Ok((Op::Setcc(CondCode::Le), Ext)),
        M::Setg => Ok((Op::Setcc(CondCode::G), Ext)),
        _ => map_sse_op(raw),
    }
}

fn map_operands(
    raw: &Instruction,
    op: Op,
) -> Result<(Operand, Operand, Operand, u8), &'static str> {
    if matches!(
        op,
        Op::Nop
            | Op::Cbw
            | Op::Cwde
            | Op::Cdqe
            | Op::Cwd
            | Op::Cdq
            | Op::Cqo
            | Op::Pushfq
            | Op::Popfq
            | Op::Leave
            | Op::Clc
            | Op::Stc
            | Op::Cmc
            | Op::Cld
            | Op::Std
            | Op::Sahf
            | Op::Lahf
            | Op::Int3
            | Op::Ud2
    ) {
        return Ok((Operand::None, Operand::None, Operand::None, 0));
    }
    if matches!(op, Op::Stos | Op::Movs) {
        if raw.has_repne_prefix() {
            return Err("repne string");
        }
        if raw.segment_prefix() == Register::GS {
            return Err("gs string");
        }
        let width: u8 = match raw.mnemonic() {
            Mnemonic::Stosb | Mnemonic::Movsb => 1,
            Mnemonic::Stosw | Mnemonic::Movsw => 2,
            Mnemonic::Stosd | Mnemonic::Movsd => 4,
            _ => 8,
        };
        let rep = u8::from(raw.has_rep_prefix()) << 4;
        return Ok((Operand::None, Operand::None, Operand::None, rep | width));
    }
    let gs_seg = raw.segment_prefix() == Register::GS && op != Op::Lea;
    let count = raw.op_count();
    let dst = if count >= 1 {
        decode_operand(raw, 0, gs_seg)?
    } else {
        Operand::None
    };
    let src = if count >= 2 {
        decode_operand(raw, 1, gs_seg)?
    } else {
        Operand::None
    };
    let src2 = if count >= 3 {
        decode_operand(raw, 2, gs_seg)?
    } else {
        Operand::None
    };
    let aux = match op {
        Op::Pextr | Op::Pinsr => match raw.mnemonic() {
            Mnemonic::Pextrb | Mnemonic::Pinsrb => 1,
            Mnemonic::Pextrw | Mnemonic::Pinsrw => 2,
            Mnemonic::Pextrd | Mnemonic::Pinsrd => 4,
            _ => 8,
        },
        Op::Pmovzx | Op::Pmovsx => match raw.mnemonic() {
            Mnemonic::Pmovzxbw | Mnemonic::Pmovsxbw => (1 << 4) | 2,
            Mnemonic::Pmovzxbd | Mnemonic::Pmovsxbd => (1 << 4) | 4,
            Mnemonic::Pmovzxbq | Mnemonic::Pmovsxbq => (1 << 4) | 8,
            Mnemonic::Pmovzxwd | Mnemonic::Pmovsxwd => (2 << 4) | 4,
            Mnemonic::Pmovzxwq | Mnemonic::Pmovsxwq => (2 << 4) | 8,
            _ => (4 << 4) | 8,
        },
        Op::Jrcxz => {
            if raw.code() == Code::Jecxz_rel8_64 {
                4
            } else {
                8
            }
        }
        _ => 0,
    };
    Ok((dst, src, src2, aux))
}

fn decode_operand(raw: &Instruction, idx: u32, gs_seg: bool) -> Result<Operand, &'static str> {
    match raw.op_kind(idx) {
        OpKind::Register => decode_register(raw.op_register(idx)),
        OpKind::Immediate8 => Ok(Operand::Imm(u64::from(raw.immediate8()))),
        OpKind::Immediate8_2nd => Ok(Operand::Imm(u64::from(raw.immediate8_2nd()))),
        OpKind::Immediate16 => Ok(Operand::Imm(u64::from(raw.immediate16()))),
        OpKind::Immediate32 => Ok(Operand::Imm(u64::from(raw.immediate32()))),
        OpKind::Immediate64 => Ok(Operand::Imm(raw.immediate64())),
        OpKind::Immediate8to16 => Ok(Operand::Imm(raw.immediate8to16() as i64 as u64)),
        OpKind::Immediate8to32 => Ok(Operand::Imm(raw.immediate8to32() as i64 as u64)),
        OpKind::Immediate8to64 => Ok(Operand::Imm(raw.immediate8to64() as u64)),
        OpKind::Immediate32to64 => Ok(Operand::Imm(raw.immediate32to64() as u64)),
        OpKind::NearBranch16 => Ok(Operand::Imm(u64::from(raw.near_branch16()))),
        OpKind::NearBranch32 => Ok(Operand::Imm(u64::from(raw.near_branch32()))),
        OpKind::NearBranch64 => Ok(Operand::Imm(raw.near_branch64())),
        OpKind::Memory => {
            let (base, addr32) = match raw.memory_base() {
                Register::None => (
                    REG_NONE,
                    raw.memory_displ_size() == 4 && raw.memory_index().is_gpr32(),
                ),
                Register::RIP | Register::EIP => (REG_RIP, false),
                r if r.is_gpr64() => (gpr_index(r)?, false),
                r if r.is_gpr32() => (gpr_index(r)?, true),
                _ => return Err("unsupported base reg"),
            };
            let (index, idx32) = match raw.memory_index() {
                Register::None => (REG_NONE, false),
                r if r.is_gpr64() => (gpr_index(r)?, false),
                r if r.is_gpr32() => (gpr_index(r)?, true),
                _ => return Err("unsupported index reg"),
            };
            let scale_shift = match raw.memory_index_scale() {
                1 => 0,
                2 => 1,
                4 => 2,
                8 => 3,
                _ => return Err("bad scale"),
            };
            Ok(Operand::Mem {
                addr: MemAddr {
                    base,
                    index,
                    scale_shift,
                    addr32: addr32 || idx32,
                    gs_seg,
                    disp: raw.memory_displacement64() as i64,
                },
                width: raw.memory_size().size() as u8,
            })
        }
        _ => Err("unsupported operand kind"),
    }
}

fn decode_register(r: Register) -> Result<Operand, &'static str> {
    if r.is_xmm() {
        let num = (r as usize)
            .checked_sub(Register::XMM0 as usize)
            .ok_or("bad xmm")?;
        return if num < 16 {
            Ok(Operand::Xmm(num as u8))
        } else {
            Err("xmm16+")
        };
    }
    let width = match r {
        _ if r.is_gpr64() => 8,
        _ if r.is_gpr32() => 4,
        _ if r.is_gpr16() => 2,
        _ if r.is_gpr8() => 1,
        _ => return Err("unsupported register"),
    };
    let reg = match r {
        Register::AH => 16,
        Register::CH => 17,
        Register::DH => 18,
        Register::BH => 19,
        _ => gpr_index(r)?,
    };
    Ok(Operand::Reg { reg, width })
}

fn gpr_index(r: Register) -> Result<u8, &'static str> {
    use Register as R;
    Ok(match r {
        R::AL | R::AX | R::EAX | R::RAX => 0,
        R::CL | R::CX | R::ECX | R::RCX => 1,
        R::DL | R::DX | R::EDX | R::RDX => 2,
        R::BL | R::BX | R::EBX | R::RBX => 3,
        R::SPL | R::SP | R::ESP | R::RSP => 4,
        R::BPL | R::BP | R::EBP | R::RBP => 5,
        R::SIL | R::SI | R::ESI | R::RSI => 6,
        R::DIL | R::DI | R::EDI | R::RDI => 7,
        R::R8L | R::R8W | R::R8D | R::R8 => 8,
        R::R9L | R::R9W | R::R9D | R::R9 => 9,
        R::R10L | R::R10W | R::R10D | R::R10 => 10,
        R::R11L | R::R11W | R::R11D | R::R11 => 11,
        R::R12L | R::R12W | R::R12D | R::R12 => 12,
        R::R13L | R::R13W | R::R13D | R::R13 => 13,
        R::R14L | R::R14W | R::R14D | R::R14 => 14,
        R::R15L | R::R15W | R::R15D | R::R15 => 15,
        _ => return Err("non-gpr register"),
    })
}
