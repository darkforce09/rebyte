//! Pattern recogniser for reference-counted global constructors (`nmra-ref-ctor`).

use std::collections::{BTreeSet, HashMap};

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_ADD, INS_CALL, INS_INC, INS_JE, INS_LEA, INS_MOV, INS_POP, INS_PUSH, INS_RET,
    INS_SUB, INS_TEST, INS_XOR, Op, REG_INVALID, REG_RAX, REG_RCX, REG_RSP, RegId, dat_name,
    fn_name, imm_of, is_code_va, is_image_va, reg_is, reg32_to_64,
};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn};

/// Recognizes `NMRA_*` ref-counted constructors like `NMRA_10::FUN_140c290c0`:
/// writes primary vftable `[rcx] = &DAT_vft`, loads global ref-counted pointer `p = DAT_ref`,
/// if non-null executes `lock inc dword ptr [p]`, stores `p` at `[rcx + ptr_off]` and zero at
/// `[rcx + zero_off]`, calls helper `FUN_helper(&self->m_ptr)` (or `FUN_helper(self)`), returns `rcx`.
pub(in crate::systems::pattern_generator) fn recognize_nmra_ref_ctor(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() < 12 || insns.len() > 26 || !insns.last()?.is_plain(INS_RET) {
        return None;
    }
    // Must contain a `lock inc dword ptr [reg]` and a direct `call FUN_...`.
    let lock_idx = insns.iter().position(|i| i.is_lock(INS_INC))?;
    let call_idx = insns.iter().position(|i| {
        i.is_plain(INS_CALL)
            && i.ops.len() == 1
            && imm_of(&i.ops[0]).is_some_and(|v| is_code_va(image, v as u64))
    })?;
    if call_idx <= lock_idx {
        return None;
    }
    let helper_va = imm_of(&insns[call_idx].ops[0])? as u64;

    // Require `lock inc dword ptr [p_reg]` preceded by `mov p_reg, [rip + global_ref]`,
    // `test p_reg, p_reg`, `je skip`.
    let Op::Mem {
        base: p_reg,
        index: REG_INVALID,
        disp: 0,
        size: 4,
        segment: REG_INVALID,
        ..
    } = *insns[lock_idx].ops.first()?
    else {
        return None;
    };
    let mut saved_this: Option<RegId> = None;
    let mut vft_va: Option<u64> = None;
    let mut ref_global_va: Option<u64> = None;
    let mut ptr_store_off: Option<u64> = None;
    let mut zero_store_off: Option<(u64, u8)> = None;
    let mut helper_arg_off: Option<u64> = None;
    let mut lea_regs: HashMap<RegId, u64> = HashMap::new();
    let mut zero_regs: BTreeSet<RegId> = BTreeSet::new();

    for (i, insn) in insns[..insns.len() - 1].iter().enumerate() {
        if i == lock_idx || i == call_idx {
            continue;
        }
        match insn.plain_mnemonic()? {
            INS_PUSH | INS_POP | INS_SUB | INS_ADD | INS_TEST | INS_JE => {}
            INS_XOR if insn.ops.len() == 2 && insn.ops[0] == insn.ops[1] => {
                if let Op::Reg(r) = insn.ops[0] {
                    zero_regs.insert(r);
                    if let Some(r64) = reg32_to_64(r) {
                        zero_regs.insert(r64);
                    }
                }
            }
            INS_LEA if insn.ops.len() == 2 => {
                if let (Op::Reg(dst), Op::RipMem { target, .. }) = (insn.ops[0], insn.ops[1])
                    && is_image_va(image, target)
                {
                    lea_regs.insert(dst, target);
                } else if reg_is(&insn.ops[0], REG_RCX)
                    && let Op::Mem {
                        base,
                        index: REG_INVALID,
                        disp,
                        segment: REG_INVALID,
                        ..
                    } = insn.ops[1]
                    && (base == REG_RCX || saved_this == Some(base))
                    && (0..0x1000).contains(&disp)
                {
                    helper_arg_off = Some(disp as u64);
                } else {
                    return None;
                }
            }
            INS_MOV if insn.ops.len() == 2 => {
                if reg_is(&insn.ops[1], REG_RCX)
                    && let Op::Reg(r) = insn.ops[0]
                    && r != REG_RAX
                {
                    saved_this = Some(r);
                    continue;
                }
                if reg_is(&insn.ops[0], REG_RAX)
                    && saved_this.is_some_and(|st| reg_is(&insn.ops[1], st))
                {
                    continue;
                }
                if reg_is(&insn.ops[0], REG_RCX)
                    && saved_this.is_some_and(|st| reg_is(&insn.ops[1], st))
                {
                    helper_arg_off = Some(0);
                    continue;
                }
                if reg_is(&insn.ops[0], p_reg)
                    && let Op::RipMem { target, size: 8 } = insn.ops[1]
                    && is_image_va(image, target)
                {
                    ref_global_va = Some(target);
                    continue;
                }
                if let Op::Mem {
                    base,
                    index: REG_INVALID,
                    disp,
                    size,
                    segment: REG_INVALID,
                    ..
                } = insn.ops[0]
                    && (base == REG_RCX || saved_this == Some(base))
                    && disp >= 0
                {
                    let off = disp as u64;
                    match insn.ops[1] {
                        Op::Reg(src) if size == 8 && off == 0 && lea_regs.contains_key(&src) => {
                            vft_va = lea_regs.get(&src).copied();
                        }
                        Op::Reg(src) if size == 8 && src == p_reg => {
                            ptr_store_off = Some(off);
                        }
                        Op::Imm(0) if matches!(size, 4 | 8) => {
                            zero_store_off = Some((off, size));
                        }
                        Op::Reg(src) if matches!(size, 4 | 8) && zero_regs.contains(&src) => {
                            zero_store_off = Some((off, size));
                        }
                        _ => return None,
                    }
                    continue;
                }
                if matches!(insn.ops[0], Op::Mem { base: REG_RSP, .. })
                    || matches!(insn.ops[1], Op::Mem { base: REG_RSP, .. })
                {
                    continue;
                }
                return None;
            }
            _ => return None,
        }
    }

    let vft = vft_va?;
    let ref_g = ref_global_va?;
    let ptr_off = ptr_store_off?;
    let arg_off = helper_arg_off?;
    if ptr_off < 8 || ptr_off % 8 != 0 || (arg_off != 0 && arg_off != ptr_off) {
        return None;
    }

    let mut fields = String::from("  void* vftable;\n");
    let mut cursor = 8u64;
    if ptr_off > cursor {
        fields.push_str(&format!("  char pad_8[{:#x}];\n", ptr_off - cursor));
    }
    fields.push_str("  long volatile* m_ref;\n");
    cursor = ptr_off + 8;
    let zero_stmt = if let Some((zoff, zsz)) = zero_store_off {
        if zoff < cursor || zoff % u64::from(zsz) != 0 {
            return None;
        }
        if zoff > cursor {
            fields.push_str(&format!("  char pad_{cursor:x}[{:#x}];\n", zoff - cursor));
        }
        let zty = if zsz == 8 {
            "unsigned long long"
        } else {
            "int"
        };
        fields.push_str(&format!("  {zty} m_z;\n"));
        "\n  self->m_z = 0;"
    } else {
        ""
    };

    let vft_dat = dat_name(vft);
    let ref_dat = dat_name(ref_g);
    let helper_fn = fn_name(helper_va);
    let tag = format!("L0_{address:x}");
    let name = fn_name(address);
    let call_arg = if arg_off == 0 { "self" } else { "&self->m_ref" };
    Some(GeneratedFn {
        pattern: "nmra-ref-ctor",
        decls: vec![
            ExternDecl {
                symbol: vft_dat.clone(),
                decl: format!("extern char {vft_dat}[];"),
            },
            ExternDecl {
                symbol: ref_dat.clone(),
                decl: format!("extern long volatile* {ref_dat};"),
            },
            ExternDecl {
                symbol: helper_fn.clone(),
                decl: format!("void {helper_fn}(void*);"),
            },
        ],
        types: format!("struct {tag} {{\n{fields}}};"),
        body: format!(
            "void* {name}({tag}* self) {{\n  self->vftable = {vft_dat};\n  long volatile* p = {ref_dat};\n  if (p) {{\n    _InterlockedIncrement(p);\n  }}\n  self->m_ref = p;{zero_stmt}\n  {helper_fn}({call_arg});\n  return self;\n}}"
        ),
    })
}
