//! Pattern recogniser for RTTI / `IsType` address-comparison chains (`rtti-type-chain`).

use std::collections::BTreeSet;

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_CMP, INS_JE, INS_JNE, INS_LEA, INS_MOV, INS_RET, INS_SETE, INS_XOR, Op,
    REG_AL, REG_RAX, REG_RCX, REG_RDX, RegId, dat_name, fn_name, imm_of, is_image_va, reg_is,
};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn};

/// Recognizes RTTI / `IsType` address-comparison chains:
/// `lea rax, [rip+DAT_1]; cmp rax, rdx; je true; ...; sete al; ret`
pub(in crate::systems::pattern_generator) fn recognize_rtti_type_chain(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() < 6 || insns.len() > 64 {
        return None;
    }
    let fn_end = insns.last()?.end();
    let mut targets: Vec<u64> = Vec::new();
    let mut cmp_reg: Option<RegId> = None;
    let mut idx = 0usize;
    let mut saw_return = false;

    while idx < insns.len() {
        let insn = &insns[idx];
        match insn.plain_mnemonic()? {
            INS_LEA if insn.ops.len() == 2 && reg_is(&insn.ops[0], REG_RAX) => {
                let Op::RipMem { target, .. } = insn.ops[1] else {
                    return None;
                };
                if !is_image_va(image, target) {
                    return None;
                }
                let cmp = insns.get(idx + 1)?;
                if !cmp.is_plain(INS_CMP) || cmp.ops.len() != 2 {
                    return None;
                }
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
                if let Some(prev) = cmp_reg {
                    if prev != other {
                        return None;
                    }
                } else {
                    cmp_reg = Some(other);
                }
                let next = insns.get(idx + 2)?;
                match next.plain_mnemonic()? {
                    INS_JE | INS_JNE => {
                        let jt = imm_of(next.ops.first()?)? as u64;
                        if jt < address || jt >= fn_end {
                            return None;
                        }
                        targets.push(target);
                        idx += 3;
                    }
                    INS_SETE if reg_is(next.ops.first()?, REG_AL) => {
                        if !insns.get(idx + 3)?.is_plain(INS_RET) {
                            return None;
                        }
                        targets.push(target);
                        saw_return = true;
                        idx += 4;
                    }
                    _ => return None,
                }
            }
            INS_MOV
                if insn.ops.len() == 2
                    && reg_is(&insn.ops[0], REG_AL)
                    && imm_of(&insn.ops[1]) == Some(1) =>
            {
                if !insns.get(idx + 1)?.is_plain(INS_RET) {
                    return None;
                }
                saw_return = true;
                idx += 2;
            }
            INS_XOR
                if insn.ops.len() == 2
                    && reg_is(&insn.ops[0], REG_AL)
                    && reg_is(&insn.ops[1], REG_AL) =>
            {
                if !insns.get(idx + 1)?.is_plain(INS_RET) {
                    return None;
                }
                saw_return = true;
                idx += 2;
            }
            _ => return None,
        }
    }

    if !saw_return || targets.len() < 2 {
        return None;
    }
    let cmp_reg = cmp_reg?;
    let mut decls = Vec::new();
    let mut seen = BTreeSet::new();
    let mut exprs = Vec::new();
    for va in targets {
        let dat = dat_name(va);
        if seen.insert(va) {
            decls.push(ExternDecl {
                symbol: dat.clone(),
                decl: format!("extern char {dat}[];"),
            });
        }
        exprs.push(dat);
    }
    let name = fn_name(address);
    let mut stmts = Vec::with_capacity(exprs.len());
    for dat in &exprs[..exprs.len() - 1] {
        stmts.push(format!("  if ({dat} == type) return true;"));
    }
    stmts.push(format!("  return {} == type;", exprs[exprs.len() - 1]));
    let body = if cmp_reg == REG_RDX {
        format!(
            "bool {name}(void* self, const void* type) {{\n  (void)self;\n{}\n}}",
            stmts.join("\n")
        )
    } else {
        format!("bool {name}(const void* type) {{\n{}\n}}", stmts.join("\n"))
    };
    Some(GeneratedFn {
        pattern: "rtti-type-chain",
        decls,
        types: String::new(),
        body,
    })
}
