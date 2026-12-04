//! Pattern recognisers for 1- to 2-instruction functions (empty void, constant returns, global and field accessors).

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_LEA, INS_MOV, INS_MOVSD, INS_MOVSS, INS_RET, INS_XOR, INS_XORPD, INS_XORPS,
    Op, REG_AL, REG_EAX, REG_INVALID, REG_RAX, REG_RCX, REG_XMM0, dat_name, fn_name, imm_of,
    is_image_va, load_cpp_type, make_struct_for_field, reg_is, store_cpp_type,
};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn};

pub(in crate::systems::pattern_generator) fn recognize_empty_void(
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() == 1 && insns[0].is_plain(INS_RET) {
        return Some(GeneratedFn {
            pattern: "empty-void",
            decls: Vec::new(),
            types: String::new(),
            body: format!("void {}() {{}}", fn_name(address)),
        });
    }
    None
}

pub(in crate::systems::pattern_generator) fn recognize_const_return(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() != 2 || !insns[1].is_plain(INS_RET) {
        return None;
    }
    let insn = &insns[0];
    let name = fn_name(address);
    match insn.plain_mnemonic()? {
        INS_XOR if insn.ops.len() == 2 && insn.ops[0] == insn.ops[1] => {
            if reg_is(&insn.ops[0], REG_EAX) || reg_is(&insn.ops[0], REG_RAX) {
                return Some(GeneratedFn {
                    pattern: "const-return",
                    decls: Vec::new(),
                    types: String::new(),
                    body: format!("int {name}() {{ return 0; }}"),
                });
            }
            if reg_is(&insn.ops[0], REG_AL) {
                return Some(GeneratedFn {
                    pattern: "const-return",
                    decls: Vec::new(),
                    types: String::new(),
                    body: format!("bool {name}() {{ return false; }}"),
                });
            }
        }
        INS_XORPS
            if insn.ops.len() == 2
                && reg_is(&insn.ops[0], REG_XMM0)
                && reg_is(&insn.ops[1], REG_XMM0) =>
        {
            return Some(GeneratedFn {
                pattern: "const-return",
                decls: Vec::new(),
                types: String::new(),
                body: format!("float {name}() {{ return 0.0f; }}"),
            });
        }
        INS_XORPD
            if insn.ops.len() == 2
                && reg_is(&insn.ops[0], REG_XMM0)
                && reg_is(&insn.ops[1], REG_XMM0) =>
        {
            return Some(GeneratedFn {
                pattern: "const-return",
                decls: Vec::new(),
                types: String::new(),
                body: format!("double {name}() {{ return 0.0; }}"),
            });
        }
        INS_MOV if insn.ops.len() == 2 => {
            if let Some(imm) = imm_of(&insn.ops[1]) {
                if reg_is(&insn.ops[0], REG_AL) {
                    let b = (imm as u8) != 0;
                    return Some(GeneratedFn {
                        pattern: "const-return",
                        decls: Vec::new(),
                        types: String::new(),
                        body: format!("bool {name}() {{ return {b}; }}"),
                    });
                }
                if reg_is(&insn.ops[0], REG_EAX) {
                    let val = imm as u32;
                    return Some(GeneratedFn {
                        pattern: "const-return",
                        decls: Vec::new(),
                        types: String::new(),
                        body: format!("unsigned int {name}() {{ return {val:#x}u; }}"),
                    });
                }
                if reg_is(&insn.ops[0], REG_RAX) {
                    let val = imm as u64;
                    return Some(GeneratedFn {
                        pattern: "const-return",
                        decls: Vec::new(),
                        types: String::new(),
                        body: format!("unsigned long long {name}() {{ return {val:#x}ull; }}"),
                    });
                }
            }
        }
        INS_MOVSS if insn.ops.len() == 2 && reg_is(&insn.ops[0], REG_XMM0) => {
            if let Op::RipMem { target, size: 4 } = insn.ops[1]
                && image.section_of(target).is_some_and(|s| !s.writable)
            {
                let bytes = image.read(target, 4);
                let bits = u32::from_le_bytes(bytes.try_into().ok()?);
                let val = f32::from_bits(bits);
                if val.is_finite() {
                    let literal = format!("{val:?}f");
                    if literal
                        .trim_end_matches('f')
                        .parse::<f32>()
                        .ok()
                        .map(f32::to_bits)
                        == Some(bits)
                    {
                        return Some(GeneratedFn {
                            pattern: "const-return",
                            decls: Vec::new(),
                            types: String::new(),
                            body: format!("float {name}() {{ return {literal}; }}"),
                        });
                    }
                }
            }
        }
        INS_MOVSD if insn.ops.len() == 2 && reg_is(&insn.ops[0], REG_XMM0) => {
            if let Op::RipMem { target, size: 8 } = insn.ops[1]
                && image.section_of(target).is_some_and(|s| !s.writable)
            {
                let bytes = image.read(target, 8);
                let bits = u64::from_le_bytes(bytes.try_into().ok()?);
                let val = f64::from_bits(bits);
                if val.is_finite() {
                    let literal = format!("{val:?}");
                    if literal.parse::<f64>().ok().map(f64::to_bits) == Some(bits) {
                        return Some(GeneratedFn {
                            pattern: "const-return",
                            decls: Vec::new(),
                            types: String::new(),
                            body: format!("double {name}() {{ return {literal}; }}"),
                        });
                    }
                }
            }
        }
        _ => {}
    }
    None
}

pub(in crate::systems::pattern_generator) fn recognize_global_accessor(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() != 2 || !insns[1].is_plain(INS_RET) {
        return None;
    }
    let insn = &insns[0];
    let name = fn_name(address);
    if insn.is_plain(INS_LEA)
        && insn.ops.len() == 2
        && reg_is(&insn.ops[0], REG_RAX)
        && let Op::RipMem { target, .. } = insn.ops[1]
        && is_image_va(image, target)
    {
        let dat = dat_name(target);
        return Some(GeneratedFn {
            pattern: "global-addr",
            decls: vec![ExternDecl {
                symbol: dat.clone(),
                decl: format!("extern char {dat}[];"),
            }],
            types: String::new(),
            body: format!("void* {name}() {{ return {dat}; }}"),
        });
    }
    if insn.ops.len() == 2 {
        // Load from RIP-relative global -> return register
        if let (Op::Reg(dst), Op::RipMem { target, size }) = (insn.ops[0], insn.ops[1])
            && is_image_va(image, target)
            && let Some(ty) = load_cpp_type(insn, dst, size)
        {
            let dat = dat_name(target);
            return Some(GeneratedFn {
                pattern: "global-load",
                decls: vec![ExternDecl {
                    symbol: dat.clone(),
                    decl: format!("extern {ty} {dat};"),
                }],
                types: String::new(),
                body: format!("{ty} {name}() {{ return {dat}; }}"),
            });
        }
        // Store arg1 into RIP-relative global
        if let (Op::RipMem { target, size }, Op::Reg(src)) = (insn.ops[0], insn.ops[1])
            && is_image_va(image, target)
            && let Some(ty) = store_cpp_type(insn, src, size, 1)
        {
            let dat = dat_name(target);
            return Some(GeneratedFn {
                pattern: "global-store",
                decls: vec![ExternDecl {
                    symbol: dat.clone(),
                    decl: format!("extern {ty} {dat};"),
                }],
                types: String::new(),
                body: format!("void {name}({ty} value) {{ {dat} = value; }}"),
            });
        }
    }
    None
}

pub(in crate::systems::pattern_generator) fn recognize_field_accessor(
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() != 2 || !insns[1].is_plain(INS_RET) || insns[0].ops.len() != 2 {
        return None;
    }
    let insn = &insns[0];
    let tag = format!("L0_{address:x}");
    let name = fn_name(address);

    // `lea rax, [rcx + off]; ret`
    if insn.is_plain(INS_LEA)
        && reg_is(&insn.ops[0], REG_RAX)
        && let Op::Mem {
            base: REG_RCX,
            index: REG_INVALID,
            disp,
            segment: REG_INVALID,
            ..
        } = insn.ops[1]
        && (0..0x20000).contains(&disp)
    {
        return Some(GeneratedFn {
            pattern: "field-addr",
            decls: Vec::new(),
            types: make_struct_for_field(&tag, disp as u64, "char", "field"),
            body: format!("void* {name}({tag}* self) {{ return &self->field; }}"),
        });
    }

    // `mov/movzx/movsx/movss/movsd ret_reg, [rcx + off]; ret`
    if let (
        Op::Reg(dst),
        Op::Mem {
            base: REG_RCX,
            index: REG_INVALID,
            disp,
            size,
            segment: REG_INVALID,
            ..
        },
    ) = (insn.ops[0], insn.ops[1])
        && (0..0x20000).contains(&disp)
        && let Some(ty) = load_cpp_type(insn, dst, size)
    {
        return Some(GeneratedFn {
            pattern: "field-getter",
            decls: Vec::new(),
            types: make_struct_for_field(&tag, disp as u64, ty, "field"),
            body: format!("{ty} {name}(const {tag}* self) {{ return self->field; }}"),
        });
    }

    // `mov/movss/movsd [rcx + off], arg2_reg; ret`
    if let (
        Op::Mem {
            base: REG_RCX,
            index: REG_INVALID,
            disp,
            size,
            segment: REG_INVALID,
            ..
        },
        Op::Reg(src),
    ) = (insn.ops[0], insn.ops[1])
        && (0..0x20000).contains(&disp)
        && let Some(ty) = store_cpp_type(insn, src, size, 2)
    {
        return Some(GeneratedFn {
            pattern: "field-setter",
            decls: Vec::new(),
            types: make_struct_for_field(&tag, disp as u64, ty, "field"),
            body: format!("void {name}({tag}* self, {ty} value) {{ self->field = value; }}"),
        });
    }

    None
}
