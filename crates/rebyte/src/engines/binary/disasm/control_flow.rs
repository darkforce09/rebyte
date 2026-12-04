//! Control-flow graph extraction for coverage-guided seeding and waiver inspection, and the
//! bytes of a function that can never execute.

use capstone::Insn;
use capstone::arch::x86::{X86OperandType, X86Reg};
use capstone::prelude::*;

use super::engine::{branch_target, read_orig_bytes, with_engine};
use super::seed_constants::collect_seed_constants_insn;
use crate::engines::binary::orig_image::OrigImage;

/// One conditional branch inside a function, with local constants extracted from the
/// instructions immediately leading up to it (for coverage-guided seeding).
#[derive(Debug, Clone)]
pub struct CondBranch {
    /// Offset of the `jcc` instruction from function entry.
    pub offset: u64,
    /// Offset of the fall-through instruction (`offset + insn.len()`).
    pub fallthrough: u64,
    /// Offset of the jump target from function entry. For a jump out of the function
    /// (`leaves`) it is the target's distance from the entry in wrapping arithmetic.
    pub target: u64,
    /// Whether the jump target lies outside the function (a conditional tail jump): no
    /// instruction of the function stands there, so only the fall-through side can be reached.
    pub leaves: bool,
    /// Integer immediates (and ±1 neighbours) seen in the few instructions before `jcc`.
    pub block_ints: Vec<i64>,
    /// Float32 constants loaded in the few instructions before `jcc`.
    pub block_floats: Vec<f64>,
    /// RIP-relative `lea` addresses seen in the few instructions before `jcc`.
    pub block_ptrs: Vec<u64>,
    /// Register-relative `lea reg, [base + disp]` displacements seen before `jcc`
    /// (e.g. `0x14` for inline `StaticArray` buffers compared against `*pData`).
    pub block_ptr_offsets: Vec<i64>,
    /// Whether the condition comes from an SSE float compare (`comiss`/`ucomiss`/`comisd`/`ucomisd`).
    pub is_float_cmp: bool,
    /// Bitmask immediate if preceded by `test reg/mem, imm`.
    pub bit_mask: Option<u64>,
}

impl CondBranch {
    /// Address of the jump target, for the function at `function`.
    pub fn target_va(&self, function: u64) -> u64 {
        function.wrapping_add(self.target)
    }

    /// The side no run has reached yet, as an offset of the function, where `is_reached` tells
    /// whether the instruction at an offset ran: the jump target while it is unreached, the
    /// fall-through otherwise. A jump out of the function has only its fall-through.
    pub fn side_to_reach(&self, is_reached: impl Fn(u64) -> bool) -> u64 {
        if self.leaves || is_reached(self.target) {
            self.fallthrough
        } else {
            self.target
        }
    }

    /// Whether a side of the branch is still unreached, by `is_reached` as in
    /// [`CondBranch::side_to_reach`].
    pub fn has_unreached_side(&self, is_reached: impl Fn(u64) -> bool) -> bool {
        !is_reached(self.fallthrough) || (!self.leaves && !is_reached(self.target))
    }
}

/// Extracts the non-zero signed displacement from a register-relative `lea reg, [base + disp]`
/// instruction (ignoring RIP-relative and indexed forms).
pub(super) fn base_lea_disp(engine: &Capstone, insn: &Insn<'_>) -> Option<i64> {
    const RIP_REG: RegId = RegId(X86Reg::X86_REG_RIP as u16);
    if insn.mnemonic() != Some("lea") {
        return None;
    }
    let detail = engine.insn_detail(insn).ok()?;
    for op in detail.arch_detail().x86()?.operands() {
        if let X86OperandType::Mem(mem) = op.op_type
            && mem.base() != RegId(0)
            && mem.base() != RIP_REG
            && mem.index() == RegId(0)
            && mem.disp() != 0
            && mem.disp().abs() <= 0x10_0000
        {
            return Some(mem.disp());
        }
    }
    None
}

/// Lightweight control-flow summary of a function for coverage-guided seeding and waiver inspection.
#[derive(Debug, Clone, Default)]
pub struct FunctionCfg {
    pub branches: Vec<CondBranch>,
    /// Offsets of indirect jump instructions (`jmp reg` / `jmp [mem]`) inside the function.
    pub indirect_jumps: Vec<u64>,
}

pub(super) fn is_conditional_jump(mnemonic: &str) -> bool {
    (mnemonic.starts_with('j') && mnemonic != "jmp") || mnemonic.starts_with("loop")
}

pub(super) fn function_cfg_from_insns(
    engine: &Capstone,
    orig: &OrigImage,
    address: u64,
    size: usize,
    raw_insns: &[Insn<'_>],
) -> FunctionCfg {
    let end = address + size as u64;
    let mut cfg = FunctionCfg::default();
    for (idx, insn) in raw_insns.iter().enumerate() {
        let mnem = insn.mnemonic().unwrap_or("");
        let off = insn.address() - address;
        if mnem == "jmp" {
            if branch_target(engine, insn).is_none() {
                cfg.indirect_jumps.push(off);
            }
            continue;
        }
        if !is_conditional_jump(mnem) {
            continue;
        }
        let Some(raw_target) = branch_target(engine, insn) else {
            continue;
        };
        let target_addr = raw_target as u64;
        let leaves = !(address..end).contains(&target_addr);
        let fallthrough_addr = insn.address() + insn.bytes().len() as u64;
        if !(address..end).contains(&fallthrough_addr) {
            continue;
        }
        let mut ints = std::collections::BTreeSet::new();
        let mut floats = Vec::new();
        let mut ptrs = std::collections::BTreeSet::new();
        let mut ptr_offsets = std::collections::BTreeSet::new();
        let mut is_float_cmp = false;
        let mut bit_mask = None;
        let mut shift_amount: Option<u32> = None;
        let lo = idx.saturating_sub(6);
        for prev in &raw_insns[lo..idx] {
            let pm = prev.mnemonic().unwrap_or("");
            if let Some(disp) = base_lea_disp(engine, prev) {
                ptr_offsets.insert(disp);
            }
            if matches!(
                pm,
                "comiss"
                    | "ucomiss"
                    | "comisd"
                    | "ucomisd"
                    | "vcomiss"
                    | "vucomiss"
                    | "vcomisd"
                    | "vucomisd"
            ) {
                is_float_cmp = true;
            }
            if matches!(pm, "sar" | "shr")
                && let Ok(detail) = engine.insn_detail(prev)
                && let Some(x86) = detail.arch_detail().x86()
            {
                for op in x86.operands() {
                    if let X86OperandType::Imm(raw) = op.op_type
                        && (1..=8).contains(&raw)
                    {
                        shift_amount = Some(raw as u32);
                    }
                }
            }
            if pm == "test"
                && let Ok(detail) = engine.insn_detail(prev)
                && let Some(x86) = detail.arch_detail().x86()
            {
                for op in x86.operands() {
                    if let X86OperandType::Imm(raw) = op.op_type
                        && raw > 0
                    {
                        bit_mask = Some(raw as u64);
                    }
                }
            }
            collect_seed_constants_insn(engine, orig, prev, &mut ints, &mut floats, &mut ptrs);
        }
        if let Some(sh) = shift_amount {
            let base_ints: Vec<i64> = ints.iter().copied().collect();
            for v in base_ints {
                if let Some(scaled) = v.checked_shl(sh) {
                    ints.insert(scaled);
                    if let Some(plus) = scaled.checked_add(1) {
                        ints.insert(plus);
                    }
                }
            }
        }
        floats.sort_by(f64::total_cmp);
        cfg.branches.push(CondBranch {
            offset: off,
            fallthrough: fallthrough_addr - address,
            target: target_addr.wrapping_sub(address),
            leaves,
            block_ints: ints.into_iter().collect(),
            block_floats: floats,
            block_ptrs: ptrs.into_iter().collect(),
            block_ptr_offsets: ptr_offsets.into_iter().collect(),
            is_float_cmp,
            bit_mask,
        });
    }
    cfg
}

/// Builds the [`FunctionCfg`] for `[address, address + size)`.
pub fn function_cfg(
    orig: &OrigImage,
    address: u64,
    size: usize,
) -> Result<FunctionCfg, crate::Error> {
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        let insns = engine.disasm_all(&bytes, address)?;
        Ok(function_cfg_from_insns(engine, orig, address, size, &insns))
    })
}

/// Offsets of the instructions of a function that can never execute: `nop`/`int3` padding and
/// `jmp`s that directly follow an unconditional `jmp` or `ret` (or more such dead bytes) and
/// that no direct branch of the function targets. A function with an indirect jump has none,
/// since its jump table could target any instruction.
pub(super) fn dead_padding_offsets(
    engine: &Capstone,
    address: u64,
    insns: &[Insn<'_>],
) -> std::collections::BTreeSet<u64> {
    let mut dead = std::collections::BTreeSet::new();
    let mut targets = std::collections::BTreeSet::new();
    for insn in insns {
        match (insn.mnemonic(), branch_target(engine, insn)) {
            (Some("jmp"), None) => return dead,
            (Some("call"), _) | (_, None) => {}
            (_, Some(target)) => {
                targets.insert(target as u64);
            }
        }
    }
    let mut after_end = false;
    for insn in insns {
        let mnemonic = insn.mnemonic().unwrap_or("");
        let is_dead = after_end
            && matches!(mnemonic, "nop" | "int3" | "jmp")
            && !targets.contains(&insn.address());
        if is_dead {
            dead.insert(insn.address() - address);
        } else {
            after_end = matches!(mnemonic, "jmp" | "ret" | "retf");
        }
    }
    dead
}
