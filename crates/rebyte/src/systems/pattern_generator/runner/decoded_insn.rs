//! Lightweight x86-64 instruction decoder (`Copy` Capstone IDs) and C++ type helpers for the pattern generator.

use capstone::arch::x86::{X86Insn, X86OperandType, X86Prefix, X86Reg};
use capstone::prelude::*;

use crate::engines::binary::disasm::with_engine;
use crate::engines::binary::orig_image::OrigImage;

/// Numeric Capstone `X86Reg` identifier (`0 == REG_INVALID` when absent).
pub(in crate::systems::pattern_generator) type RegId = u16;

/// `LOCK` instruction prefix byte (`0xf0`).
pub(in crate::systems::pattern_generator) const PREFIX_LOCK: u8 = X86Prefix::X86_PREFIX_LOCK as u8;

pub(in crate::systems::pattern_generator) const REG_INVALID: RegId = X86Reg::X86_REG_INVALID as u16;
pub(in crate::systems::pattern_generator) const REG_RIP: RegId = X86Reg::X86_REG_RIP as u16;
pub(in crate::systems::pattern_generator) const REG_RSP: RegId = X86Reg::X86_REG_RSP as u16;
pub(in crate::systems::pattern_generator) const REG_ESP: RegId = X86Reg::X86_REG_ESP as u16;
pub(in crate::systems::pattern_generator) const REG_GS: RegId = X86Reg::X86_REG_GS as u16;

pub(in crate::systems::pattern_generator) const REG_RAX: RegId = X86Reg::X86_REG_RAX as u16;
pub(in crate::systems::pattern_generator) const REG_EAX: RegId = X86Reg::X86_REG_EAX as u16;
pub(in crate::systems::pattern_generator) const REG_AX: RegId = X86Reg::X86_REG_AX as u16;
pub(in crate::systems::pattern_generator) const REG_AL: RegId = X86Reg::X86_REG_AL as u16;
pub(in crate::systems::pattern_generator) const REG_RBX: RegId = X86Reg::X86_REG_RBX as u16;
pub(in crate::systems::pattern_generator) const REG_EBX: RegId = X86Reg::X86_REG_EBX as u16;
pub(in crate::systems::pattern_generator) const REG_BX: RegId = X86Reg::X86_REG_BX as u16;
pub(in crate::systems::pattern_generator) const REG_BL: RegId = X86Reg::X86_REG_BL as u16;
pub(in crate::systems::pattern_generator) const REG_RCX: RegId = X86Reg::X86_REG_RCX as u16;
pub(in crate::systems::pattern_generator) const REG_ECX: RegId = X86Reg::X86_REG_ECX as u16;
pub(in crate::systems::pattern_generator) const REG_CX: RegId = X86Reg::X86_REG_CX as u16;
pub(in crate::systems::pattern_generator) const REG_CL: RegId = X86Reg::X86_REG_CL as u16;
pub(in crate::systems::pattern_generator) const REG_RDX: RegId = X86Reg::X86_REG_RDX as u16;
pub(in crate::systems::pattern_generator) const REG_EDX: RegId = X86Reg::X86_REG_EDX as u16;
pub(in crate::systems::pattern_generator) const REG_DX: RegId = X86Reg::X86_REG_DX as u16;
pub(in crate::systems::pattern_generator) const REG_DL: RegId = X86Reg::X86_REG_DL as u16;
pub(in crate::systems::pattern_generator) const REG_RSI: RegId = X86Reg::X86_REG_RSI as u16;
pub(in crate::systems::pattern_generator) const REG_ESI: RegId = X86Reg::X86_REG_ESI as u16;
pub(in crate::systems::pattern_generator) const REG_SI: RegId = X86Reg::X86_REG_SI as u16;
pub(in crate::systems::pattern_generator) const REG_SIL: RegId = X86Reg::X86_REG_SIL as u16;
pub(in crate::systems::pattern_generator) const REG_RDI: RegId = X86Reg::X86_REG_RDI as u16;
pub(in crate::systems::pattern_generator) const REG_EDI: RegId = X86Reg::X86_REG_EDI as u16;
pub(in crate::systems::pattern_generator) const REG_DI: RegId = X86Reg::X86_REG_DI as u16;
pub(in crate::systems::pattern_generator) const REG_DIL: RegId = X86Reg::X86_REG_DIL as u16;
pub(in crate::systems::pattern_generator) const REG_RBP: RegId = X86Reg::X86_REG_RBP as u16;
pub(in crate::systems::pattern_generator) const REG_EBP: RegId = X86Reg::X86_REG_EBP as u16;
pub(in crate::systems::pattern_generator) const REG_BP: RegId = X86Reg::X86_REG_BP as u16;
pub(in crate::systems::pattern_generator) const REG_BPL: RegId = X86Reg::X86_REG_BPL as u16;

pub(in crate::systems::pattern_generator) const REG_R8: RegId = X86Reg::X86_REG_R8 as u16;
pub(in crate::systems::pattern_generator) const REG_R8D: RegId = X86Reg::X86_REG_R8D as u16;
pub(in crate::systems::pattern_generator) const REG_R8W: RegId = X86Reg::X86_REG_R8W as u16;
pub(in crate::systems::pattern_generator) const REG_R8B: RegId = X86Reg::X86_REG_R8B as u16;
pub(in crate::systems::pattern_generator) const REG_R9: RegId = X86Reg::X86_REG_R9 as u16;
pub(in crate::systems::pattern_generator) const REG_R9D: RegId = X86Reg::X86_REG_R9D as u16;
pub(in crate::systems::pattern_generator) const REG_R9W: RegId = X86Reg::X86_REG_R9W as u16;
pub(in crate::systems::pattern_generator) const REG_R9B: RegId = X86Reg::X86_REG_R9B as u16;
pub(in crate::systems::pattern_generator) const REG_R10: RegId = X86Reg::X86_REG_R10 as u16;
pub(in crate::systems::pattern_generator) const REG_R10D: RegId = X86Reg::X86_REG_R10D as u16;
pub(in crate::systems::pattern_generator) const REG_R10W: RegId = X86Reg::X86_REG_R10W as u16;
pub(in crate::systems::pattern_generator) const REG_R10B: RegId = X86Reg::X86_REG_R10B as u16;
pub(in crate::systems::pattern_generator) const REG_R11: RegId = X86Reg::X86_REG_R11 as u16;
pub(in crate::systems::pattern_generator) const REG_R11D: RegId = X86Reg::X86_REG_R11D as u16;
pub(in crate::systems::pattern_generator) const REG_R11W: RegId = X86Reg::X86_REG_R11W as u16;
pub(in crate::systems::pattern_generator) const REG_R11B: RegId = X86Reg::X86_REG_R11B as u16;
pub(in crate::systems::pattern_generator) const REG_R12: RegId = X86Reg::X86_REG_R12 as u16;
pub(in crate::systems::pattern_generator) const REG_R12D: RegId = X86Reg::X86_REG_R12D as u16;
pub(in crate::systems::pattern_generator) const REG_R12W: RegId = X86Reg::X86_REG_R12W as u16;
pub(in crate::systems::pattern_generator) const REG_R12B: RegId = X86Reg::X86_REG_R12B as u16;
pub(in crate::systems::pattern_generator) const REG_R13: RegId = X86Reg::X86_REG_R13 as u16;
pub(in crate::systems::pattern_generator) const REG_R13D: RegId = X86Reg::X86_REG_R13D as u16;
pub(in crate::systems::pattern_generator) const REG_R13W: RegId = X86Reg::X86_REG_R13W as u16;
pub(in crate::systems::pattern_generator) const REG_R13B: RegId = X86Reg::X86_REG_R13B as u16;
pub(in crate::systems::pattern_generator) const REG_R14: RegId = X86Reg::X86_REG_R14 as u16;
pub(in crate::systems::pattern_generator) const REG_R14D: RegId = X86Reg::X86_REG_R14D as u16;
pub(in crate::systems::pattern_generator) const REG_R14W: RegId = X86Reg::X86_REG_R14W as u16;
pub(in crate::systems::pattern_generator) const REG_R14B: RegId = X86Reg::X86_REG_R14B as u16;
pub(in crate::systems::pattern_generator) const REG_R15: RegId = X86Reg::X86_REG_R15 as u16;
pub(in crate::systems::pattern_generator) const REG_R15D: RegId = X86Reg::X86_REG_R15D as u16;
pub(in crate::systems::pattern_generator) const REG_R15W: RegId = X86Reg::X86_REG_R15W as u16;
pub(in crate::systems::pattern_generator) const REG_R15B: RegId = X86Reg::X86_REG_R15B as u16;

pub(in crate::systems::pattern_generator) const REG_XMM0: RegId = X86Reg::X86_REG_XMM0 as u16;
pub(in crate::systems::pattern_generator) const REG_XMM1: RegId = X86Reg::X86_REG_XMM1 as u16;
pub(in crate::systems::pattern_generator) const REG_XMM2: RegId = X86Reg::X86_REG_XMM2 as u16;
pub(in crate::systems::pattern_generator) const REG_XMM3: RegId = X86Reg::X86_REG_XMM3 as u16;
pub(in crate::systems::pattern_generator) const REG_XMM4: RegId = X86Reg::X86_REG_XMM4 as u16;
pub(in crate::systems::pattern_generator) const REG_XMM5: RegId = X86Reg::X86_REG_XMM5 as u16;

pub(in crate::systems::pattern_generator) const INS_ADD: u32 = X86Insn::X86_INS_ADD as u32;
pub(in crate::systems::pattern_generator) const INS_ADDSD: u32 = X86Insn::X86_INS_ADDSD as u32;
pub(in crate::systems::pattern_generator) const INS_ADDSS: u32 = X86Insn::X86_INS_ADDSS as u32;
pub(in crate::systems::pattern_generator) const INS_ANDPD: u32 = X86Insn::X86_INS_ANDPD as u32;
pub(in crate::systems::pattern_generator) const INS_ANDPS: u32 = X86Insn::X86_INS_ANDPS as u32;
pub(in crate::systems::pattern_generator) const INS_CALL: u32 = X86Insn::X86_INS_CALL as u32;
pub(in crate::systems::pattern_generator) const INS_CMOVE: u32 = X86Insn::X86_INS_CMOVE as u32;
pub(in crate::systems::pattern_generator) const INS_CMOVNE: u32 = X86Insn::X86_INS_CMOVNE as u32;
pub(in crate::systems::pattern_generator) const INS_CMP: u32 = X86Insn::X86_INS_CMP as u32;
pub(in crate::systems::pattern_generator) const INS_COMISD: u32 = X86Insn::X86_INS_COMISD as u32;
pub(in crate::systems::pattern_generator) const INS_COMISS: u32 = X86Insn::X86_INS_COMISS as u32;
pub(in crate::systems::pattern_generator) const INS_CVTSD2SS: u32 =
    X86Insn::X86_INS_CVTSD2SS as u32;
pub(in crate::systems::pattern_generator) const INS_CVTSS2SD: u32 =
    X86Insn::X86_INS_CVTSS2SD as u32;
pub(in crate::systems::pattern_generator) const INS_DIVSD: u32 = X86Insn::X86_INS_DIVSD as u32;
pub(in crate::systems::pattern_generator) const INS_DIVSS: u32 = X86Insn::X86_INS_DIVSS as u32;
pub(in crate::systems::pattern_generator) const INS_INC: u32 = X86Insn::X86_INS_INC as u32;
pub(in crate::systems::pattern_generator) const INS_INT: u32 = X86Insn::X86_INS_INT as u32;
pub(in crate::systems::pattern_generator) const INS_INT3: u32 = X86Insn::X86_INS_INT3 as u32;
pub(in crate::systems::pattern_generator) const INS_JA: u32 = X86Insn::X86_INS_JA as u32;
pub(in crate::systems::pattern_generator) const INS_JAE: u32 = X86Insn::X86_INS_JAE as u32;
pub(in crate::systems::pattern_generator) const INS_JB: u32 = X86Insn::X86_INS_JB as u32;
pub(in crate::systems::pattern_generator) const INS_JBE: u32 = X86Insn::X86_INS_JBE as u32;
pub(in crate::systems::pattern_generator) const INS_JCXZ: u32 = X86Insn::X86_INS_JCXZ as u32;
pub(in crate::systems::pattern_generator) const INS_JE: u32 = X86Insn::X86_INS_JE as u32;
pub(in crate::systems::pattern_generator) const INS_JECXZ: u32 = X86Insn::X86_INS_JECXZ as u32;
pub(in crate::systems::pattern_generator) const INS_JG: u32 = X86Insn::X86_INS_JG as u32;
pub(in crate::systems::pattern_generator) const INS_JGE: u32 = X86Insn::X86_INS_JGE as u32;
pub(in crate::systems::pattern_generator) const INS_JL: u32 = X86Insn::X86_INS_JL as u32;
pub(in crate::systems::pattern_generator) const INS_JLE: u32 = X86Insn::X86_INS_JLE as u32;
pub(in crate::systems::pattern_generator) const INS_JMP: u32 = X86Insn::X86_INS_JMP as u32;
pub(in crate::systems::pattern_generator) const INS_JNE: u32 = X86Insn::X86_INS_JNE as u32;
pub(in crate::systems::pattern_generator) const INS_JNO: u32 = X86Insn::X86_INS_JNO as u32;
pub(in crate::systems::pattern_generator) const INS_JNP: u32 = X86Insn::X86_INS_JNP as u32;
pub(in crate::systems::pattern_generator) const INS_JNS: u32 = X86Insn::X86_INS_JNS as u32;
pub(in crate::systems::pattern_generator) const INS_JO: u32 = X86Insn::X86_INS_JO as u32;
pub(in crate::systems::pattern_generator) const INS_JP: u32 = X86Insn::X86_INS_JP as u32;
pub(in crate::systems::pattern_generator) const INS_JRCXZ: u32 = X86Insn::X86_INS_JRCXZ as u32;
pub(in crate::systems::pattern_generator) const INS_JS: u32 = X86Insn::X86_INS_JS as u32;
pub(in crate::systems::pattern_generator) const INS_LEA: u32 = X86Insn::X86_INS_LEA as u32;
pub(in crate::systems::pattern_generator) const INS_LOOP: u32 = X86Insn::X86_INS_LOOP as u32;
pub(in crate::systems::pattern_generator) const INS_LOOPE: u32 = X86Insn::X86_INS_LOOPE as u32;
pub(in crate::systems::pattern_generator) const INS_LOOPNE: u32 = X86Insn::X86_INS_LOOPNE as u32;
pub(in crate::systems::pattern_generator) const INS_MAXSD: u32 = X86Insn::X86_INS_MAXSD as u32;
pub(in crate::systems::pattern_generator) const INS_MAXSS: u32 = X86Insn::X86_INS_MAXSS as u32;
pub(in crate::systems::pattern_generator) const INS_MINSD: u32 = X86Insn::X86_INS_MINSD as u32;
pub(in crate::systems::pattern_generator) const INS_MINSS: u32 = X86Insn::X86_INS_MINSS as u32;
pub(in crate::systems::pattern_generator) const INS_MOV: u32 = X86Insn::X86_INS_MOV as u32;
pub(in crate::systems::pattern_generator) const INS_MOVAPD: u32 = X86Insn::X86_INS_MOVAPD as u32;
pub(in crate::systems::pattern_generator) const INS_MOVAPS: u32 = X86Insn::X86_INS_MOVAPS as u32;
pub(in crate::systems::pattern_generator) const INS_MOVD: u32 = X86Insn::X86_INS_MOVD as u32;
pub(in crate::systems::pattern_generator) const INS_MOVDQA: u32 = X86Insn::X86_INS_MOVDQA as u32;
pub(in crate::systems::pattern_generator) const INS_MOVDQU: u32 = X86Insn::X86_INS_MOVDQU as u32;
pub(in crate::systems::pattern_generator) const INS_MOVQ: u32 = X86Insn::X86_INS_MOVQ as u32;
pub(in crate::systems::pattern_generator) const INS_MOVSD: u32 = X86Insn::X86_INS_MOVSD as u32;
pub(in crate::systems::pattern_generator) const INS_MOVSS: u32 = X86Insn::X86_INS_MOVSS as u32;
pub(in crate::systems::pattern_generator) const INS_MOVSX: u32 = X86Insn::X86_INS_MOVSX as u32;
pub(in crate::systems::pattern_generator) const INS_MOVSXD: u32 = X86Insn::X86_INS_MOVSXD as u32;
pub(in crate::systems::pattern_generator) const INS_MOVUPD: u32 = X86Insn::X86_INS_MOVUPD as u32;
pub(in crate::systems::pattern_generator) const INS_MOVUPS: u32 = X86Insn::X86_INS_MOVUPS as u32;
pub(in crate::systems::pattern_generator) const INS_MOVZX: u32 = X86Insn::X86_INS_MOVZX as u32;
pub(in crate::systems::pattern_generator) const INS_MULSD: u32 = X86Insn::X86_INS_MULSD as u32;
pub(in crate::systems::pattern_generator) const INS_MULSS: u32 = X86Insn::X86_INS_MULSS as u32;
pub(in crate::systems::pattern_generator) const INS_OR: u32 = X86Insn::X86_INS_OR as u32;
pub(in crate::systems::pattern_generator) const INS_ORPD: u32 = X86Insn::X86_INS_ORPD as u32;
pub(in crate::systems::pattern_generator) const INS_ORPS: u32 = X86Insn::X86_INS_ORPS as u32;
pub(in crate::systems::pattern_generator) const INS_POP: u32 = X86Insn::X86_INS_POP as u32;
pub(in crate::systems::pattern_generator) const INS_PUSH: u32 = X86Insn::X86_INS_PUSH as u32;
pub(in crate::systems::pattern_generator) const INS_PXOR: u32 = X86Insn::X86_INS_PXOR as u32;
pub(in crate::systems::pattern_generator) const INS_RET: u32 = X86Insn::X86_INS_RET as u32;
pub(in crate::systems::pattern_generator) const INS_RETF: u32 = X86Insn::X86_INS_RETF as u32;
pub(in crate::systems::pattern_generator) const INS_RETFQ: u32 = X86Insn::X86_INS_RETFQ as u32;
pub(in crate::systems::pattern_generator) const INS_ROL: u32 = X86Insn::X86_INS_ROL as u32;
pub(in crate::systems::pattern_generator) const INS_ROR: u32 = X86Insn::X86_INS_ROR as u32;
pub(in crate::systems::pattern_generator) const INS_SAL: u32 = X86Insn::X86_INS_SAL as u32;
pub(in crate::systems::pattern_generator) const INS_SAR: u32 = X86Insn::X86_INS_SAR as u32;
pub(in crate::systems::pattern_generator) const INS_SETE: u32 = X86Insn::X86_INS_SETE as u32;
pub(in crate::systems::pattern_generator) const INS_SHL: u32 = X86Insn::X86_INS_SHL as u32;
pub(in crate::systems::pattern_generator) const INS_SHR: u32 = X86Insn::X86_INS_SHR as u32;
pub(in crate::systems::pattern_generator) const INS_SUB: u32 = X86Insn::X86_INS_SUB as u32;
pub(in crate::systems::pattern_generator) const INS_SUBSD: u32 = X86Insn::X86_INS_SUBSD as u32;
pub(in crate::systems::pattern_generator) const INS_SUBSS: u32 = X86Insn::X86_INS_SUBSS as u32;
pub(in crate::systems::pattern_generator) const INS_TEST: u32 = X86Insn::X86_INS_TEST as u32;
pub(in crate::systems::pattern_generator) const INS_UCOMISD: u32 = X86Insn::X86_INS_UCOMISD as u32;
pub(in crate::systems::pattern_generator) const INS_UCOMISS: u32 = X86Insn::X86_INS_UCOMISS as u32;
pub(in crate::systems::pattern_generator) const INS_XADD: u32 = X86Insn::X86_INS_XADD as u32;
pub(in crate::systems::pattern_generator) const INS_XCHG: u32 = X86Insn::X86_INS_XCHG as u32;
pub(in crate::systems::pattern_generator) const INS_XOR: u32 = X86Insn::X86_INS_XOR as u32;
pub(in crate::systems::pattern_generator) const INS_XORPD: u32 = X86Insn::X86_INS_XORPD as u32;
pub(in crate::systems::pattern_generator) const INS_XORPS: u32 = X86Insn::X86_INS_XORPS as u32;

/// One operand of a decoded instruction (`Copy`, zero heap allocations).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::systems::pattern_generator) enum Op {
    /// A general-purpose, SSE, or segment register (`X86Reg` id).
    Reg(RegId),
    /// An immediate integer constant.
    Imm(i64),
    /// A RIP-relative memory operand resolved to its target virtual address.
    RipMem {
        /// Resolved target virtual address.
        target: u64,
        /// Memory access size in bytes.
        size: u8,
    },
    /// A base/index/scale/displacement memory operand (`REG_INVALID` when absent).
    Mem {
        /// Base register ID (`REG_INVALID` if none).
        base: RegId,
        /// Index register ID (`REG_INVALID` if none).
        index: RegId,
        /// Index scale factor (1, 2, 4, or 8).
        scale: i32,
        /// Signed byte displacement.
        disp: i64,
        /// Memory access size in bytes.
        size: u8,
        /// Segment override register ID (`REG_INVALID` if none).
        segment: RegId,
    },
    /// Any other operand represented by an FNV-1a 64-bit hash of its lowercased operand text.
    Other(u64),
}

/// One decoded x86-64 instruction with its address, byte length, Capstone mnemonic ID, prefix, and operands.
#[derive(Debug, Clone)]
pub struct DecodedInsn {
    /// Virtual address of the instruction.
    pub(in crate::systems::pattern_generator) address: u64,
    /// Encoded instruction length in bytes.
    pub(in crate::systems::pattern_generator) len: usize,
    /// Capstone `X86Insn` numeric identifier.
    pub(in crate::systems::pattern_generator) mnemonic: u32,
    /// Capstone `x86.prefix()[0]` byte (`0` for normal, `PREFIX_LOCK` for `lock`, `REP`/`REPNE` for string ops).
    pub(in crate::systems::pattern_generator) prefix0: u8,
    /// Decoded operand list.
    pub(in crate::systems::pattern_generator) ops: Vec<Op>,
}

impl DecodedInsn {
    /// Returns the virtual address immediately following this instruction.
    pub(in crate::systems::pattern_generator) fn end(&self) -> u64 {
        self.address.wrapping_add(self.len as u64)
    }

    /// Returns `true` when this instruction has no `LOCK`/`REP` prefix and matches `id`.
    #[inline]
    pub(in crate::systems::pattern_generator) fn is_plain(&self, id: u32) -> bool {
        self.prefix0 == 0 && self.mnemonic == id
    }

    /// Returns `Some(mnemonic)` when this instruction has no `LOCK`/`REP` prefix.
    #[inline]
    pub(in crate::systems::pattern_generator) fn plain_mnemonic(&self) -> Option<u32> {
        (self.prefix0 == 0).then_some(self.mnemonic)
    }

    /// Returns `true` when this instruction has a `LOCK` prefix and matches `id`.
    #[inline]
    pub(in crate::systems::pattern_generator) fn is_lock(&self, id: u32) -> bool {
        self.prefix0 == PREFIX_LOCK && self.mnemonic == id
    }
}

fn fnv1a_lower(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        hash ^= u64::from(b.to_ascii_lowercase());
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Strips trailing `0xCC` (`int3`) and `0x90` (`nop`) alignment padding bytes.
pub(in crate::systems::pattern_generator) fn trim_padding(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && matches!(bytes[end - 1], 0xcc | 0x90) {
        end -= 1;
    }
    &bytes[..end]
}

/// Decodes `[address, address + size)` from `orig` into a sequence of [`DecodedInsn`]s.
pub(in crate::systems::pattern_generator) fn decode(
    orig: &OrigImage,
    address: u64,
    size: usize,
) -> Option<Vec<DecodedInsn>> {
    let raw_owned;
    let raw = match orig.slice_at(address, size) {
        Some(slice) => slice,
        None => {
            raw_owned = orig.read(address, size);
            &raw_owned
        }
    };
    let trimmed = trim_padding(raw);
    if trimmed.is_empty() {
        return None;
    }
    with_engine(|engine| {
        let Ok(insns) = engine.disasm_all(trimmed, address) else {
            return Ok(None);
        };
        let mut out = Vec::with_capacity(insns.len());
        let mut covered = 0usize;
        for insn in insns.iter() {
            let mnemonic = insn.id().0;
            if mnemonic == X86Insn::X86_INS_INVALID as u32 {
                return Ok(None);
            }
            let Ok(detail) = engine.insn_detail(insn) else {
                return Ok(None);
            };
            let arch = detail.arch_detail();
            let Some(x86) = arch.x86() else {
                return Ok(None);
            };
            let prefix0 = x86.prefix()[0];
            let mut ops = Vec::with_capacity(4);
            for op in x86.operands() {
                let decoded = match op.op_type {
                    X86OperandType::Reg(reg) => Op::Reg(reg.0),
                    X86OperandType::Imm(imm) => Op::Imm(imm),
                    X86OperandType::Mem(mem) => {
                        let base = mem.base().0;
                        let index = mem.index().0;
                        let segment = mem.segment().0;
                        if base == REG_RIP && index == REG_INVALID && segment == REG_INVALID {
                            let target = insn
                                .address()
                                .wrapping_add(insn.bytes().len() as u64)
                                .wrapping_add(mem.disp() as u64);
                            Op::RipMem {
                                target,
                                size: op.size,
                            }
                        } else {
                            Op::Mem {
                                base,
                                index,
                                scale: mem.scale(),
                                disp: mem.disp(),
                                size: op.size,
                                segment,
                            }
                        }
                    }
                    _ => Op::Other(fnv1a_lower(insn.op_str().unwrap_or(""))),
                };
                ops.push(decoded);
            }
            covered += insn.bytes().len();
            out.push(DecodedInsn {
                address: insn.address(),
                len: insn.bytes().len(),
                mnemonic,
                prefix0,
                ops,
            });
        }
        if covered != trimmed.len() || out.is_empty() {
            return Ok(None);
        }
        Ok(Some(out))
    })
    .ok()
    .flatten()
}

/// Returns `true` when `va` falls in a read-only section of `orig`.
pub(in crate::systems::pattern_generator) fn is_code_va(orig: &OrigImage, va: u64) -> bool {
    va >= orig.image_base() && orig.section_of(va).is_some_and(|sec| !sec.writable)
}

/// Returns `true` when `va` falls in any mapped section of `orig`.
pub(in crate::systems::pattern_generator) fn is_image_va(orig: &OrigImage, va: u64) -> bool {
    va >= orig.image_base() && orig.section_of(va).is_some()
}

/// Returns `true` when `op` is the register `reg`.
#[inline]
pub(in crate::systems::pattern_generator) fn reg_is(op: &Op, reg: RegId) -> bool {
    matches!(op, Op::Reg(r) if *r == reg)
}

/// Maps 32-bit GPR IDs to their parent 64-bit GPR IDs (since 32-bit writes zero-extend to 64-bit).
pub(in crate::systems::pattern_generator) fn reg32_to_64(reg: RegId) -> Option<RegId> {
    match reg {
        REG_EAX => Some(REG_RAX),
        REG_ECX => Some(REG_RCX),
        REG_EDX => Some(REG_RDX),
        REG_EBX => Some(REG_RBX),
        REG_ESI => Some(REG_RSI),
        REG_EDI => Some(REG_RDI),
        REG_EBP => Some(REG_RBP),
        REG_R8D => Some(REG_R8),
        REG_R9D => Some(REG_R9),
        REG_R10D => Some(REG_R10),
        REG_R11D => Some(REG_R11),
        REG_R12D => Some(REG_R12),
        REG_R13D => Some(REG_R13),
        REG_R14D => Some(REG_R14),
        REG_R15D => Some(REG_R15),
        _ => None,
    }
}

/// Extracts the immediate value when `op` is [`Op::Imm`].
#[inline]
pub(in crate::systems::pattern_generator) fn imm_of(op: &Op) -> Option<i64> {
    match op {
        Op::Imm(v) => Some(*v),
        _ => None,
    }
}

/// Formats a function symbol name (`FUN_<hex>`) for `address`.
pub(in crate::systems::pattern_generator) fn fn_name(address: u64) -> String {
    format!("FUN_{address:x}")
}

/// Formats a data symbol name (`DAT_<hex>`) for `va`.
pub(in crate::systems::pattern_generator) fn dat_name(va: u64) -> String {
    format!("DAT_{va:x}")
}

/// Formats a single-field helper struct declaration at `offset` bytes.
pub(in crate::systems::pattern_generator) fn make_struct_for_field(
    tag: &str,
    offset: u64,
    field_type: &str,
    field_name: &str,
) -> String {
    if offset == 0 {
        format!("struct {tag} {{ {field_type} {field_name}; }};")
    } else {
        format!("struct {tag} {{ char pad_0[{offset:#x}]; {field_type} {field_name}; }};")
    }
}

/// Maps a load instruction + destination register + memory width to its exact C++ scalar type.
pub(in crate::systems::pattern_generator) fn load_cpp_type(
    insn: &DecodedInsn,
    dst_reg: RegId,
    mem_size: u8,
) -> Option<&'static str> {
    if insn.prefix0 != 0 {
        return None;
    }
    match (insn.mnemonic, dst_reg, mem_size) {
        (INS_MOV, REG_RAX, 8) => Some("unsigned long long"),
        (INS_MOV, REG_EAX, 4) => Some("unsigned int"),
        (INS_MOV, REG_AX, 2) => Some("unsigned short"),
        (INS_MOV, REG_AL, 1) => Some("unsigned char"),
        (INS_MOVZX, REG_EAX | REG_RAX, 1) => Some("unsigned char"),
        (INS_MOVZX, REG_EAX | REG_RAX, 2) => Some("unsigned short"),
        (INS_MOVSX, REG_EAX | REG_RAX, 1) => Some("signed char"),
        (INS_MOVSX, REG_EAX | REG_RAX, 2) => Some("short"),
        (INS_MOVSXD, REG_RAX, 4) => Some("int"),
        (INS_MOVSS, REG_XMM0, 4) => Some("float"),
        (INS_MOVSD, REG_XMM0, 8) => Some("double"),
        _ => None,
    }
}

/// Maps a store instruction + source arg register + memory width to its exact C++ scalar type.
pub(in crate::systems::pattern_generator) fn store_cpp_type(
    insn: &DecodedInsn,
    src_reg: RegId,
    mem_size: u8,
    arg_pos: u8,
) -> Option<&'static str> {
    if insn.prefix0 != 0 {
        return None;
    }
    match (arg_pos, insn.mnemonic, src_reg, mem_size) {
        (1, INS_MOV, REG_RCX, 8) | (2, INS_MOV, REG_RDX, 8) => Some("unsigned long long"),
        (1, INS_MOV, REG_ECX, 4) | (2, INS_MOV, REG_EDX, 4) => Some("unsigned int"),
        (1, INS_MOV, REG_CX, 2) | (2, INS_MOV, REG_DX, 2) => Some("unsigned short"),
        (1, INS_MOV, REG_CL, 1) | (2, INS_MOV, REG_DL, 1) => Some("unsigned char"),
        (1, INS_MOVSS, REG_XMM0, 4) | (2, INS_MOVSS, REG_XMM1, 4) => Some("float"),
        (1, INS_MOVSD, REG_XMM0, 8) | (2, INS_MOVSD, REG_XMM1, 8) => Some("double"),
        _ => None,
    }
}
