//! Dynamic per-function MSVC 14.43 x64 codegen pre-hints derived directly from decoded
//! `iced-x86` instructions and listing/pseudo-C signatures.
//!
//! Injects ONLY the 1–4 idioms actually present in the target function instead of bloating
//! every prompt with generic static rules.

use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind};

use crate::engines::binary::orig_image::OrigImage;

/// Inspects the target function's bytes, listing, and pseudo-C and returns a concise
/// `# Targeted MSVC 14.43 Hints` section (or empty string when no specialized idiom fires).
pub fn dynamic_msvc_pre_hints(
    orig: &OrigImage,
    address: u64,
    size: usize,
    listing: &str,
    pseudo: &str,
) -> String {
    if size == 0 {
        return String::new();
    }
    let bytes = orig.read(address, size.min(16_384));
    let mut decoder = Decoder::with_ip(64, &bytes, address, DecoderOptions::NONE);

    let mut has_sqrtss = false;
    let mut has_sqrtsd = false;
    let mut has_minmax_ss = false;
    let mut has_ucomis = false;
    let mut has_jp = false;
    let mut has_xorps_mem = false;
    let mut has_lock_atomic = false;
    let mut has_imul32 = false;
    let mut has_back_branch = false;
    let mut has_indirect_jmp = false;
    let mut has_gs_tls = false;

    while decoder.can_decode() {
        let insn = decoder.decode();
        if insn.is_invalid() {
            break;
        }
        let m = insn.mnemonic();
        if insn.has_lock_prefix()
            && matches!(
                m,
                Mnemonic::Xadd
                    | Mnemonic::Cmpxchg
                    | Mnemonic::Add
                    | Mnemonic::Sub
                    | Mnemonic::Inc
                    | Mnemonic::Dec
            )
        {
            has_lock_atomic = true;
        }
        if insn.segment_prefix() == iced_x86::Register::GS {
            has_gs_tls = true;
        }
        match m {
            Mnemonic::Sqrtss => has_sqrtss = true,
            Mnemonic::Sqrtsd => has_sqrtsd = true,
            Mnemonic::Maxss | Mnemonic::Minss => has_minmax_ss = true,
            Mnemonic::Ucomiss | Mnemonic::Ucomisd | Mnemonic::Comiss | Mnemonic::Comisd => {
                has_ucomis = true;
            }
            Mnemonic::Jp | Mnemonic::Jnp => has_jp = true,
            Mnemonic::Xorps | Mnemonic::Andps | Mnemonic::Xorpd | Mnemonic::Andpd => {
                if insn.op_count() >= 2 && insn.op1_kind() == OpKind::Memory {
                    has_xorps_mem = true;
                }
            }
            Mnemonic::Imul => {
                if insn.op_count() >= 1
                    && insn.op0_kind() == OpKind::Register
                    && insn.op0_register().size() == 4
                {
                    has_imul32 = true;
                }
            }
            Mnemonic::Jmp
                if insn.op_count() >= 1
                    && matches!(insn.op0_kind(), OpKind::Register | OpKind::Memory) =>
            {
                has_indirect_jmp = true;
            }
            _ => {}
        }
        if insn.is_jcc_short_or_near() || insn.is_jmp_short_or_near() {
            let tgt = insn.near_branch_target();
            if tgt >= address && tgt < insn.ip() {
                has_back_branch = true;
            }
        }
    }

    let mut hints: Vec<&'static str> = Vec::new();
    if has_sqrtss && !listing.contains("141a02638") && !pseudo.contains("141a02638") {
        hints.push("- Inline `sqrtss` (no CRT `sqrtf` fallback): use `sqrtSS(x)` from `engine/engine.h`, not `sqrtf(x)`.");
    }
    if has_sqrtsd {
        hints.push("- Inline `sqrtsd`: match double-precision square root (`_mm_cvtss_f32` / `_mm_cvtsd_f64(_mm_sqrt_sd(...))`) if CRT `sqrt` is not called.");
    }
    if has_minmax_ss {
        hints.push("- Scalar `maxss`/`minss`: use `fmaxSS`/`fminSS` from `engine/engine.h` with matching operand order (second operand wins on NaN).");
    }
    if has_ucomis && has_jp {
        hints.push("- NaN parity branch (`ucomis*` + `jp`/`jnp`): preserve exact comparison polarity (`!(a >= b)` vs `a < b`).");
    }
    if has_xorps_mem {
        hints.push("- SSE sign/mask op (`xorps`/`andps` with `.rdata` constant): corresponds to unary `-x` or `fabsf(x)` — match exact float constant.");
    }
    if has_lock_atomic {
        hints.push("- Atomic `lock` instruction: use `_InterlockedExchangeAdd` / `_InterlockedIncrement` / `_InterlockedDecrement` (RefCount release checks `== 1` before calling virtual destructor).");
    }
    if listing.contains("140141280") || pseudo.contains("140141280") {
        hints.push("- Calls `FUN_140141280` (`RStringB` interned string pool): declare parameter 2 as `const char**` (pointer-to-pointer, not `void*`) so emulator stack writes stay 8-byte bounded.");
    }
    if has_gs_tls {
        hints.push("- Thread-safe static init (`gs:[0x58]` + `_Init_thread_header`/`_Init_thread_footer`): write a normal function-local `static` variable or explicit `_Init_thread_*` guard.");
    }
    if has_imul32 && has_back_branch {
        hints.push("- 32-bit `imul` inside loop: use `unsigned int` for strided index arithmetic so MSVC `/O2` does not widen the induction variable to 64-bit.");
    }
    if has_indirect_jmp {
        hints.push("- Indirect jump table (`jmp reg/mem`): reconstruct as a C++ `switch` over the exact case values.");
    }
    if hints.is_empty() {
        return String::new();
    }
    hints.truncate(5);
    format!("# Targeted MSVC 14.43 Hints\n\n{}", hints.join("\n"))
}
