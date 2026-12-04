//! Pattern recogniser for pointer-matching dispatch chains (`nmma-ptr-match`).

use std::collections::{BTreeSet, HashMap};

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_CMOVE, INS_CMOVNE, INS_CMP, INS_JE, INS_LEA, INS_RET, Op, REG_RAX, REG_RCX,
    REG_RDX, RegId, dat_name, fn_name, imm_of, is_image_va, reg_is,
};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn};

/// Recognizes `NMMA_*` pointer-matching dispatch functions like:
/// ```cpp
/// void* FUN_...(void* self, void* param) {
///   if (param == DAT_1) return DAT_base + 1;
///   if (param == DAT_2) return DAT_base + 1;
///   return DAT_base;
/// }
/// ```
/// Covers both `lea rax, [rip+G]; cmp rdx/rcx, rax; je hit` returning `DAT_base + delta`
/// (or another `DAT_hit`) and `jne` / `cmove` straight-line variants.
pub(in crate::systems::pattern_generator) fn recognize_nmma_ptr_match(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() < 5 || insns.len() > 48 {
        return None;
    }
    let fn_end = insns.last()?.end();
    let mut cmp_reg: Option<RegId> = None;
    let mut checks: Vec<(u64, u64)> = Vec::new(); // (compared_va, jump_target_pc)
    let mut fallthrough_ret: Option<u64> = None;
    let mut ret_blocks: HashMap<u64, u64> = HashMap::new(); // block_pc -> returned_va

    let mut idx = 0usize;
    while idx < insns.len() {
        let insn = &insns[idx];
        // Pattern 1: `lea reg, [rip + G]; cmp reg, rdx/rcx (or cmp rdx/rcx, reg); je target`
        if insn.is_plain(INS_LEA)
            && insn.ops.len() == 2
            && let (Op::Reg(lea_reg), Op::RipMem { target, .. }) = (insn.ops[0], insn.ops[1])
            && is_image_va(image, target)
        {
            if let Some(next) = insns.get(idx + 1)
                && next.is_plain(INS_RET)
                && lea_reg == REG_RAX
            {
                if fallthrough_ret.is_none() && ret_blocks.is_empty() {
                    fallthrough_ret = Some(target);
                } else {
                    ret_blocks.insert(insn.address, target);
                }
                idx += 2;
                continue;
            }
            if let (Some(cmp), Some(jcc)) = (insns.get(idx + 1), insns.get(idx + 2))
                && cmp.is_plain(INS_CMP)
                && cmp.ops.len() == 2
                && jcc.is_plain(INS_JE)
                && jcc.ops.len() == 1
            {
                let other = if reg_is(&cmp.ops[0], lea_reg) {
                    match cmp.ops[1] {
                        Op::Reg(r) if r == REG_RDX || r == REG_RCX => r,
                        _ => return None,
                    }
                } else if reg_is(&cmp.ops[1], lea_reg) {
                    match cmp.ops[0] {
                        Op::Reg(r) if r == REG_RDX || r == REG_RCX => r,
                        _ => return None,
                    }
                } else {
                    return None;
                };
                if let Some(prev) = cmp_reg {
                    if prev != other {
                        return None;
                    }
                } else {
                    cmp_reg = Some(other);
                }
                let jt = imm_of(&jcc.ops[0])? as u64;
                if jt < address || jt >= fn_end {
                    return None;
                }
                checks.push((target, jt));
                idx += 3;
                continue;
            }
            // Pattern 2: `lea rax, [rip+G]; cmp rdx, rax; lea rcx, [rip+G2]; cmove rax, rcx; ret`
            if let (Some(cmp), Some(lea2), Some(cmov), Some(ret_i)) = (
                insns.get(idx + 1),
                insns.get(idx + 2),
                insns.get(idx + 3),
                insns.get(idx + 4),
            ) && lea_reg == REG_RAX
                && cmp.is_plain(INS_CMP)
                && cmp.ops.len() == 2
                && lea2.is_plain(INS_LEA)
                && lea2.ops.len() == 2
                && matches!(cmov.plain_mnemonic(), Some(INS_CMOVE | INS_CMOVNE))
                && cmov.ops.len() == 2
                && ret_i.is_plain(INS_RET)
                && idx + 5 == insns.len()
                && let (Op::Reg(alt_reg), Op::RipMem { target: alt_va, .. }) =
                    (lea2.ops[0], lea2.ops[1])
                && reg_is(&cmov.ops[0], REG_RAX)
                && reg_is(&cmov.ops[1], alt_reg)
                && is_image_va(image, alt_va)
            {
                let other = if reg_is(&cmp.ops[0], REG_RAX) {
                    match cmp.ops[1] {
                        Op::Reg(r) if r == REG_RDX || r == REG_RCX => r,
                        _ => return None,
                    }
                } else if reg_is(&cmp.ops[1], REG_RAX) {
                    match cmp.ops[0] {
                        Op::Reg(r) if r == REG_RDX || r == REG_RCX => r,
                        _ => return None,
                    }
                } else {
                    return None;
                };
                if !checks.is_empty() {
                    return None;
                }
                let (hit_va, miss_va) = if cmov.mnemonic == INS_CMOVE {
                    (alt_va, target)
                } else {
                    (target, alt_va)
                };
                return Some(emit_nmma_ptr_match(
                    address,
                    other,
                    &[(target, hit_va)],
                    miss_va,
                ));
            }
            return None;
        }
        return None;
    }

    let cmp_reg = cmp_reg?;
    let default_va = fallthrough_ret?;
    if checks.is_empty() {
        return None;
    }
    let mut pairs = Vec::with_capacity(checks.len());
    for (cmp_va, jt) in checks {
        let ret_va = *ret_blocks.get(&jt)?;
        pairs.push((cmp_va, ret_va));
    }
    Some(emit_nmma_ptr_match(address, cmp_reg, &pairs, default_va))
}

fn emit_nmma_ptr_match(
    address: u64,
    cmp_reg: RegId,
    checks: &[(u64, u64)],
    default_va: u64,
) -> GeneratedFn {
    let mut seen = BTreeSet::new();
    let mut decls = Vec::new();
    let mut ensure_dat = |va: u64| -> String {
        let name = dat_name(va);
        if seen.insert(va) {
            decls.push(ExternDecl {
                symbol: name.clone(),
                decl: format!("extern char {name}[];"),
            });
        }
        name
    };
    let default_sym = ensure_dat(default_va);
    let mut stmts = Vec::with_capacity(checks.len() + 1);
    for &(cmp_va, ret_va) in checks {
        let cmp_sym = ensure_dat(cmp_va);
        let ret_expr = if ret_va > default_va && ret_va - default_va <= 16 {
            format!("{default_sym} + {}", ret_va - default_va)
        } else {
            ensure_dat(ret_va)
        };
        stmts.push(format!("  if (param == {cmp_sym}) return {ret_expr};"));
    }
    stmts.push(format!("  return {default_sym};"));
    let name = fn_name(address);
    let body = if cmp_reg == REG_RDX {
        format!(
            "void* {name}(void* self, const void* param) {{\n  (void)self;\n{}\n}}",
            stmts.join("\n")
        )
    } else {
        format!(
            "void* {name}(const void* param) {{\n{}\n}}",
            stmts.join("\n")
        )
    };
    GeneratedFn {
        pattern: "nmma-ptr-match",
        decls,
        types: String::new(),
        body,
    }
}
