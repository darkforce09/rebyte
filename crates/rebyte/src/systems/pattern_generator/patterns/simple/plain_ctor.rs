//! Pattern recogniser for straight-line plain constructors (`plain-ctor`).

use std::collections::{BTreeSet, HashMap};

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_LEA, INS_MOV, INS_MOVAPS, INS_MOVDQA, INS_MOVDQU, INS_MOVQ, INS_MOVSD,
    INS_MOVSS, INS_MOVUPS, INS_PXOR, INS_RET, INS_XOR, INS_XORPD, INS_XORPS, Op, REG_AL, REG_AX,
    REG_DL, REG_DX, REG_EAX, REG_EDX, REG_INVALID, REG_R8, REG_R8B, REG_R8D, REG_R8W, REG_R9,
    REG_R9B, REG_R9D, REG_R9W, REG_R10, REG_R10B, REG_R10D, REG_R10W, REG_R11, REG_R11B, REG_R11D,
    REG_R11W, REG_RAX, REG_RCX, REG_RDX, REG_XMM0, REG_XMM1, REG_XMM2, REG_XMM3, REG_XMM4,
    REG_XMM5, RegId, dat_name, fn_name, is_image_va, reg_is,
};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn};

/// Recognizes straight-line plain constructors that store vftable pointers, zeroes, or
/// immediates into `[rcx + off]` with no calls or branches and return `rcx`.
pub(in crate::systems::pattern_generator) fn recognize_plain_ctor(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() < 3 || insns.len() > 48 || !insns.last()?.is_plain(INS_RET) {
        return None;
    }
    #[derive(Clone, Copy)]
    enum RegVal {
        Zero,
        Imm(u64),
        Addr(u64),
        ArgInt { slot: usize, size: u8 },
        ArgFloat { slot: usize, size: u8 },
    }
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum SlotKind {
        Int(u8),
        Float(u8),
    }
    #[derive(Clone, Copy)]
    struct FieldWrite {
        offset: u64,
        size: u8,
        val: RegVal,
    }
    let mut regs: HashMap<RegId, RegVal> = HashMap::new();
    // Seed Win64 incoming parameter registers (slots 2..4; slot 1 is `rcx` = `this`).
    for (r, slot, sz) in [
        (REG_RDX, 2usize, 8u8),
        (REG_EDX, 2, 4),
        (REG_DX, 2, 2),
        (REG_DL, 2, 1),
        (REG_R8, 3, 8),
        (REG_R8D, 3, 4),
        (REG_R8W, 3, 2),
        (REG_R8B, 3, 1),
        (REG_R9, 4, 8),
        (REG_R9D, 4, 4),
        (REG_R9W, 4, 2),
        (REG_R9B, 4, 1),
    ] {
        regs.insert(r, RegVal::ArgInt { slot, size: sz });
    }
    for (r, slot) in [(REG_XMM1, 2usize), (REG_XMM2, 3), (REG_XMM3, 4)] {
        regs.insert(r, RegVal::ArgFloat { slot, size: 4 });
    }

    let mut writes: Vec<FieldWrite> = Vec::new();
    let mut returns_this = false;
    let mut used_slots: [Option<SlotKind>; 5] = [None; 5];

    let record_slot = |used: &mut [Option<SlotKind>; 5], slot: usize, kind: SlotKind| -> bool {
        match used[slot] {
            None => {
                used[slot] = Some(kind);
                true
            }
            Some(existing) if existing == kind => true,
            Some(SlotKind::Int(a)) => match kind {
                SlotKind::Int(b) => {
                    used[slot] = Some(SlotKind::Int(a.max(b)));
                    true
                }
                _ => false,
            },
            _ => false,
        }
    };

    let set_zero_gp = |regs: &mut HashMap<RegId, RegVal>, r: RegId| -> bool {
        let group: &[RegId] = match r {
            REG_EAX | REG_RAX => &[REG_RAX, REG_EAX, REG_AX, REG_AL],
            REG_EDX | REG_RDX => &[REG_RDX, REG_EDX, REG_DX, REG_DL],
            REG_R8D | REG_R8 => &[REG_R8, REG_R8D, REG_R8W, REG_R8B],
            REG_R9D | REG_R9 => &[REG_R9, REG_R9D, REG_R9W, REG_R9B],
            REG_R10D | REG_R10 => &[REG_R10, REG_R10D, REG_R10W, REG_R10B],
            REG_R11D | REG_R11 => &[REG_R11, REG_R11D, REG_R11W, REG_R11B],
            _ => return false,
        };
        for &g in group {
            regs.insert(g, RegVal::Zero);
        }
        true
    };

    for insn in &insns[..insns.len() - 1] {
        let mnem = insn.plain_mnemonic()?;
        match mnem {
            INS_XOR if insn.ops.len() == 2 && insn.ops[0] == insn.ops[1] => {
                let Op::Reg(r) = insn.ops[0] else {
                    return None;
                };
                if !set_zero_gp(&mut regs, r) {
                    return None;
                }
            }
            INS_XORPS | INS_XORPD | INS_PXOR
                if insn.ops.len() == 2 && insn.ops[0] == insn.ops[1] =>
            {
                let Op::Reg(r) = insn.ops[0] else {
                    return None;
                };
                if matches!(
                    r,
                    REG_XMM0 | REG_XMM1 | REG_XMM2 | REG_XMM3 | REG_XMM4 | REG_XMM5
                ) {
                    regs.insert(r, RegVal::Zero);
                } else {
                    return None;
                }
            }
            INS_LEA if insn.ops.len() == 2 => {
                if let (Op::Reg(dst), Op::RipMem { target, .. }) = (insn.ops[0], insn.ops[1])
                    && is_image_va(image, target)
                    && matches!(dst, REG_RAX | REG_RDX | REG_R8 | REG_R9 | REG_R10 | REG_R11)
                {
                    regs.insert(dst, RegVal::Addr(target));
                } else {
                    return None;
                }
            }
            INS_MOVUPS | INS_MOVDQU | INS_MOVAPS | INS_MOVDQA | INS_MOVQ | INS_MOVSS
            | INS_MOVSD
                if insn.ops.len() == 2 =>
            {
                let Op::Mem {
                    base: REG_RCX,
                    index: REG_INVALID,
                    disp,
                    size,
                    segment: REG_INVALID,
                    ..
                } = insn.ops[0]
                else {
                    return None;
                };
                if !(0..0x10000).contains(&disp) {
                    return None;
                }
                let Op::Reg(src) = insn.ops[1] else {
                    return None;
                };
                let off = disp as u64;
                let val = *regs.get(&src)?;
                match (mnem, val) {
                    (INS_MOVUPS | INS_MOVDQU | INS_MOVAPS | INS_MOVDQA, RegVal::Zero)
                        if size == 16 =>
                    {
                        if off.is_multiple_of(8) {
                            writes.push(FieldWrite {
                                offset: off,
                                size: 8,
                                val: RegVal::Zero,
                            });
                            writes.push(FieldWrite {
                                offset: off + 8,
                                size: 8,
                                val: RegVal::Zero,
                            });
                        } else if off.is_multiple_of(4) {
                            for k in 0..4u64 {
                                writes.push(FieldWrite {
                                    offset: off + k * 4,
                                    size: 4,
                                    val: RegVal::Zero,
                                });
                            }
                        } else {
                            return None;
                        }
                    }
                    (INS_MOVQ | INS_MOVSD, RegVal::Zero) if size == 8 => {
                        if off.is_multiple_of(8) {
                            writes.push(FieldWrite {
                                offset: off,
                                size: 8,
                                val: RegVal::Zero,
                            });
                        } else if off.is_multiple_of(4) {
                            writes.push(FieldWrite {
                                offset: off,
                                size: 4,
                                val: RegVal::Zero,
                            });
                            writes.push(FieldWrite {
                                offset: off + 4,
                                size: 4,
                                val: RegVal::Zero,
                            });
                        } else {
                            return None;
                        }
                    }
                    (INS_MOVSS, RegVal::Zero) if size == 4 => {
                        writes.push(FieldWrite {
                            offset: off,
                            size: 4,
                            val: RegVal::Zero,
                        });
                    }
                    (INS_MOVSS, RegVal::ArgFloat { slot, .. }) if size == 4 => {
                        if !record_slot(&mut used_slots, slot, SlotKind::Float(4)) {
                            return None;
                        }
                        writes.push(FieldWrite {
                            offset: off,
                            size: 4,
                            val: RegVal::ArgFloat { slot, size: 4 },
                        });
                    }
                    (INS_MOVSD, RegVal::ArgFloat { slot, .. }) if size == 8 => {
                        if !record_slot(&mut used_slots, slot, SlotKind::Float(8)) {
                            return None;
                        }
                        writes.push(FieldWrite {
                            offset: off,
                            size: 8,
                            val: RegVal::ArgFloat { slot, size: 8 },
                        });
                    }
                    _ => return None,
                }
            }
            INS_MOV if insn.ops.len() == 2 => {
                if reg_is(&insn.ops[0], REG_RAX) && reg_is(&insn.ops[1], REG_RCX) {
                    returns_this = true;
                    regs.remove(&REG_RAX);
                    continue;
                }
                if let (Op::Reg(dst), Op::Imm(v)) = (insn.ops[0], insn.ops[1])
                    && matches!(
                        dst,
                        REG_EAX
                            | REG_RAX
                            | REG_EDX
                            | REG_RDX
                            | REG_AL
                            | REG_DL
                            | REG_R8D
                            | REG_R8
                            | REG_R9D
                            | REG_R9
                            | REG_R10D
                            | REG_R10
                            | REG_R11D
                            | REG_R11
                    )
                {
                    regs.insert(dst, RegVal::Imm(v as u64));
                    continue;
                }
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
                        Op::Imm(v) => RegVal::Imm(v as u64),
                        Op::Reg(r) => {
                            let rv = *regs.get(&r)?;
                            if let RegVal::ArgInt { slot, size: asz } = rv
                                && !record_slot(&mut used_slots, slot, SlotKind::Int(asz.max(size)))
                            {
                                return None;
                            }
                            rv
                        }
                        _ => return None,
                    };
                    let off = disp as u64;
                    if size == 8
                        && !off.is_multiple_of(8)
                        && off.is_multiple_of(4)
                        && matches!(val, RegVal::Zero)
                    {
                        writes.push(FieldWrite {
                            offset: off,
                            size: 4,
                            val: RegVal::Zero,
                        });
                        writes.push(FieldWrite {
                            offset: off + 4,
                            size: 4,
                            val: RegVal::Zero,
                        });
                    } else {
                        writes.push(FieldWrite {
                            offset: off,
                            size,
                            val,
                        });
                    }
                    continue;
                }
                return None;
            }
            _ => return None,
        }
    }

    if !returns_this || writes.len() < 2 {
        return None;
    }

    // Build a non-overlapping layout sorted by offset while keeping original write order for statements.
    let mut field_by_offset: HashMap<u64, (&'static str, u8)> = HashMap::new();
    for w in &writes {
        let align = u64::from(w.size);
        if w.offset % align != 0 {
            return None;
        }
        let ty = match (&w.val, w.size) {
            (RegVal::Addr(_), 8) => "void*",
            (RegVal::ArgFloat { size: 4, .. }, 4) => "float",
            (RegVal::ArgFloat { size: 8, .. }, 8) => "double",
            (_, 8) => "unsigned long long",
            (_, 4) => "unsigned int",
            (_, 2) => "unsigned short",
            (_, 1) => "unsigned char",
            _ => return None,
        };
        if let Some(&(_, prev_sz)) = field_by_offset.get(&w.offset)
            && prev_sz != w.size
        {
            return None;
        }
        field_by_offset.insert(w.offset, (ty, w.size));
    }
    let mut sorted_fields: Vec<(u64, &'static str, u8)> = field_by_offset
        .into_iter()
        .map(|(off, (ty, sz))| (off, ty, sz))
        .collect();
    sorted_fields.sort_by_key(|(off, _, _)| *off);

    let mut cursor = 0u64;
    let mut fields = String::new();
    for (off, ty, sz) in &sorted_fields {
        if *off < cursor {
            return None;
        }
        if *off > cursor {
            let pad = *off - cursor;
            fields.push_str(&format!("  char pad_{cursor:x}[{pad:#x}];\n"));
        }
        fields.push_str(&format!("  {ty} m_{off:x};\n"));
        cursor = *off + u64::from(*sz);
    }

    let mut stmts = Vec::new();
    let mut decls = Vec::new();
    let mut seen_dats = BTreeSet::new();
    for w in &writes {
        let rhs = match (&w.val, w.size) {
            (RegVal::Addr(va), 8) => {
                let dat = dat_name(*va);
                if seen_dats.insert(*va) {
                    decls.push(ExternDecl {
                        symbol: dat.clone(),
                        decl: format!("extern char {dat}[];"),
                    });
                }
                dat
            }
            (RegVal::Zero, 8) => "0ull".to_string(),
            (RegVal::Zero, 4) => "0u".to_string(),
            (RegVal::Zero, 2 | 1) => "0".to_string(),
            (RegVal::Imm(v), 8) => format!("{v:#x}ull"),
            (RegVal::Imm(v), 4) => format!("{:#x}u", *v as u32),
            (RegVal::Imm(v), 2) => format!("{:#x}", *v as u16),
            (RegVal::Imm(v), 1) => format!("{:#x}", *v as u8),
            (RegVal::ArgInt { slot, .. }, 8) => format!("(unsigned long long)a{slot}"),
            (RegVal::ArgInt { slot, .. }, 4) => format!("(unsigned int)a{slot}"),
            (RegVal::ArgInt { slot, .. }, 2) => format!("(unsigned short)a{slot}"),
            (RegVal::ArgInt { slot, .. }, 1) => format!("(unsigned char)a{slot}"),
            (RegVal::ArgFloat { slot, .. }, 4 | 8) => format!("a{slot}"),
            _ => return None,
        };
        stmts.push(format!("  self->m_{:x} = {rhs};", w.offset));
    }

    let max_slot = (2..=4)
        .rev()
        .find(|&s| used_slots[s].is_some())
        .unwrap_or(1);
    let tag = format!("L0_{address:x}");
    let mut params = vec![format!("{tag}* self")];
    for (slot, kind) in used_slots.iter().enumerate().take(max_slot + 1).skip(2) {
        let pty = match kind {
            Some(SlotKind::Float(4)) => "float",
            Some(SlotKind::Float(8)) => "double",
            Some(SlotKind::Int(1)) => "unsigned char",
            Some(SlotKind::Int(2)) => "unsigned short",
            Some(SlotKind::Int(4)) => "unsigned int",
            _ => "unsigned long long",
        };
        params.push(format!("{pty} a{slot}"));
    }

    let name = fn_name(address);
    Some(GeneratedFn {
        pattern: "plain-ctor",
        decls,
        types: format!("struct {tag} {{\n{fields}}};"),
        body: format!(
            "void* {name}({}) {{\n{}\n  return self;\n}}",
            params.join(", "),
            stmts.join("\n")
        ),
    })
}
