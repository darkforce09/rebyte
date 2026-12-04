//! Pattern recognisers for tail forwarders, adjustor thunks, and member-pointer forwarders.

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_ADD, INS_JMP, INS_MOV, INS_SUB, Op, REG_INVALID, REG_RCX, dat_name, fn_name,
    imm_of, is_code_va, is_image_va, make_struct_for_field, reg_is,
};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn};

pub(in crate::systems::pattern_generator) fn recognize_tail_forward(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() != 1 || !insns[0].is_plain(INS_JMP) || insns[0].ops.len() != 1 {
        return None;
    }
    let name = fn_name(address);
    match insns[0].ops[0] {
        Op::Imm(raw) => {
            let target = raw as u64;
            if target == address || !is_code_va(image, target) {
                return None;
            }
            let callee = fn_name(target);
            Some(GeneratedFn {
                pattern: "tail-forward",
                decls: vec![ExternDecl {
                    symbol: callee.clone(),
                    decl: format!(
                        "unsigned long long {callee}(unsigned long long, unsigned long long, unsigned long long, unsigned long long);"
                    ),
                }],
                types: String::new(),
                body: format!(
                    "unsigned long long {name}(unsigned long long a1, unsigned long long a2, unsigned long long a3, unsigned long long a4) {{ return {callee}(a1, a2, a3, a4); }}"
                ),
            })
        }
        Op::RipMem { target, size: 8 } if is_image_va(image, target) => {
            let dat = dat_name(target);
            let fn_ty = format!("L0Fn_{address:x}");
            Some(GeneratedFn {
                pattern: "tail-forward",
                decls: vec![ExternDecl {
                    symbol: dat.clone(),
                    decl: format!("extern {fn_ty} {dat};"),
                }],
                types: format!(
                    "typedef unsigned long long (*{fn_ty})(unsigned long long, unsigned long long, unsigned long long, unsigned long long);"
                ),
                body: format!(
                    "unsigned long long {name}(unsigned long long a1, unsigned long long a2, unsigned long long a3, unsigned long long a4) {{ return {dat}(a1, a2, a3, a4); }}"
                ),
            })
        }
        _ => None,
    }
}

pub(in crate::systems::pattern_generator) fn recognize_adjustor_thunk(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() != 2 || !insns[1].is_plain(INS_JMP) || insns[1].ops.len() != 1 {
        return None;
    }
    let target = imm_of(&insns[1].ops[0])? as u64;
    if target == address || !is_code_va(image, target) {
        return None;
    }
    let first = &insns[0];
    if first.ops.len() != 2 || !reg_is(&first.ops[0], REG_RCX) {
        return None;
    }
    let delta = imm_of(&first.ops[1])?;
    if delta <= 0 || delta > 0x100000 {
        return None;
    }
    let op_str = match first.plain_mnemonic()? {
        INS_SUB => "-",
        INS_ADD => "+",
        _ => return None,
    };
    let callee = fn_name(target);
    let name = fn_name(address);
    Some(GeneratedFn {
        pattern: "adjustor-thunk",
        decls: vec![ExternDecl {
            symbol: callee.clone(),
            decl: format!(
                "unsigned long long {callee}(char*, unsigned long long, unsigned long long, unsigned long long);"
            ),
        }],
        types: String::new(),
        body: format!(
            "unsigned long long {name}(char* self, unsigned long long a2, unsigned long long a3, unsigned long long a4) {{ return {callee}(self {op_str} {delta:#x}, a2, a3, a4); }}"
        ),
    })
}

pub(in crate::systems::pattern_generator) fn recognize_member_ptr_forward(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() != 2
        || !insns[0].is_plain(INS_MOV)
        || !insns[1].is_plain(INS_JMP)
        || insns[0].ops.len() != 2
        || insns[1].ops.len() != 1
    {
        return None;
    }
    if !reg_is(&insns[0].ops[0], REG_RCX) {
        return None;
    }
    let Op::Mem {
        base: REG_RCX,
        index: REG_INVALID,
        disp,
        size: 8,
        segment: REG_INVALID,
        ..
    } = insns[0].ops[1]
    else {
        return None;
    };
    if !(0..0x20000).contains(&disp) {
        return None;
    }
    let target = imm_of(&insns[1].ops[0])? as u64;
    if target == address || !is_code_va(image, target) {
        return None;
    }
    let tag = format!("L0_{address:x}");
    let callee = fn_name(target);
    let name = fn_name(address);
    Some(GeneratedFn {
        pattern: "member-ptr-forward",
        decls: vec![ExternDecl {
            symbol: callee.clone(),
            decl: format!(
                "unsigned long long {callee}(void*, unsigned long long, unsigned long long, unsigned long long);"
            ),
        }],
        types: make_struct_for_field(&tag, disp as u64, "void*", "ptr"),
        body: format!(
            "unsigned long long {name}({tag}* self, unsigned long long a2, unsigned long long a3, unsigned long long a4) {{ return {callee}(self->ptr, a2, a3, a4); }}"
        ),
    })
}
