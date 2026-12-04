//! Single-pass instruction offset, seed-constant and object-field extraction from orig functions.

use capstone::Insn;
use capstone::arch::x86::{X86OperandType, X86Reg};
use capstone::prelude::*;

use super::engine::{read_orig_bytes, rip_target, with_engine};
use crate::engines::binary::orig_image::OrigImage;

/// Instruction offsets together with the function's immediates, float constants,
/// and RIP-relative `lea` pointer targets, computed in a single disassembly pass.
#[derive(Debug, Clone, PartialEq)]
pub struct StartsAndSeedConstants {
    pub starts: Vec<u64>,
    pub ints: Vec<i64>,
    pub floats: Vec<f64>,
    pub ptrs: Vec<u64>,
}

pub(super) fn starts_and_seed_constants_from_insns(
    engine: &Capstone,
    orig: &OrigImage,
    address: u64,
    insns: &[Insn<'_>],
) -> StartsAndSeedConstants {
    let mut offsets = Vec::with_capacity(insns.len());
    let mut ints = std::collections::BTreeSet::new();
    let mut floats = Vec::new();
    let mut ptrs = std::collections::BTreeSet::new();
    for instruction in insns {
        offsets.push(instruction.address() - address);
        collect_seed_constants_insn(engine, orig, instruction, &mut ints, &mut floats, &mut ptrs);
    }
    floats.sort_by(f64::total_cmp);
    StartsAndSeedConstants {
        starts: offsets,
        ints: ints.into_iter().collect(),
        floats,
        ptrs: ptrs.into_iter().collect(),
    }
}

/// Computes instruction offsets and seed constants for `[address, address + size)` in one pass.
pub fn starts_and_seed_constants(
    orig: &OrigImage,
    address: u64,
    size: usize,
) -> Result<StartsAndSeedConstants, crate::Error> {
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        let insns = engine.disasm_all(&bytes, address)?;
        Ok(starts_and_seed_constants_from_insns(
            engine, orig, address, &insns,
        ))
    })
}

pub(super) fn collect_seed_constants_insn(
    engine: &Capstone,
    orig: &OrigImage,
    instruction: &Insn<'_>,
    ints: &mut std::collections::BTreeSet<i64>,
    floats: &mut Vec<f64>,
    ptrs: &mut std::collections::BTreeSet<u64>,
) {
    let mnemonic = instruction.mnemonic().unwrap_or("");
    if matches!(
        mnemonic,
        "cmp" | "test" | "sub" | "add" | "and" | "mov" | "imul" | "or" | "xor"
    ) && let Ok(detail) = engine.insn_detail(instruction)
        && let Some(x86) = detail.arch_detail().x86()
    {
        for operand in x86.operands() {
            if let X86OperandType::Imm(raw) = operand.op_type
                && (-(1 << 31)..(1 << 32)).contains(&raw)
            {
                let value = if raw >= 1 << 31 { raw - (1 << 32) } else { raw };
                ints.insert(value - 1);
                ints.insert(value);
                ints.insert(value + 1);
            }
        }
    }
    if let Some(target) = rip_target(engine, instruction) {
        if mnemonic == "lea" {
            ptrs.insert(target);
        }
        if instruction.op_str().unwrap_or("").contains("xmm")
            && let Some(section) = orig.section_of(target)
            && !section.writable
        {
            let mut raw = [0u8; 4];
            orig.read_into(target, &mut raw);
            let bits = u32::from_le_bytes(raw);
            let number = f32::from_bits(bits) as f64;
            if number.is_nan() || number.is_infinite() || number == 0.0 {
                return;
            }
            let around = [
                f32::from_bits(bits.wrapping_sub(1)) as f64,
                f32::from_bits(bits.wrapping_add(1)) as f64,
            ];
            for value in [
                number,
                -number,
                number * 0.5,
                number * 2.0,
                around[0],
                around[1],
            ] {
                if !value.is_nan() && value.abs() <= 3.4028234e38 && !floats.contains(&value) {
                    floats.push(value);
                }
            }
        }
    }
}

/// How far into an object [`object_field_offsets_from_insns`] looks for fields.
const OBJECT_FIELD_LIMIT: i64 = 0x4000;

/// The 8-byte-aligned offsets of the object fields the function touches: the displacements of
/// its memory operands based on a register other than the stack and instruction pointers. A
/// callee handed the same object may change any of them.
pub(super) fn object_field_offsets_from_insns(engine: &Capstone, insns: &[Insn<'_>]) -> Vec<u64> {
    const NOT_OBJECTS: [u32; 3] = [
        X86Reg::X86_REG_RSP,
        X86Reg::X86_REG_RBP,
        X86Reg::X86_REG_RIP,
    ];
    let mut offsets = std::collections::BTreeSet::new();
    for instruction in insns {
        let Ok(detail) = engine.insn_detail(instruction) else {
            continue;
        };
        let arch = detail.arch_detail();
        let Some(x86) = arch.x86() else {
            continue;
        };
        for operand in x86.operands() {
            if let X86OperandType::Mem(memory) = operand.op_type
                && memory.base().0 != 0
                && memory.index().0 == 0
                && !NOT_OBJECTS.contains(&u32::from(memory.base().0))
                && (0..OBJECT_FIELD_LIMIT).contains(&memory.disp())
            {
                offsets.insert(memory.disp() as u64 & !7);
            }
        }
    }
    offsets.into_iter().collect()
}
