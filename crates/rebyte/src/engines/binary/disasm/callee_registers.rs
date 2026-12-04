//! Static proof of Win64 volatile registers preserved across pure-leaf direct callees.

use std::collections::{BTreeSet, HashMap, HashSet};

use capstone::arch::x86::X86Reg;
use capstone::{Capstone, Insn, RegId};

use super::control_flow::is_conditional_jump;
use super::engine::{branch_target, read_orig_bytes, with_engine};
use crate::engines::binary::orig_image::OrigImage;

/// Non-return Win64 volatile bitmask flag for `rcx`.
pub const VOL_RCX: u16 = 1 << 0;
/// Non-return Win64 volatile bitmask flag for `rdx`.
pub const VOL_RDX: u16 = 1 << 1;
/// Non-return Win64 volatile bitmask flag for `r8`.
pub const VOL_R8: u16 = 1 << 2;
/// Non-return Win64 volatile bitmask flag for `r9`.
pub const VOL_R9: u16 = 1 << 3;
/// Non-return Win64 volatile bitmask flag for `r10`.
pub const VOL_R10: u16 = 1 << 4;
/// Non-return Win64 volatile bitmask flag for `r11`.
pub const VOL_R11: u16 = 1 << 5;
/// Non-return Win64 volatile bitmask flag for `xmm1`.
pub const VOL_XMM1: u16 = 1 << 6;
/// Non-return Win64 volatile bitmask flag for `xmm2`.
pub const VOL_XMM2: u16 = 1 << 7;
/// Non-return Win64 volatile bitmask flag for `xmm3`.
pub const VOL_XMM3: u16 = 1 << 8;
/// Non-return Win64 volatile bitmask flag for `xmm4`.
pub const VOL_XMM4: u16 = 1 << 9;
/// Non-return Win64 volatile bitmask flag for `xmm5`.
pub const VOL_XMM5: u16 = 1 << 10;
/// Bitmask covering all tracked non-return Win64 volatile registers.
pub const VOL_ALL: u16 = (1 << 11) - 1;

fn volatile_reg_bit(reg: RegId) -> Option<u16> {
    match u32::from(reg.0) {
        X86Reg::X86_REG_RCX
        | X86Reg::X86_REG_ECX
        | X86Reg::X86_REG_CX
        | X86Reg::X86_REG_CL
        | X86Reg::X86_REG_CH => Some(VOL_RCX),
        X86Reg::X86_REG_RDX
        | X86Reg::X86_REG_EDX
        | X86Reg::X86_REG_DX
        | X86Reg::X86_REG_DL
        | X86Reg::X86_REG_DH => Some(VOL_RDX),
        X86Reg::X86_REG_R8 | X86Reg::X86_REG_R8D | X86Reg::X86_REG_R8W | X86Reg::X86_REG_R8B => {
            Some(VOL_R8)
        }
        X86Reg::X86_REG_R9 | X86Reg::X86_REG_R9D | X86Reg::X86_REG_R9W | X86Reg::X86_REG_R9B => {
            Some(VOL_R9)
        }
        X86Reg::X86_REG_R10
        | X86Reg::X86_REG_R10D
        | X86Reg::X86_REG_R10W
        | X86Reg::X86_REG_R10B => Some(VOL_R10),
        X86Reg::X86_REG_R11
        | X86Reg::X86_REG_R11D
        | X86Reg::X86_REG_R11W
        | X86Reg::X86_REG_R11B => Some(VOL_R11),
        X86Reg::X86_REG_XMM1 | X86Reg::X86_REG_YMM1 | X86Reg::X86_REG_ZMM1 => Some(VOL_XMM1),
        X86Reg::X86_REG_XMM2 | X86Reg::X86_REG_YMM2 | X86Reg::X86_REG_ZMM2 => Some(VOL_XMM2),
        X86Reg::X86_REG_XMM3 | X86Reg::X86_REG_YMM3 | X86Reg::X86_REG_ZMM3 => Some(VOL_XMM3),
        X86Reg::X86_REG_XMM4 | X86Reg::X86_REG_YMM4 | X86Reg::X86_REG_ZMM4 => Some(VOL_XMM4),
        X86Reg::X86_REG_XMM5 | X86Reg::X86_REG_YMM5 | X86Reg::X86_REG_ZMM5 => Some(VOL_XMM5),
        _ => None,
    }
}

/// Conservatively proves which non-return Win64 volatile registers are never written on
/// any execution path of a pure-leaf callee at `target`. Returns `0` on any `call`,
/// indirect jump, out-of-window branch, decode error, or missing `ret`.
fn analyze_leaf_preserved(engine: &Capstone, orig: &OrigImage, target: u64) -> u16 {
    if let Some(cached) = orig.cached_leaf_preserved(target) {
        return cached;
    }
    let mask = analyze_leaf_preserved_uncached(engine, orig, target);
    orig.cache_leaf_preserved(target, mask);
    mask
}

fn analyze_leaf_preserved_uncached(engine: &Capstone, orig: &OrigImage, target: u64) -> u16 {
    const MAX_CALLEE_BYTES: usize = 4096;

    let Some(section) = orig.section_of(target) else {
        return 0;
    };
    if section.writable {
        return 0;
    }
    let sec_end = section.start.saturating_add(section.size);
    let win_end = target.saturating_add(MAX_CALLEE_BYTES as u64).min(sec_end);
    if win_end <= target {
        return 0;
    }
    let win_len = (win_end - target) as usize;
    if let Some(slice) = orig.slice_at(target, win_len) {
        analyze_leaf_bytes(engine, target, win_end, slice)
    } else {
        let mut stack_buf = [0u8; MAX_CALLEE_BYTES];
        let out = &mut stack_buf[..win_len];
        orig.read_into(target, out);
        analyze_leaf_bytes(engine, target, win_end, out)
    }
}

fn analyze_leaf_bytes(engine: &Capstone, target: u64, win_end: u64, buf: &[u8]) -> u16 {
    const MAX_CALLEE_INSNS: usize = 512;

    let mut worklist = vec![target];
    let mut visited = HashSet::new();
    let mut mask = VOL_ALL;
    let mut saw_ret = false;
    let mut insns_seen = 0usize;

    while let Some(mut pc) = worklist.pop() {
        loop {
            if !visited.insert(pc) {
                break;
            }
            insns_seen += 1;
            if insns_seen > MAX_CALLEE_INSNS || pc < target || pc >= win_end {
                return 0;
            }
            let off = (pc - target) as usize;
            let slice = &buf[off..(off + 15).min(buf.len())];
            let Ok(decoded) = engine.disasm_count(slice, pc, 1) else {
                return 0;
            };
            let Some(insn) = decoded.iter().next() else {
                return 0;
            };
            let len = insn.bytes().len() as u64;
            if len == 0 {
                return 0;
            }
            let next_pc = pc.wrapping_add(len);
            let mnem = insn.mnemonic().unwrap_or("");
            if matches!(
                mnem,
                "call" | "int" | "int3" | "into" | "ud2" | "hlt" | "syscall" | "sysenter" | "cpuid"
            ) || mnem.starts_with("xrstor")
                || mnem.starts_with("fxrstor")
            {
                return 0;
            }
            if mnem == "vzeroall" || mnem == "vzeroupper" {
                mask &= !(VOL_XMM1 | VOL_XMM2 | VOL_XMM3 | VOL_XMM4 | VOL_XMM5);
            }
            if mnem.starts_with("rep") {
                mask &= !VOL_RCX;
            }
            let Ok(detail) = engine.insn_detail(insn) else {
                return 0;
            };
            for &reg in detail.regs_write() {
                if reg.0 == 0 || u32::from(reg.0) >= X86Reg::X86_REG_ENDING {
                    return 0;
                }
                if let Some(bit) = volatile_reg_bit(reg) {
                    mask &= !bit;
                }
            }
            if mask == 0 {
                return 0;
            }
            if mnem == "ret" || mnem == "retn" {
                saw_ret = true;
                break;
            }
            if mnem == "jmp" {
                let Some(dest) = branch_target(engine, insn) else {
                    return 0;
                };
                let dest = dest as u64;
                if dest < target || dest >= win_end {
                    return 0;
                }
                worklist.push(dest);
                break;
            }
            if is_conditional_jump(mnem) {
                let Some(dest) = branch_target(engine, insn) else {
                    return 0;
                };
                let dest = dest as u64;
                if dest < target || dest >= win_end {
                    return 0;
                }
                worklist.push(dest);
            }
            pc = next_pc;
        }
    }
    if saw_ret { mask } else { 0 }
}

pub(super) fn callee_preserved_volatiles_from_insns(
    engine: &Capstone,
    orig: &OrigImage,
    address: u64,
    size: usize,
    probes: &[u64],
    insns: &[Insn<'_>],
) -> HashMap<u64, u16> {
    let end = address.saturating_add(size as u64);
    let mut targets = BTreeSet::new();
    for instruction in insns {
        if instruction.mnemonic() == Some("call")
            && let Some(raw_target) = branch_target(engine, instruction)
        {
            let target = raw_target as u64;
            if !(address..end).contains(&target) && !probes.contains(&target) {
                targets.insert(target);
            }
        }
    }
    let mut out = HashMap::new();
    for target in targets {
        let mask = analyze_leaf_preserved(engine, orig, target);
        if mask != 0 {
            out.insert(target, mask);
        }
    }
    out
}

/// For every direct `call` target of `[address, address + size)` (excluding `probes` and
/// self-calls), computes the bitmask of Win64 non-return volatile registers that the callee
/// is statically proven never to write (for `/GL` LTCG register preservation).
pub fn callee_preserved_volatiles(
    orig: &OrigImage,
    address: u64,
    size: usize,
    probes: &[u64],
) -> Result<HashMap<u64, u16>, crate::Error> {
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        let insns = engine.disasm_all(&bytes, address)?;
        Ok(callee_preserved_volatiles_from_insns(
            engine, orig, address, size, probes, &insns,
        ))
    })
}
