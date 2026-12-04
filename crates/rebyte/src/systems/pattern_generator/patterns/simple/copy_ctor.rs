//! Pattern recogniser for straight-line memberwise copy constructors (`plain-copy-ctor`).

use std::collections::{BTreeSet, HashMap};

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_LEA, INS_MOV, INS_MOVSD, INS_MOVSS, INS_RET, INS_XOR, Op, REG_AL, REG_AX,
    REG_EAX, REG_INVALID, REG_R8, REG_R8B, REG_R8D, REG_R8W, REG_R9, REG_R9B, REG_R9D, REG_R9W,
    REG_R10, REG_R11, REG_RAX, REG_RBP, REG_RCX, REG_RDX, REG_RSP, RegId, dat_name, fn_name,
    is_image_va, reg_is,
};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn};

/// Recognizes straight-line memberwise copy constructors (`[rdx + off] -> [rcx + off]`
/// plus optional vftable writes and zeroing into `[rcx + off]`, returning `rcx`) with
/// no calls or branches.
pub(in crate::systems::pattern_generator) fn recognize_plain_copy_ctor(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() < 4 || insns.len() > 28 || !insns.last()?.is_plain(INS_RET) {
        return None;
    }
    #[derive(Clone, Copy)]
    enum Val {
        Zero,
        Imm(u64),
        Addr(u64),
        CopyFrom { src_off: u64, size: u8 },
    }
    struct Write {
        dst_off: u64,
        size: u8,
        val: Val,
    }

    let mut regs: HashMap<RegId, Val> = HashMap::new();
    let mut writes: Vec<Write> = Vec::new();
    let mut saw_copy = false;
    let mut returns_this = false;

    for insn in &insns[..insns.len() - 1] {
        let mnem = insn.plain_mnemonic()?;
        match mnem {
            INS_XOR if insn.ops.len() == 2 && insn.ops[0] == insn.ops[1] => {
                if let Op::Reg(r) = insn.ops[0] {
                    match r {
                        REG_EAX | REG_RAX => {
                            for k in [REG_RAX, REG_EAX, REG_AX, REG_AL] {
                                regs.insert(k, Val::Zero);
                            }
                        }
                        REG_R8D | REG_R8 => {
                            for k in [REG_R8, REG_R8D, REG_R8W, REG_R8B] {
                                regs.insert(k, Val::Zero);
                            }
                        }
                        REG_R9D | REG_R9 => {
                            for k in [REG_R9, REG_R9D, REG_R9W, REG_R9B] {
                                regs.insert(k, Val::Zero);
                            }
                        }
                        _ => return None,
                    }
                } else {
                    return None;
                }
            }
            INS_LEA if insn.ops.len() == 2 => {
                if let (Op::Reg(dst), Op::RipMem { target, .. }) = (insn.ops[0], insn.ops[1])
                    && is_image_va(image, target)
                    && matches!(dst, REG_RAX | REG_R8 | REG_R9 | REG_R10 | REG_R11)
                {
                    regs.insert(dst, Val::Addr(target));
                } else {
                    return None;
                }
            }
            INS_MOV | INS_MOVSS | INS_MOVSD if insn.ops.len() == 2 => {
                if mnem == INS_MOV && reg_is(&insn.ops[0], REG_RAX) && reg_is(&insn.ops[1], REG_RCX)
                {
                    returns_this = true;
                    regs.remove(&REG_RAX);
                    continue;
                }
                if mnem == INS_MOV
                    && let (Op::Reg(dst), Op::Imm(v)) = (insn.ops[0], insn.ops[1])
                    && matches!(
                        dst,
                        REG_RAX | REG_EAX | REG_AL | REG_R8 | REG_R8D | REG_R9 | REG_R9D
                    )
                {
                    regs.insert(dst, Val::Imm(v as u64));
                    continue;
                }
                // Load from `[rdx + src_off]` into scratch register
                if let (
                    Op::Reg(dst),
                    Op::Mem {
                        base: REG_RDX,
                        index: REG_INVALID,
                        disp,
                        size,
                        segment: REG_INVALID,
                        ..
                    },
                ) = (insn.ops[0], insn.ops[1])
                    && (0..0x10000).contains(&disp)
                    && matches!(size, 1 | 2 | 4 | 8)
                    && !matches!(dst, REG_RCX | REG_RDX | REG_RSP | REG_RBP)
                {
                    regs.insert(
                        dst,
                        Val::CopyFrom {
                            src_off: disp as u64,
                            size,
                        },
                    );
                    continue;
                }
                // Store into `[rcx + dst_off]`
                if let Op::Mem {
                    base: REG_RCX,
                    index: REG_INVALID,
                    disp,
                    size,
                    segment: REG_INVALID,
                    ..
                } = insn.ops[0]
                    && (0..0x10000).contains(&disp)
                    && matches!(size, 1 | 2 | 4 | 8)
                {
                    let val = match insn.ops[1] {
                        Op::Imm(v) => Val::Imm(v as u64),
                        Op::Reg(r) => {
                            let v = *regs.get(&r)?;
                            if let Val::CopyFrom { size: src_sz, .. } = v {
                                if src_sz != size {
                                    return None;
                                }
                                saw_copy = true;
                            }
                            v
                        }
                        _ => return None,
                    };
                    writes.push(Write {
                        dst_off: disp as u64,
                        size,
                        val,
                    });
                    continue;
                }
                return None;
            }
            _ => return None,
        }
    }

    if !returns_this || !saw_copy || writes.len() < 2 {
        return None;
    }

    // Build non-overlapping layouts for dst and src.
    writes.sort_by_key(|w| w.dst_off);
    let mut dst_fields: Vec<(u64, u8, String)> = Vec::new();
    let mut src_fields: HashMap<u64, u8> = HashMap::new();
    let mut cursor = 0u64;
    for w in &writes {
        if w.dst_off < cursor || w.dst_off % u64::from(w.size) != 0 {
            return None;
        }
        let ty = match (&w.val, w.size) {
            (Val::Addr(_), 8) => "void*",
            (_, 8) => "unsigned long long",
            (_, 4) => "unsigned int",
            (_, 2) => "unsigned short",
            (_, 1) => "unsigned char",
            _ => return None,
        };
        dst_fields.push((w.dst_off, w.size, ty.to_string()));
        if let Val::CopyFrom { src_off, size } = w.val {
            if src_off % u64::from(size) != 0 {
                return None;
            }
            if let Some(&prev) = src_fields.get(&src_off)
                && prev != size
            {
                return None;
            }
            src_fields.insert(src_off, size);
        }
        cursor = w.dst_off + u64::from(w.size);
    }

    let mut src_sorted: Vec<(u64, u8)> = src_fields.into_iter().collect();
    src_sorted.sort_by_key(|(off, _)| *off);
    let mut src_cursor = 0u64;
    let mut src_body = String::new();
    for (off, sz) in &src_sorted {
        if *off < src_cursor {
            return None;
        }
        if *off > src_cursor {
            src_body.push_str(&format!(
                "  char pad_{src_cursor:x}[{:#x}];\n",
                off - src_cursor
            ));
        }
        let ty = match sz {
            8 => "unsigned long long",
            4 => "unsigned int",
            2 => "unsigned short",
            1 => "unsigned char",
            _ => return None,
        };
        src_body.push_str(&format!("  {ty} s_{off:x};\n"));
        src_cursor = off + u64::from(*sz);
    }

    let mut dst_cursor = 0u64;
    let mut dst_body = String::new();
    let mut stmts = Vec::new();
    let mut decls = Vec::new();
    let mut seen_dats = BTreeSet::new();
    for (w, (off, sz, ty)) in writes.iter().zip(&dst_fields) {
        if *off > dst_cursor {
            dst_body.push_str(&format!(
                "  char pad_{dst_cursor:x}[{:#x}];\n",
                off - dst_cursor
            ));
        }
        dst_body.push_str(&format!("  {ty} m_{off:x};\n"));
        dst_cursor = off + u64::from(*sz);
        let rhs = match (&w.val, sz) {
            (Val::Addr(va), 8) => {
                let dat = dat_name(*va);
                if seen_dats.insert(*va) {
                    decls.push(ExternDecl {
                        symbol: dat.clone(),
                        decl: format!("extern char {dat}[];"),
                    });
                }
                dat
            }
            (Val::Zero, 8) => "0ull".to_string(),
            (Val::Zero, 4) => "0u".to_string(),
            (Val::Zero, 2 | 1) => "0".to_string(),
            (Val::Imm(v), 8) => format!("{v:#x}ull"),
            (Val::Imm(v), 4) => format!("{:#x}u", *v as u32),
            (Val::Imm(v), 2) => format!("{:#x}", *v as u16),
            (Val::Imm(v), 1) => format!("{:#x}", *v as u8),
            (Val::CopyFrom { src_off, .. }, _) => format!("src->s_{src_off:x}"),
            _ => return None,
        };
        stmts.push(format!("  dst->m_{off:x} = {rhs};"));
    }

    let dtag = format!("L0Dst_{address:x}");
    let stag = format!("L0Src_{address:x}");
    let name = fn_name(address);
    Some(GeneratedFn {
        pattern: "plain-copy-ctor",
        decls,
        types: format!("struct {dtag} {{\n{dst_body}}};\nstruct {stag} {{\n{src_body}}};"),
        body: format!(
            "void* {name}({dtag}* dst, const {stag}* src) {{\n{}\n  return dst;\n}}",
            stmts.join("\n")
        ),
    })
}
