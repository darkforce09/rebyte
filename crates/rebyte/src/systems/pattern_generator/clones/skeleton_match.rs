//! T3 (offset-shifted) and T2+T3 (constant- and offset-varying) skeleton hashing and matching.

use std::hash::{Hash, Hasher};

use super::super::decoded_insn::{REG_EBP, REG_ESP, REG_RBP, REG_RSP, RegId};
use super::skeleton::{FunctionSkeleton, NormInsn, NormOp};

pub(super) fn is_stack_base(reg: RegId) -> bool {
    matches!(reg, REG_RSP | REG_ESP | REG_RBP | REG_EBP)
}

fn hash_insns_modulo_disp(
    insns: &[NormInsn],
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    for insn in insns {
        insn.mnemonic.hash(hasher);
        insn.prefix0.hash(hasher);
        insn.ops.len().hash(hasher);
        for op in &insn.ops {
            match *op {
                NormOp::Mem {
                    base,
                    index,
                    scale,
                    disp,
                    size,
                    segment,
                } if !is_stack_base(base) && disp >= 4 => {
                    NormOp::Mem {
                        base,
                        index,
                        scale,
                        disp: 0,
                        size,
                        segment,
                    }
                    .hash(hasher);
                }
                other => other.hash(hasher),
            }
        }
    }
}

/// Hashes a skeleton modulo non-stack memory displacements (`disp >= 4`) while pinning
/// immediate and `.rdata` float slots (T3 offset-shifted clones).
pub(super) fn hash_t3_key(insns: &[NormInsn], imm_slots: &[i64], const_slots: &[Vec<u8>]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    hash_insns_modulo_disp(insns, &mut hasher);
    imm_slots.hash(&mut hasher);
    const_slots.hash(&mut hasher);
    hasher.finish()
}

/// Hashes a skeleton modulo BOTH constant slots (`ImmSlot`/`ConstSlot`) AND non-stack memory
/// displacements (`disp >= 4`) for combined T2+T3 clones.
pub(super) fn hash_t23_key(insns: &[NormInsn]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    hash_insns_modulo_disp(insns, &mut hasher);
    hasher.finish()
}

fn insns_match_modulo_disp(a: &[NormInsn], b: &[NormInsn]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b.iter()).all(|(ia, ib)| {
            ia.mnemonic == ib.mnemonic
                && ia.prefix0 == ib.prefix0
                && ia.ops.len() == ib.ops.len()
                && ia
                    .ops
                    .iter()
                    .zip(ib.ops.iter())
                    .all(|(oa, ob)| match (*oa, *ob) {
                        (
                            NormOp::Mem {
                                base: b1,
                                index: i1,
                                scale: sc1,
                                disp: d1,
                                size: sz1,
                                segment: seg1,
                            },
                            NormOp::Mem {
                                base: b2,
                                index: i2,
                                scale: sc2,
                                disp: d2,
                                size: sz2,
                                segment: seg2,
                            },
                        ) if !is_stack_base(b1) && d1 >= 4 && d2 >= 4 => {
                            b1 == b2 && i1 == i2 && sc1 == sc2 && sz1 == sz2 && seg1 == seg2
                        }
                        (x, y) => x == y,
                    })
        })
}

/// Checks whether two skeletons are structurally identical modulo non-stack memory displacements
/// with identical immediate/float constants (T3).
pub(super) fn skeletons_match_t3(a: &FunctionSkeleton, b: &FunctionSkeleton) -> bool {
    if a.insns.len() != b.insns.len()
        || a.imm_slots != b.imm_slots
        || a.const_slots != b.const_slots
        || a.disp_slots.len() != b.disp_slots.len()
        || a.disp_slots == b.disp_slots
    {
        return false;
    }
    insns_match_modulo_disp(&a.insns, &b.insns)
}

/// Checks whether two skeletons are structurally identical modulo BOTH differing constant slots
/// (`imm_slots`/`const_slots`) AND differing non-stack memory displacements (`disp_slots`) (T2+T3).
pub(super) fn skeletons_match_t23(a: &FunctionSkeleton, b: &FunctionSkeleton) -> bool {
    if a.insns.len() != b.insns.len()
        || a.imm_slots.len() != b.imm_slots.len()
        || a.const_slots.len() != b.const_slots.len()
        || a.disp_slots.len() != b.disp_slots.len()
        || a.disp_slots.is_empty()
        || a.disp_slots == b.disp_slots
        || (a.imm_slots == b.imm_slots && a.const_slots == b.const_slots)
    {
        return false;
    }
    insns_match_modulo_disp(&a.insns, &b.insns)
}
