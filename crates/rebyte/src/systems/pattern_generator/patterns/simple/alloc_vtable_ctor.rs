//! Pattern recogniser for allocator-plus-vtable factory constructors (`alloc-vtable-ctor`).

use std::collections::{BTreeSet, HashMap};

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_ADD, INS_CALL, INS_JE, INS_LEA, INS_MOV, INS_RET, INS_SUB, INS_TEST, INS_XOR,
    Op, REG_EAX, REG_EDX, REG_INVALID, REG_RAX, REG_RCX, REG_RDX, REG_RSP, RegId, dat_name,
    fn_name, imm_of, is_image_va, reg_is, reg32_to_64,
};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn, engine_mem_alloc_ptr};

/// Recognizes factory / `InvokerLambda` allocator constructors:
/// allocates `N` bytes via `MemAlloc(N)`, checks non-null,
/// stores primary vftable `[rax] = &DAT_vft` (and optional zero/param fields), returns `rax`.
pub(in crate::systems::pattern_generator) fn recognize_alloc_vtable_ctor(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    let alloc_ptr = engine_mem_alloc_ptr()?;
    if insns.len() < 8 || insns.len() > 22 || !insns.last()?.is_plain(INS_RET) {
        return None;
    }
    // Locate `mov rcx, [rip + alloc_ptr]`, `mov rax, [rcx]`, `mov edx, N`, `call [rax + 8]`.
    let mem_idx = insns.iter().position(|i| {
        i.is_plain(INS_MOV)
            && matches!(
                i.ops.as_slice(),
                [Op::Reg(REG_RCX), Op::RipMem { target, size: 8 }]
                    if *target == alloc_ptr
            )
    })?;
    let call_idx = insns[mem_idx + 1..].iter().position(|i| {
        i.is_plain(INS_CALL)
            && matches!(
                i.ops.as_slice(),
                [Op::Mem {
                    base: REG_RAX,
                    index: REG_INVALID,
                    disp: 8,
                    size: 8,
                    segment: REG_INVALID,
                    ..
                }]
            )
    })? + mem_idx
        + 1;
    // Extract allocation size from `mov edx/rdx, imm` before `call_idx`.
    let mut alloc_size: Option<u64> = None;
    for insn in &insns[..call_idx] {
        match insn.plain_mnemonic()? {
            INS_SUB if reg_is(insn.ops.first()?, REG_RSP) => {}
            INS_MOV if insn.ops.len() == 2 => {
                if (reg_is(&insn.ops[0], REG_EDX) || reg_is(&insn.ops[0], REG_RDX))
                    && let Some(sz) = imm_of(&insn.ops[1])
                    && sz > 0
                    && sz <= 0x10000
                {
                    alloc_size = Some(sz as u64);
                } else if matches!(
                    insn.ops.as_slice(),
                    [Op::Reg(REG_RCX), Op::RipMem { target, size: 8 }]
                        if *target == alloc_ptr
                ) || matches!(
                    insn.ops.as_slice(),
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
                ) {
                    // ok
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }
    let alloc_size = alloc_size?;

    // Post-call: must be `test rax, rax; je done; ... writes to [rax + off] ...; done: add rsp, ...; ret`
    let after = &insns[call_idx + 1..];
    if after.len() < 4 {
        return None;
    }
    let mut pos = 0usize;
    let mut check_null = false;
    let mut done_addr: Option<u64> = None;
    if after[0].is_plain(INS_TEST)
        && after[0].ops.len() == 2
        && reg_is(&after[0].ops[0], REG_RAX)
        && reg_is(&after[0].ops[1], REG_RAX)
        && after[1].is_plain(INS_JE)
    {
        check_null = true;
        done_addr = imm_of(after[1].ops.first()?).map(|v| v as u64);
        pos = 2;
    }

    let epilogue_idx = after.len() - 2;
    if !after[epilogue_idx].is_plain(INS_ADD) || !reg_is(after[epilogue_idx].ops.first()?, REG_RSP)
    {
        return None;
    }
    if let Some(da) = done_addr
        && after[epilogue_idx].address != da
    {
        return None;
    }

    let mut lea_regs: HashMap<RegId, u64> = HashMap::new();
    let mut zero_regs: BTreeSet<RegId> = BTreeSet::new();
    let mut writes: Vec<(u64, u8, Option<u64>, u64)> = Vec::new(); // (off, sz, addr_va, imm)

    for insn in &after[pos..epilogue_idx] {
        match insn.plain_mnemonic()? {
            INS_LEA if insn.ops.len() == 2 => {
                if let (Op::Reg(r), Op::RipMem { target, .. }) = (insn.ops[0], insn.ops[1])
                    && is_image_va(image, target)
                    && r != REG_RAX
                {
                    lea_regs.insert(r, target);
                    zero_regs.remove(&r);
                } else {
                    return None;
                }
            }
            INS_XOR if insn.ops.len() == 2 && insn.ops[0] == insn.ops[1] => {
                if let Op::Reg(r) = insn.ops[0]
                    && r != REG_RAX
                    && r != REG_EAX
                {
                    zero_regs.insert(r);
                    lea_regs.remove(&r);
                    if let Some(r64) = reg32_to_64(r) {
                        zero_regs.insert(r64);
                        lea_regs.remove(&r64);
                    }
                } else {
                    return None;
                }
            }
            INS_MOV if insn.ops.len() == 2 => {
                if let Op::Mem {
                    base: REG_RAX,
                    index: REG_INVALID,
                    disp,
                    size,
                    segment: REG_INVALID,
                    ..
                } = insn.ops[0]
                    && disp >= 0
                    && (disp as u64) + u64::from(size) <= alloc_size
                    && matches!(size, 1 | 2 | 4 | 8)
                {
                    match insn.ops[1] {
                        Op::Imm(v) => writes.push((disp as u64, size, None, v as u64)),
                        Op::Reg(r) => {
                            if let Some(&va) = lea_regs.get(&r) {
                                if size != 8 {
                                    return None;
                                }
                                writes.push((disp as u64, 8, Some(va), 0));
                            } else if zero_regs.contains(&r) {
                                writes.push((disp as u64, size, None, 0));
                            } else {
                                return None;
                            }
                        }
                        _ => return None,
                    }
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }

    if writes.is_empty() || !writes.iter().any(|(_, _, va, _)| va.is_some()) {
        return None;
    }
    writes.sort_by_key(|(off, _, _, _)| *off);
    let mut cursor = 0u64;
    let mut fields = String::new();
    let mut stmts = Vec::new();
    let mut decls = Vec::new();
    let mut seen_dats = BTreeSet::new();
    for (off, sz, va_opt, imm) in &writes {
        if *off < cursor || *off % u64::from(*sz) != 0 {
            return None;
        }
        if *off > cursor {
            fields.push_str(&format!("  char pad_{cursor:x}[{:#x}];\n", off - cursor));
        }
        let (ty, rhs) = match (va_opt, sz) {
            (Some(va), 8) => {
                let dat = dat_name(*va);
                if seen_dats.insert(*va) {
                    decls.push(ExternDecl {
                        symbol: dat.clone(),
                        decl: format!("extern char {dat}[];"),
                    });
                }
                ("void*", dat)
            }
            (None, 8) => ("unsigned long long", format!("{imm:#x}ull")),
            (None, 4) => ("unsigned int", format!("{:#x}u", *imm as u32)),
            (None, 2) => ("unsigned short", format!("{:#x}", *imm as u16)),
            (None, 1) => ("unsigned char", format!("{:#x}", *imm as u8)),
            _ => return None,
        };
        fields.push_str(&format!("  {ty} m_{off:x};\n"));
        stmts.push(format!("    p->m_{off:x} = {rhs};"));
        cursor = off + u64::from(*sz);
    }

    let tag = format!("L0_{address:x}");
    let name = fn_name(address);
    let init_block = if check_null {
        format!("  if (p) {{\n{}\n  }}", stmts.join("\n"))
    } else {
        stmts
            .iter()
            .map(|s| s.trim_start_matches("  "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    Some(GeneratedFn {
        pattern: "alloc-vtable-ctor",
        decls,
        types: format!("struct {tag} {{\n{fields}}};"),
        body: format!(
            "void* {name}() {{\n  {tag}* p = ({tag}*)MemAlloc({alloc_size:#x}ull);\n{init_block}\n  return p;\n}}"
        ),
    })
}
