//! Compact pre-decoded x86-64 intermediate representation for `FastVM`.

use crate::engines::emulator::core::fast_hash::FastMap;

/// Sentinel index meaning a direct jump/call target lies outside the decoded function.
pub(in crate::engines::emulator::fast_vm) const TARGET_OUTSIDE: u32 = u32::MAX;

/// Register operand encoding: `0..=15` for low GPRs (`RAX..R15`), `16..=19` for high 8-bit
/// legacy registers (`AH=16`, `CH=17`, `DH=18`, `BH=19`), or `0..=15` for XMMs (`XMM0..XMM15`).
pub(in crate::engines::emulator::fast_vm) const REG_NONE: u8 = 0xff;
pub(in crate::engines::emulator::fast_vm) const REG_RIP: u8 = 0xfe;

/// Pre-parsed x86-64 effective address `[base + index * scale + disp]`.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::engines::emulator::fast_vm) struct MemAddr {
    /// `0..=15` for GPR, `REG_RIP` for RIP-relative (absolute VA already in `disp`), or `REG_NONE`.
    pub(in crate::engines::emulator::fast_vm) base: u8,
    /// `0..=15` for index GPR, or `REG_NONE`.
    pub(in crate::engines::emulator::fast_vm) index: u8,
    /// Scale shift (`0` = ×1, `1` = ×2, `2` = ×4, `3` = ×8).
    pub(in crate::engines::emulator::fast_vm) scale_shift: u8,
    /// `true` when 32-bit address-size override (`0x67`) truncates the effective address.
    pub(in crate::engines::emulator::fast_vm) addr32: bool,
    /// `true` when the memory operand carries a `GS:` segment override (adds `TEB_BASE`).
    pub(in crate::engines::emulator::fast_vm) gs_seg: bool,
    /// Signed 64-bit displacement (or absolute VA when `base == REG_RIP`).
    pub(in crate::engines::emulator::fast_vm) disp: i64,
}

/// Decoded operand (fits in 16 bytes, `Copy`).
#[derive(Debug, Clone, Copy)]
pub(in crate::engines::emulator::fast_vm) enum Operand {
    None,
    /// General-purpose register (`reg`: `0..=15` or `16..=19` for `AH..BH`, `width`: 1/2/4/8).
    Reg {
        reg: u8,
        width: u8,
    },
    /// XMM vector register (`0..=15`).
    Xmm(u8),
    /// Memory operand with byte access width (`1/2/4/8/16`).
    Mem {
        addr: MemAddr,
        width: u8,
    },
    /// Immediate integer (zero- or sign-extended to 64 bits according to x86-64 semantics).
    Imm(u64),
}

/// x86-64 condition code for `Jcc`, `CMOVcc`, and `SETcc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(in crate::engines::emulator::fast_vm) enum CondCode {
    O = 0,
    No = 1,
    B = 2,
    Ae = 3,
    E = 4,
    Ne = 5,
    Be = 6,
    A = 7,
    S = 8,
    Ns = 9,
    P = 10,
    Np = 11,
    L = 12,
    Ge = 13,
    Le = 14,
    G = 15,
}

/// Operation kind for one pre-decoded x86-64 instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::engines::emulator::fast_vm) enum Op {
    // Data movement & stack
    Nop,
    Mov,
    Movzx,
    Movsx,
    Lea,
    Xchg,
    Bswap,
    Cbw,
    Cwde,
    Cdqe,
    Cwd,
    Cdq,
    Cqo,
    Push,
    Pop,
    Pushfq,
    Popfq,
    Leave,

    // Core integer ALU
    Add,
    Adc,
    Sub,
    Sbb,
    Inc,
    Dec,
    Neg,
    Not,
    And,
    Or,
    Xor,
    Cmp,
    Test,
    Shl,
    Shr,
    Sar,
    Rol,
    Ror,
    Shld,
    Shrd,
    Imul1,
    Imul2,
    Imul3,
    Mul1,
    Idiv,
    Div,

    // Bit & flag ops
    Bt,
    Bts,
    Btr,
    Btc,
    Bsf,
    Bsr,
    Popcnt,
    Cmov(CondCode),
    Setcc(CondCode),
    Clc,
    Stc,
    Cmc,
    Cld,
    Std,
    Sahf,
    Lahf,

    // Atomic / lock ops (single-threaded VM: identical semantics + exact flags)
    Xadd,
    Cmpxchg,

    // String ops (`rep` flag in `FastInsn::aux`)
    Stos,
    Movs,

    // Control flow (terminates a dynamic basic block)
    JmpDirect,
    JmpIndirect,
    Jcc(CondCode),
    Jrcxz,
    Loop,
    Loope,
    Loopne,
    CallDirect,
    CallIndirect,
    Ret,
    Int3,
    Ud2,

    // SSE / SSE2 / SSSE3 / SSE4.1 data movement & shuffles
    Movss,
    Movsd,
    Movaps,
    Movups,
    Movdqa,
    Movdqu,
    Movd,
    Movq,
    Movlps,
    Movhps,
    Movlhps,
    Movhlps,
    Shufps,
    Shufpd,
    Pshufd,
    Pshuflw,
    Pshufhw,
    Pshufb,
    Unpcklps,
    Unpckhps,
    Unpcklpd,
    Unpckhpd,
    Punpcklbw,
    Punpcklwd,
    Punpckldq,
    Punpcklqdq,
    Punpckhbw,
    Punpckhwd,
    Punpckhdq,
    Punpckhqdq,
    Movmskps,
    Movmskpd,
    Pmovmskb,
    Pextr,
    Pinsr,
    Insertps,
    Extractps,
    Pmovzx,
    Pmovsx,
    Packsswb,
    Packuswb,
    Packssdw,
    Packusdw,
    Palignr,

    // Scalar & packed floating-point arithmetic
    Addss,
    Subss,
    Mulss,
    Divss,
    Sqrtss,
    Minss,
    Maxss,
    Addsd,
    Subsd,
    Mulsd,
    Divsd,
    Sqrtsd,
    Minsd,
    Maxsd,
    Addps,
    Subps,
    Mulps,
    Divps,
    Sqrtps,
    Minps,
    Maxps,
    Addpd,
    Subpd,
    Mulpd,
    Divpd,
    Sqrtpd,
    Minpd,
    Maxpd,
    Andps,
    Andnps,
    Orps,
    Xorps,
    Comiss,
    Ucomiss,
    Comisd,
    Ucomisd,
    Cmpss,
    Cmpsd,
    Cmpps,
    Cmppd,
    Roundss,
    Roundsd,
    Roundps,
    Roundpd,
    Dpps,

    // Conversions & MXCSR
    Cvtsi2ss,
    Cvtsi2sd,
    Cvtss2si,
    Cvttss2si,
    Cvtsd2si,
    Cvttsd2si,
    Cvtss2sd,
    Cvtsd2ss,
    Cvtdq2ps,
    Cvtps2dq,
    Cvttps2dq,
    Cvtdq2pd,
    Cvtps2pd,
    Cvtpd2ps,
    Cvtpd2dq,
    Cvttpd2dq,
    Ldmxcsr,
    Stmxcsr,

    // Packed SSE2/SSE4 integer arithmetic
    Paddb,
    Paddw,
    Paddd,
    Paddq,
    Psubb,
    Psubw,
    Psubd,
    Psubq,
    Pmullw,
    Pmulld,
    Pmuludq,
    Pmuldq,
    Pmulhw,
    Pmulhuw,
    Psllw,
    Pslld,
    Psllq,
    Pslldq,
    Psrlw,
    Psrld,
    Psrlq,
    Psrldq,
    Psraw,
    Psrad,
    Pcmpeqb,
    Pcmpeqw,
    Pcmpeqd,
    Pcmpeqq,
    Pcmpgtb,
    Pcmpgtw,
    Pcmpgtd,
    Pminub,
    Pmaxub,
    Pminsw,
    Pmaxsw,
    Pminsd,
    Pmaxsd,
    Pminud,
    Pmaxud,
    Ptest,
}

/// Execution dispatch group precomputed once per instruction at decode time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(in crate::engines::emulator::fast_vm) enum OpGroup {
    Control,
    IntCore,
    IntExt,
    SseFp,
    SseInt,
}

/// One pre-decoded x86-64 instruction inside a [`CompiledCode`].
#[derive(Debug, Clone, Copy)]
pub(in crate::engines::emulator::fast_vm) struct FastInsn {
    /// Virtual address of this instruction.
    pub(in crate::engines::emulator::fast_vm) va: u64,
    /// Instruction byte length (`1..=15`).
    pub(in crate::engines::emulator::fast_vm) len: u8,
    /// Auxiliary flag/imm byte (`rep` prefix for string ops, widths for pmovzx/pextr).
    pub(in crate::engines::emulator::fast_vm) aux: u8,
    /// Precomputed executor family (`Control`, `IntCore`, `IntExt`, `SseFp`, `SseInt`).
    pub(in crate::engines::emulator::fast_vm) group: OpGroup,
    /// Operation code.
    pub(in crate::engines::emulator::fast_vm) op: Op,
    /// Pre-resolved intra-function instruction index for direct branches/calls, or [`TARGET_OUTSIDE`].
    pub(in crate::engines::emulator::fast_vm) target_idx: u32,
    /// Byte span from this instruction to the end of its dynamic basic block (for `covered` & `last_recomp_block`).
    pub(in crate::engines::emulator::fast_vm) block_bytes: u32,
    /// Destination (or first) operand.
    pub(in crate::engines::emulator::fast_vm) dst: Operand,
    /// Source (or second) operand.
    pub(in crate::engines::emulator::fast_vm) src: Operand,
    /// Optional third operand (`imul3`, `shld`, `shrd`, `shufps`, `cmpss`, etc.).
    pub(in crate::engines::emulator::fast_vm) src2: Operand,
}

/// Result of pre-decoding one function's code range(s) for `FastVM`.
#[derive(Debug)]
pub(in crate::engines::emulator) enum CompiledProgram {
    /// Every instruction in the function is natively supported by `FastVM`.
    Ready(CompiledCode),
    /// At least one instruction requires Unicorn fallback.
    Unsupported,
}

/// Pre-decoded straight-line instruction array with O(1) VA lookup for indirect jumps and returns.
#[derive(Debug)]
pub(in crate::engines::emulator) struct CompiledCode {
    pub(in crate::engines::emulator::fast_vm) insns: Vec<FastInsn>,
    pub(in crate::engines::emulator::fast_vm) va_to_idx: FastMap<u64, u32>,
}

impl CompiledCode {
    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn index_of(&self, va: u64) -> Option<usize> {
        self.va_to_idx.get(&va).map(|&idx| idx as usize)
    }
}
