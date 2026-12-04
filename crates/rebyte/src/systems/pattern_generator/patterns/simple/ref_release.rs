//! Pattern recognisers for atomic reference-counted member and global release functions.

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_ADD, INS_CALL, INS_CMP, INS_JE, INS_JNE, INS_LEA, INS_MOV, INS_RET, INS_SUB,
    INS_TEST, INS_XADD, Op, REG_EAX, REG_INVALID, REG_RAX, REG_RCX, REG_RDX, REG_RSP, RegId,
    dat_name, fn_name, imm_of, is_code_va, is_image_va, make_struct_for_field, reg_is,
};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn, engine_mem_alloc_ptr};

fn is_mem_free_seq(mid: &[DecodedInsn]) -> bool {
    let Some(alloc_ptr) = engine_mem_alloc_ptr() else {
        return false;
    };
    mid.len() == 3
        && mid[0].is_plain(INS_MOV)
        && matches!(
            mid[0].ops.as_slice(),
            [Op::Reg(REG_RCX), Op::RipMem { target, size: 8 }] if *target == alloc_ptr
        )
        && mid[1].is_plain(INS_MOV)
        && matches!(
            mid[1].ops.as_slice(),
            [
                Op::Reg(REG_RAX),
                Op::Mem {
                    base: REG_RCX,
                    index: REG_INVALID,
                    disp: 0,
                    size: 8,
                    segment: REG_INVALID,
                    ..
                }
            ]
        )
        && mid[2].is_plain(INS_CALL)
        && matches!(
            mid[2].ops.as_slice(),
            [Op::Mem {
                base: REG_RAX,
                index: REG_INVALID,
                disp: 0x18,
                size: 8,
                segment: REG_INVALID,
                ..
            }]
        )
}

fn is_refcount_destroy_seq(mid: &[DecodedInsn]) -> bool {
    mid.len() == 2
        && mid[0].is_plain(INS_MOV)
        && matches!(
            mid[0].ops.as_slice(),
            [
                Op::Reg(REG_RAX),
                Op::Mem {
                    base: REG_RCX,
                    index: REG_INVALID,
                    disp: 0,
                    size: 8,
                    segment: REG_INVALID,
                    ..
                }
            ]
        )
        && mid[1].is_plain(INS_CALL)
        && matches!(
            mid[1].ops.as_slice(),
            [Op::Mem {
                base: REG_RAX,
                index: REG_INVALID,
                disp: 8,
                size: 8,
                segment: REG_INVALID,
                ..
            }]
        )
}

fn parse_direct_free_call(mid: &[DecodedInsn], ptr_reg: RegId) -> Option<u64> {
    match mid {
        [c] if c.is_plain(INS_CALL) && ptr_reg == REG_RCX => {
            imm_of(c.ops.first()?).map(|v| v as u64)
        }
        [m, c]
            if m.is_plain(INS_MOV)
                && reg_is(m.ops.first()?, REG_RCX)
                && reg_is(m.ops.get(1)?, REG_RDX)
                && c.is_plain(INS_CALL) =>
        {
            imm_of(c.ops.first()?).map(|v| v as u64)
        }
        _ => None,
    }
}

/// Recognizes `Ref<T>` / `RString` member destructors/releasers:
/// loads `p = self->m_off`, if non-null executes `lock xadd [p + ref_off], -1`,
/// and when previous count == 1 calls `p->Destroy()`, `MemFree(p)`, or `FUN_free(p)`
/// (with optional `self->m_off = nullptr`).
pub(in crate::systems::pattern_generator) fn recognize_ref_member_release(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() < 11 || insns.len() > 19 || !insns.last()?.is_plain(INS_RET) {
        return None;
    }
    if !insns[0].is_plain(INS_SUB) || !reg_is(insns[0].ops.first()?, REG_RSP) {
        return None;
    }
    // `mov ptr_reg, [rcx + field_off]`
    let (ptr_reg, field_off) = match (insns[1].plain_mnemonic()?, insns[1].ops.as_slice()) {
        (
            INS_MOV,
            [
                Op::Reg(r),
                Op::Mem {
                    base: REG_RCX,
                    index: REG_INVALID,
                    disp,
                    size: 8,
                    segment: REG_INVALID,
                    ..
                },
            ],
        ) if (0..0x10000).contains(disp) && (*r == REG_RDX || *r == REG_RCX) => (*r, *disp as u64),
        _ => return None,
    };
    if !insns[2].is_plain(INS_TEST)
        || insns[2].ops.len() != 2
        || !reg_is(&insns[2].ops[0], ptr_reg)
        || !reg_is(&insns[2].ops[1], ptr_reg)
    {
        return None;
    }
    if !insns[3].is_plain(INS_JE) {
        return None;
    }
    let done_addr = imm_of(insns[3].ops.first()?)? as u64;
    if !insns[4].is_plain(INS_MOV)
        || !reg_is(insns[4].ops.first()?, REG_EAX)
        || imm_of(insns[4].ops.get(1)?).map(|v| v as u32) != Some(0xffff_ffff)
    {
        return None;
    }
    if !insns[5].is_lock(INS_XADD) || insns[5].ops.len() != 2 {
        return None;
    }
    let Op::Mem {
        base,
        index: REG_INVALID,
        disp: ref_off,
        size: 4,
        segment: REG_INVALID,
        ..
    } = insns[5].ops[0]
    else {
        return None;
    };
    if base != ptr_reg || !matches!(ref_off, 0 | 8) || !reg_is(&insns[5].ops[1], REG_EAX) {
        return None;
    }
    if !insns[6].is_plain(INS_CMP)
        || !reg_is(insns[6].ops.first()?, REG_EAX)
        || imm_of(insns[6].ops.get(1)?) != Some(1)
    {
        return None;
    }
    if !insns[7].is_plain(INS_JNE) {
        return None;
    }
    let jne_target = imm_of(insns[7].ops.first()?)? as u64;
    let epilogue_idx = insns.len() - 2;
    if !insns[epilogue_idx].is_plain(INS_ADD) || !reg_is(insns[epilogue_idx].ops.first()?, REG_RSP)
    {
        return None;
    }
    if insns[epilogue_idx].address != done_addr || jne_target != done_addr {
        return None;
    }

    let mid = &insns[8..epilogue_idx];
    let tag = format!("L0_{address:x}");
    let name = fn_name(address);

    // Variant A (RStringData, ref_off == 0): `MemFree(p)`
    if ref_off == 0 && ptr_reg == REG_RDX && is_mem_free_seq(mid) {
        return Some(GeneratedFn {
            pattern: "ref-member-release",
            decls: Vec::new(),
            types: make_struct_for_field(&tag, field_off, "RStringData*", "ref"),
            body: format!(
                "void {name}({tag}* self) {{\n  RStringData* p = self->ref;\n  if (p && _InterlockedExchangeAdd(&p->refs, -1) == 1) {{\n    MemFree(p);\n  }}\n}}"
            ),
        });
    }

    // Variant B (RefCountBase, ref_off == 8): `p->Destroy()`
    if ref_off == 8 && ptr_reg == REG_RCX && is_refcount_destroy_seq(mid) {
        return Some(GeneratedFn {
            pattern: "ref-member-release",
            decls: Vec::new(),
            types: make_struct_for_field(&tag, field_off, "RefCountBase*", "ref"),
            body: format!(
                "void {name}({tag}* self) {{\n  RefCountBase* p = self->ref;\n  if (p && _InterlockedExchangeAdd(&p->refs, -1) == 1) {{\n    p->Destroy();\n  }}\n}}"
            ),
        });
    }

    // Variant C (ref_off == 0): direct `call FUN_<free>(p)`
    if ref_off == 0
        && let Some(free_va) = parse_direct_free_call(mid, ptr_reg)
        && is_code_va(image, free_va)
    {
        let free_fn = fn_name(free_va);
        return Some(GeneratedFn {
            pattern: "ref-member-release",
            decls: vec![ExternDecl {
                symbol: free_fn.clone(),
                decl: format!("void {free_fn}(void*);"),
            }],
            types: make_struct_for_field(&tag, field_off, "RStringData*", "ref"),
            body: format!(
                "void {name}({tag}* self) {{\n  RStringData* p = self->ref;\n  if (p && _InterlockedExchangeAdd(&p->refs, -1) == 1) {{\n    {free_fn}(p);\n  }}\n}}"
            ),
        });
    }

    None
}

/// Recognizes static `RString` / ref-counted `atexit` global release:
/// `sub rsp, 0x28; mov rdx, [rip+G]; test rdx, rdx; je done; mov eax, -1; lock xadd [rdx], eax;
///  cmp eax, 1; jne clr; mov rcx, [rip+PTR_1420c20c8]; mov rax, [rcx]; call [rax+0x18];
///  clr: mov qword ptr [rip+G], 0; done: add rsp, 0x28; ret`
pub(in crate::systems::pattern_generator) fn recognize_atomic_global_release(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() < 12 || insns.len() > 18 || !insns.last()?.is_plain(INS_RET) {
        return None;
    }
    if !insns[0].is_plain(INS_SUB) || !reg_is(insns[0].ops.first()?, REG_RSP) {
        return None;
    }
    let (ptr_reg, global_va) = match (insns[1].plain_mnemonic()?, insns[1].ops.as_slice()) {
        (INS_MOV, [Op::Reg(r), Op::RipMem { target, size: 8 }])
            if is_image_va(image, *target) && (*r == REG_RDX || *r == REG_RCX) =>
        {
            (*r, *target)
        }
        _ => return None,
    };
    if !insns[2].is_plain(INS_TEST)
        || insns[2].ops.len() != 2
        || !reg_is(&insns[2].ops[0], ptr_reg)
        || !reg_is(&insns[2].ops[1], ptr_reg)
    {
        return None;
    }
    if !insns[3].is_plain(INS_JE) {
        return None;
    }
    let done_addr = imm_of(insns[3].ops.first()?)? as u64;
    // `mov eax, -1 (0xffffffff); lock xadd [ptr_reg + ref_off], eax; cmp eax, 1; jne clear`
    if !insns[4].is_plain(INS_MOV)
        || !reg_is(insns[4].ops.first()?, REG_EAX)
        || imm_of(insns[4].ops.get(1)?).map(|v| v as u32) != Some(0xffff_ffff)
    {
        return None;
    }
    if !insns[5].is_lock(INS_XADD) || insns[5].ops.len() != 2 {
        return None;
    }
    let Op::Mem {
        base,
        index: REG_INVALID,
        disp: ref_off,
        size: 4,
        segment: REG_INVALID,
        ..
    } = insns[5].ops[0]
    else {
        return None;
    };
    if base != ptr_reg || !matches!(ref_off, 0 | 8) || !reg_is(&insns[5].ops[1], REG_EAX) {
        return None;
    }
    if !insns[6].is_plain(INS_CMP)
        || !reg_is(insns[6].ops.first()?, REG_EAX)
        || imm_of(insns[6].ops.get(1)?) != Some(1)
    {
        return None;
    }
    if !insns[7].is_plain(INS_JNE) {
        return None;
    }
    let clear_addr = imm_of(insns[7].ops.first()?)? as u64;
    let clear_idx = insns.iter().position(|i| i.address == clear_addr)?;
    let done_idx = insns.iter().position(|i| i.address == done_addr)?;
    if done_idx < clear_idx || done_idx >= insns.len() - 1 {
        return None;
    }

    // Optional trailing `lea rax, [rip+VFT]; mov [rip+SLOT], rax` between `done_idx` and `add rsp`.
    let epilogue_idx = insns.len() - 2;
    if !insns[epilogue_idx].is_plain(INS_ADD) || !reg_is(insns[epilogue_idx].ops.first()?, REG_RSP)
    {
        return None;
    }
    let trailing_store: Option<(u64, u64)> = if done_idx == epilogue_idx {
        None
    } else if done_idx + 2 == epilogue_idx {
        match (
            insns[done_idx].plain_mnemonic()?,
            insns[done_idx].ops.as_slice(),
            insns[done_idx + 1].plain_mnemonic()?,
            insns[done_idx + 1].ops.as_slice(),
        ) {
            (
                INS_LEA,
                [Op::Reg(r1), Op::RipMem { target: vft, .. }],
                INS_MOV,
                [
                    Op::RipMem {
                        target: slot,
                        size: 8,
                    },
                    Op::Reg(r2),
                ],
            ) if r1 == r2 && is_image_va(image, *vft) && is_image_va(image, *slot) => {
                Some((*slot, *vft))
            }
            _ => return None,
        }
    } else {
        return None;
    };

    // Verify clear instruction zeroes `global_va` (or clear_idx == done_idx when no zeroing).
    let clears_global = if clear_idx + 1 == done_idx {
        insns[clear_idx].is_plain(INS_MOV)
            && matches!(
                insns[clear_idx].ops.as_slice(),
                [Op::RipMem { target, size: 8 }, Op::Imm(0)] if *target == global_va
            )
    } else if clear_idx == done_idx {
        false
    } else {
        return None;
    };

    // Inspect the destroy/free sequence between `8..clear_idx`.
    let mid = &insns[8..clear_idx];
    let name = fn_name(address);
    let gdat = dat_name(global_va);
    let clear_stmt = if clears_global {
        format!("\n    {gdat} = nullptr;")
    } else {
        String::new()
    };
    let mut extra_decls: Vec<ExternDecl> = Vec::new();
    let tail_stmt = if let Some((slot_va, vft_va)) = trailing_store {
        let sdat = dat_name(slot_va);
        let vdat = dat_name(vft_va);
        extra_decls.push(ExternDecl {
            symbol: sdat.clone(),
            decl: format!("extern void* {sdat};"),
        });
        extra_decls.push(ExternDecl {
            symbol: vdat.clone(),
            decl: format!("extern char {vdat}[];"),
        });
        format!("\n  {sdat} = {vdat};")
    } else {
        String::new()
    };

    // Variant A (RStringData, ref_off == 0): `MemFree(p)` via `PTR_1420c20c8`
    if ref_off == 0 && ptr_reg == REG_RDX && is_mem_free_seq(mid) {
        let mut decls = vec![ExternDecl {
            symbol: gdat.clone(),
            decl: format!("extern RStringData* {gdat};"),
        }];
        decls.extend(extra_decls);
        return Some(GeneratedFn {
            pattern: "atomic-global-release",
            decls,
            types: String::new(),
            body: format!(
                "void {name}() {{\n  RStringData* p = {gdat};\n  if (p) {{\n    if (_InterlockedExchangeAdd(&p->refs, -1) == 1) {{\n      MemFree(p);\n    }}{clear_stmt}\n  }}{tail_stmt}\n}}"
            ),
        });
    }

    // Variant B (RefCountBase, ref_off == 8): `mov rax, [rcx]; call [rax+8]` -> `p->Destroy()`
    if ref_off == 8 && ptr_reg == REG_RCX && is_refcount_destroy_seq(mid) {
        let mut decls = vec![ExternDecl {
            symbol: gdat.clone(),
            decl: format!("extern RefCountBase* {gdat};"),
        }];
        decls.extend(extra_decls);
        return Some(GeneratedFn {
            pattern: "atomic-global-release",
            decls,
            types: String::new(),
            body: format!(
                "void {name}() {{\n  RefCountBase* p = {gdat};\n  if (p) {{\n    if (_InterlockedExchangeAdd(&p->refs, -1) == 1) {{\n      p->Destroy();\n    }}{clear_stmt}\n  }}{tail_stmt}\n}}"
            ),
        });
    }

    // Variant C (ref_off == 0): direct `call FUN_<free>(p)` (with optional `mov rcx, rdx`)
    if ref_off == 0
        && let Some(free_va) = parse_direct_free_call(mid, ptr_reg)
        && is_code_va(image, free_va)
    {
        let free_fn = fn_name(free_va);
        let mut decls = vec![
            ExternDecl {
                symbol: gdat.clone(),
                decl: format!("extern RStringData* {gdat};"),
            },
            ExternDecl {
                symbol: free_fn.clone(),
                decl: format!("void {free_fn}(void*);"),
            },
        ];
        decls.extend(extra_decls);
        return Some(GeneratedFn {
            pattern: "atomic-global-release",
            decls,
            types: String::new(),
            body: format!(
                "void {name}() {{\n  RStringData* p = {gdat};\n  if (p) {{\n    if (_InterlockedExchangeAdd(&p->refs, -1) == 1) {{\n      {free_fn}(p);\n    }}{clear_stmt}\n  }}{tail_stmt}\n}}"
            ),
        });
    }

    None
}
