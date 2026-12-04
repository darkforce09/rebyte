//! Read-only static triage classification for unreached instruction clusters in `rebyte waive inspect`.
//!
//! Diagnostic only: helps human reviewers separate genuine unreachable compiler patterns
//! (e.g. MSVC speculative devirtualization fallbacks, post-`ret` tail blocks, traps) from
//! likely reachable pointer-comparison branches. Never auto-waives or promotes verdicts.

use std::collections::HashSet;

use capstone::arch::x86::X86OperandType;
use capstone::prelude::*;
use capstone::{Capstone, Insn};

use super::control_flow::{base_lea_disp, is_conditional_jump};
use super::eh_skeleton::parse_eh_func_info;
use super::engine::{branch_target, read_orig_bytes, rip_target, with_engine};
use super::missed_proofs::Proofs;
use crate::engines::binary::constant_guard::{ConstantGuards, HandedObjects};
use crate::engines::binary::orig_image::OrigImage;

/// High-level triage classification for a contiguous cluster of unreached instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissedCategory {
    /// Unreachable indirect-call fallback after MSVC `/O2` speculative devirtualization on a `.rdata` vtable.
    MsvcDevirtFallback,
    /// Unreachable MSVC `_alloca` / `alloca` overflow clamp (`lea r, [x + 0xf]; cmp r, x; ja; mov r, 0x0ffffffffffffff0`)
    /// where `x` was zero-extended from 32 bits so `x + 0xf` can never wrap 64-bit unsigned arithmetic.
    MsvcAllocaOverflowClamp,
    /// Unreachable block past an unconditional `ret`/`jmp` with no in-function branch entering it.
    PostRetTailBlock,
    /// Compiler trap or alignment padding (`ud2`, `int3`, `nop`, `__fastfail` `int 0x29`).
    AlignmentOrTrap,
    /// Code behind a conditional jump that can only go the other way, because the register its
    /// compare tests holds one constant on every path there (proved by `constant_guard`).
    ConstantGuard,
    /// Code behind a jump that would need a pointer from the caller to be the address of one of
    /// the call's own locals: impossible while callers keep the calling convention.
    OwnFrameCompare,
    /// Code of an inlined array growth that runs only when the array already holds
    /// 2,147,483,647 elements.
    CountAtLimit,
    /// Code behind a jump that tests a local the function set to a constant and handed to no
    /// call: it runs only if a called function writes outside the object it was handed.
    KeptLocal,
    /// Likely reachable branch guarded by a base-relative `lea` or 64-bit pointer comparison.
    SelfRefPointerCompare,
    /// No high-confidence static pattern matched; requires manual review.
    NeedsManualReview,
}

impl MissedCategory {
    /// Short human-readable verdict tag printed by `rebyte waive inspect`.
    pub fn label(self) -> &'static str {
        match self {
            Self::MsvcDevirtFallback | Self::MsvcAllocaOverflowClamp | Self::AlignmentOrTrap => {
                "likely unreachable"
            }
            Self::ConstantGuard => "cannot run",
            Self::OwnFrameCompare => "cannot run for a conforming caller",
            Self::CountAtLimit => "cannot run below the largest count",
            Self::KeptLocal => "cannot run while calls write only into what they are handed",
            Self::PostRetTailBlock => "likely split candidate",
            Self::SelfRefPointerCompare => "likely reachable",
            Self::NeedsManualReview => "needs manual review",
        }
    }
}

/// Static triage diagnosis for one contiguous cluster of missed instructions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissedDiagnosis {
    pub start: u64,
    pub count: usize,
    pub category: MissedCategory,
    pub detail: String,
    pub suggested_reason: Option<String>,
}

fn is_trap_or_padding(insn: &Insn<'_>) -> bool {
    let mnem = insn.mnemonic().unwrap_or("");
    matches!(mnem, "int3" | "ud2" | "nop")
        || (mnem == "int" && insn.op_str().unwrap_or("").trim() == "0x29")
}

fn is_indirect_call_or_jmp(engine: &Capstone, insn: &Insn<'_>) -> bool {
    let mnem = insn.mnemonic().unwrap_or("");
    if mnem != "call" && mnem != "jmp" {
        return false;
    }
    if branch_target(engine, insn).is_some() {
        return false;
    }
    engine
        .insn_detail(insn)
        .ok()
        .and_then(|d| {
            let arch = d.arch_detail();
            let x86 = arch.x86()?;
            let op = x86.operands().next()?;
            Some(matches!(
                op.op_type,
                X86OperandType::Reg(_) | X86OperandType::Mem(_)
            ))
        })
        .unwrap_or(false)
}

fn is_64bit_ptr_cmp(engine: &Capstone, insn: &Insn<'_>) -> bool {
    if insn.mnemonic() != Some("cmp") {
        return false;
    }
    let Ok(detail) = engine.insn_detail(insn) else {
        return false;
    };
    let arch = detail.arch_detail();
    let Some(x86) = arch.x86() else {
        return false;
    };
    let ops: Vec<_> = x86.operands().collect();
    if ops.len() != 2 {
        return false;
    }
    let is_qword = |op: &capstone::arch::x86::X86Operand| match op.op_type {
        X86OperandType::Reg(_) => op.size == 8,
        X86OperandType::Mem(_) => op.size == 8,
        _ => false,
    };
    is_qword(&ops[0]) && is_qword(&ops[1])
}

fn detect_msvc_devirt(
    engine: &Capstone,
    list: &[Insn<'_>],
    lo: usize,
    hi: usize,
    has_rdata_lea: bool,
) -> Option<u64> {
    if !has_rdata_lea || hi <= lo || hi - lo > 3 {
        return None;
    }
    let mut saw_indirect = false;
    for insn in &list[lo..hi] {
        if is_indirect_call_or_jmp(engine, insn) {
            saw_indirect = true;
        } else if !matches!(
            insn.mnemonic().unwrap_or(""),
            "mov" | "lea" | "xor" | "movsxd" | "movzx"
        ) {
            return None;
        }
    }
    if !saw_indirect || lo == 0 {
        return None;
    }
    let cluster_addr = list[lo].address();
    let prev_mnem = list[lo - 1].mnemonic().unwrap_or("");
    let jumps_over = prev_mnem == "ret"
        || (prev_mnem == "jmp"
            && branch_target(engine, &list[lo - 1])
                .is_some_and(|t| t as u64 >= list[hi - 1].address()));
    if !jumps_over {
        return None;
    }
    let scan_lo = lo.saturating_sub(8);
    let jcc_idx = (scan_lo..lo).rev().find(|&i| {
        is_conditional_jump(list[i].mnemonic().unwrap_or(""))
            && branch_target(engine, &list[i]).is_some_and(|t| t as u64 == cluster_addr)
    })?;
    let has_cmp =
        (jcc_idx.saturating_sub(4)..jcc_idx).any(|i| list[i].mnemonic().unwrap_or("") == "cmp");
    if !has_cmp {
        return None;
    }
    let direct_target = ((jcc_idx + 1)..lo).find_map(|i| {
        if list[i].mnemonic().unwrap_or("") == "call" {
            branch_target(engine, &list[i]).map(|t| t as u64)
        } else {
            None
        }
    })?;
    Some(direct_target)
}

fn detect_msvc_alloca_clamp(engine: &Capstone, list: &[Insn<'_>], lo: usize, hi: usize) -> bool {
    if lo < 2 || hi <= lo || hi - lo > 2 {
        return false;
    }
    // Cluster must load the saturated `_alloca` clamp `0x0ffffffffffffff0` (Capstone prints 64-bit
    // immediate loads as `movabs`).
    let has_clamp_const = list[lo..hi].iter().any(|insn| {
        matches!(insn.mnemonic(), Some("mov" | "movabs"))
            && engine
                .insn_detail(insn)
                .ok()
                .and_then(|d| {
                    let arch = d.arch_detail();
                    let x86 = arch.x86()?;
                    let ops: Vec<_> = x86.operands().collect();
                    let X86OperandType::Imm(imm) = ops.get(1)?.op_type else {
                        return None;
                    };
                    Some(imm as u64 == 0x0fff_ffff_ffff_fff0)
                })
                .unwrap_or(false)
    });
    if !has_clamp_const {
        return false;
    }
    // Preceded immediately by `cmp r1, r2; ja <past_clamp>` after `lea r1, [r2 + 0xf]`.
    let jcc = &list[lo - 1];
    if jcc.mnemonic() != Some("ja") {
        return false;
    }
    let scan_lo = lo.saturating_sub(6);
    let has_cmp = (scan_lo..lo - 1).any(|i| list[i].mnemonic() == Some("cmp"));
    let has_lea_0xf = (scan_lo..lo - 1).any(|i| {
        list[i].mnemonic() == Some("lea")
            && base_lea_disp(engine, &list[i]).is_some_and(|disp| disp == 0xf)
    });
    has_cmp && has_lea_0xf
}

fn detect_self_ref_cmp(engine: &Capstone, list: &[Insn<'_>], lo: usize) -> Option<Option<i64>> {
    if lo == 0 {
        return None;
    }
    let cluster_addr = list[lo].address();
    let guard_jcc = if is_conditional_jump(list[lo - 1].mnemonic().unwrap_or("")) {
        Some(lo - 1)
    } else {
        (lo.saturating_sub(12)..lo).rev().find(|&i| {
            is_conditional_jump(list[i].mnemonic().unwrap_or(""))
                && branch_target(engine, &list[i]).is_some_and(|t| t as u64 == cluster_addr)
        })
    }?;
    let window = &list[guard_jcc.saturating_sub(6)..guard_jcc];
    let has_cmp = window.iter().any(|i| i.mnemonic().unwrap_or("") == "cmp");
    if !has_cmp {
        return None;
    }
    if let Some(disp) = window.iter().find_map(|i| base_lea_disp(engine, i)) {
        return Some(Some(disp));
    }
    if window.iter().any(|i| is_64bit_ptr_cmp(engine, i)) {
        return Some(None);
    }
    None
}

/// Classifies contiguous clusters of missed instruction addresses in `[address, address + size)`
/// from the game's code alone.
pub fn classify_missed(
    orig: &OrigImage,
    address: u64,
    size: usize,
    missed: &[u64],
) -> Result<Vec<MissedDiagnosis>, crate::Error> {
    classify_missed_with(orig, address, size, missed, &HandedObjects::default())
}

/// The same, with what our declarations say of the objects the function's calls are handed:
/// it adds the proof that code behind a test of a local no call was handed cannot run.
pub fn classify_missed_with(
    orig: &OrigImage,
    address: u64,
    size: usize,
    missed: &[u64],
    handed: &HandedObjects,
) -> Result<Vec<MissedDiagnosis>, crate::Error> {
    if missed.is_empty() {
        return Ok(Vec::new());
    }
    let missed_set: HashSet<u64> = missed.iter().copied().collect();
    let end = address.saturating_add(size as u64);
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        let insns = engine.disasm_all(&bytes, address)?;
        let list: &[Insn<'_>] = &insns;

        let mut in_fn_targets: HashSet<u64> = HashSet::new();
        let mut has_rdata_lea = false;
        for insn in list {
            let mnem = insn.mnemonic().unwrap_or("");
            if mnem != "call"
                && let Some(t) = branch_target(engine, insn)
            {
                let target = t as u64;
                if (address..end).contains(&target) {
                    in_fn_targets.insert(target);
                }
            }
            if mnem == "lea"
                && let Some(target) = rip_target(engine, insn)
                && orig.section_of(target).is_some_and(|sec| !sec.writable)
            {
                has_rdata_lea = true;
            }
        }

        // A `catch` block resumes inside its function at a place no jump shows, so the proof
        // of constant jumps is left out there.
        let resumes_inside =
            parse_eh_func_info(orig, address).is_some_and(|info| !info.try_blocks.is_empty());
        let proofs = if resumes_inside {
            None
        } else {
            ConstantGuards::analyze_with(&bytes, address, &|at| orig.constant_u32(at), Some(handed))
                .map(Proofs::of)
        };

        let mut clusters: Vec<(usize, usize)> = Vec::new();
        let mut i = 0;
        while i < list.len() {
            if missed_set.contains(&list[i].address()) {
                let lo = i;
                while i < list.len() && missed_set.contains(&list[i].address()) {
                    i += 1;
                }
                clusters.push((lo, i));
            } else {
                i += 1;
            }
        }

        let mut diagnoses = Vec::with_capacity(clusters.len());
        for (lo, hi) in clusters {
            let start = list[lo].address();
            let count = hi - lo;
            if list[lo..hi].iter().all(is_trap_or_padding) {
                diagnoses.push(MissedDiagnosis {
                    start,
                    count,
                    category: MissedCategory::AlignmentOrTrap,
                    detail: format!(
                        "compiler trap / alignment padding ({count} insn(s) at {start:#x})"
                    ),
                    suggested_reason: Some(
                        "unreachable compiler trap or alignment padding".to_string(),
                    ),
                });
                continue;
            }
            let addresses: Vec<u64> = list[lo..hi].iter().map(|insn| insn.address()).collect();
            if let Some(diagnosis) = proofs.as_ref().and_then(|known| known.diagnose(&addresses)) {
                diagnoses.push(diagnosis);
                continue;
            }
            if let Some(direct_target) = detect_msvc_devirt(engine, list, lo, hi, has_rdata_lea) {
                diagnoses.push(MissedDiagnosis {
                    start,
                    count,
                    category: MissedCategory::MsvcDevirtFallback,
                    detail: format!(
                        "MSVC speculative devirtualization fallback at {start:#x} (guarded by cmp + direct call {direct_target:#x} after .rdata vtable reference)"
                    ),
                    suggested_reason: Some(
                        "MSVC speculative devirtualization fallback on constant .rdata vtable"
                            .to_string(),
                    ),
                });
                continue;
            }
            if detect_msvc_alloca_clamp(engine, list, lo, hi) {
                diagnoses.push(MissedDiagnosis {
                    start,
                    count,
                    category: MissedCategory::MsvcAllocaOverflowClamp,
                    detail: format!(
                        "MSVC `_alloca` 64-bit overflow clamp (`mov reg, 0x0ffffffffffffff0`) at {start:#x} after `lea [reg + 0xf]; cmp; ja`"
                    ),
                    suggested_reason: Some(
                        "unreachable MSVC _alloca 64-bit alignment overflow clamp".to_string(),
                    ),
                });
                continue;
            }
            if lo > 0
                && matches!(list[lo - 1].mnemonic().unwrap_or(""), "ret" | "jmp")
                && !list[lo..hi]
                    .iter()
                    .any(|insn| in_fn_targets.contains(&insn.address()))
            {
                let prev = list[lo - 1].mnemonic().unwrap_or("ret");
                diagnoses.push(MissedDiagnosis {
                    start,
                    count,
                    category: MissedCategory::PostRetTailBlock,
                    detail: format!(
                        "unreachable tail block ({count} insn(s) at {start:#x}) after `{prev}` with no in-function branch target (consider `rebyte split`)"
                    ),
                    suggested_reason: None,
                });
                continue;
            }
            if let Some(disp_opt) = detect_self_ref_cmp(engine, list, lo) {
                let detail = match disp_opt {
                    Some(disp) => format!(
                        "branch guarded by base-relative `lea [base + {disp:#x}]` comparison at {start:#x} (do not waive without proof)"
                    ),
                    None => format!(
                        "branch guarded by 64-bit pointer comparison at {start:#x} (do not waive without proof)"
                    ),
                };
                diagnoses.push(MissedDiagnosis {
                    start,
                    count,
                    category: MissedCategory::SelfRefPointerCompare,
                    detail,
                    suggested_reason: None,
                });
                continue;
            }
            diagnoses.push(MissedDiagnosis {
                start,
                count,
                category: MissedCategory::NeedsManualReview,
                detail: format!("{count} unreached instruction(s) starting at {start:#x}"),
                suggested_reason: None,
            });
        }
        Ok(diagnoses)
    })
}
