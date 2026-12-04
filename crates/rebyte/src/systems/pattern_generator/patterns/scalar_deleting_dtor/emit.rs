//! Epilogue verification and C++ emission for scalar deleting destructors.

use std::collections::{BTreeSet, HashMap};

use super::delete_kind::DeleteKind;
use super::scan::DtorStep;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_ADD, INS_MOV, INS_POP, Op, REG_RAX, REG_RSP, RegId, dat_name, fn_name, reg_is,
};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn};

/// Verifies the epilogue (`done_idx..len-1`): must set `rax = saved_this` and restore stack/regs.
pub(super) fn verify_epilogue(epilogue_insns: &[DecodedInsn], saved_this: RegId) -> bool {
    let mut sets_rax = false;
    for insn in epilogue_insns {
        match insn.plain_mnemonic() {
            Some(INS_MOV) if insn.ops.len() == 2 => {
                if reg_is(&insn.ops[0], REG_RAX) && reg_is(&insn.ops[1], saved_this) {
                    sets_rax = true;
                } else if matches!(insn.ops[1], Op::Mem { base: REG_RSP, .. }) {
                    // restoring saved reg from shadow space
                } else {
                    return false;
                }
            }
            Some(INS_ADD) if insn.ops.len() == 2 && reg_is(&insn.ops[0], REG_RSP) => {}
            Some(INS_POP) => {}
            _ => return false,
        }
    }
    sets_rax
}

pub(super) fn emit_scalar_deleting_dtor(
    address: u64,
    steps: &[DtorStep],
    delete_kind: DeleteKind,
) -> Option<GeneratedFn> {
    let name = fn_name(address);

    // Preserve exact legacy pattern names and C++ for the two classic 1-step patterns.
    if let DeleteKind::DirectSized {
        target: del_call,
        size: del_size,
    } = &delete_kind
    {
        let del_fn = fn_name(*del_call);
        if steps.len() == 1 {
            match &steps[0] {
                DtorStep::CallDtor { offset: 0, target } => {
                    let dtor_fn = fn_name(*target);
                    return Some(GeneratedFn {
                        pattern: "scalar-deleting-dtor-call",
                        decls: vec![
                            ExternDecl {
                                symbol: dtor_fn.clone(),
                                decl: format!("void {dtor_fn}(void*);"),
                            },
                            ExternDecl {
                                symbol: del_fn.clone(),
                                decl: format!("void {del_fn}(void*, unsigned long long);"),
                            },
                        ],
                        types: String::new(),
                        body: format!(
                            "void* {name}(void* self, unsigned int flags) {{\n  {dtor_fn}(self);\n  if (flags & 1u) {{\n    {del_fn}(self, {del_size:#x}ull);\n  }}\n  return self;\n}}"
                        ),
                    });
                }
                DtorStep::WriteVft { offset: 0, vft_va } => {
                    let vft_dat = dat_name(*vft_va);
                    let tag = format!("L0_{address:x}");
                    return Some(GeneratedFn {
                        pattern: "scalar-deleting-dtor-vtable",
                        decls: vec![
                            ExternDecl {
                                symbol: vft_dat.clone(),
                                decl: format!("extern char {vft_dat}[];"),
                            },
                            ExternDecl {
                                symbol: del_fn.clone(),
                                decl: format!("void {del_fn}(void*, unsigned long long);"),
                            },
                        ],
                        types: format!("struct {tag} {{ void* vftable; }};"),
                        body: format!(
                            "void* {name}({tag}* self, unsigned int flags) {{\n  self->vftable = {vft_dat};\n  if (flags & 1u) {{\n    {del_fn}(self, {del_size:#x}ull);\n  }}\n  return self;\n}}"
                        ),
                    });
                }
                _ => {}
            }
        }
    }

    // Generalized `scalar-deleting-dtor-seq`: build a clean non-overlapping struct covering
    // all written fields and subobject offsets.
    let mut field_specs: HashMap<u64, (&'static str, u8)> = HashMap::new();
    for step in steps {
        match *step {
            DtorStep::WriteVft { offset, .. } => {
                if offset % 8 != 0 {
                    return None;
                }
                field_specs.insert(offset, ("void*", 8));
            }
            DtorStep::WriteZero { offset, size } => {
                if offset % u64::from(size) != 0 {
                    return None;
                }
                let ty = match size {
                    1 => "unsigned char",
                    2 => "unsigned short",
                    4 => "unsigned int",
                    8 => "unsigned long long",
                    _ => return None,
                };
                field_specs.entry(offset).or_insert((ty, size));
            }
            DtorStep::CallDtor { offset, .. } => {
                if offset > 0 {
                    field_specs.entry(offset).or_insert(("char", 1));
                }
            }
        }
    }
    let mut sorted_fields: Vec<(u64, &'static str, u8)> = field_specs
        .into_iter()
        .map(|(off, (ty, sz))| (off, ty, sz))
        .collect();
    sorted_fields.sort_by_key(|(off, _, _)| *off);
    let mut cursor = 0u64;
    let mut fields_str = String::new();
    for &(off, ty, sz) in &sorted_fields {
        if off < cursor {
            return None;
        }
        if off > cursor {
            let pad = off - cursor;
            fields_str.push_str(&format!("  char pad_{cursor:x}[{pad:#x}];\n"));
        }
        fields_str.push_str(&format!("  {ty} m_{off:x};\n"));
        cursor = off + u64::from(sz);
    }
    if fields_str.is_empty() {
        fields_str.push_str("  char m_0;\n");
    }

    let mut decls: Vec<ExternDecl> = Vec::new();
    let mut seen_syms: BTreeSet<String> = BTreeSet::new();
    let mut stmts: Vec<String> = Vec::new();
    for step in steps {
        match *step {
            DtorStep::WriteVft { offset, vft_va } => {
                let dat = dat_name(vft_va);
                if seen_syms.insert(dat.clone()) {
                    decls.push(ExternDecl {
                        symbol: dat.clone(),
                        decl: format!("extern char {dat}[];"),
                    });
                }
                stmts.push(format!("  self->m_{offset:x} = {dat};"));
            }
            DtorStep::WriteZero { offset, size } => {
                let zero = match size {
                    8 => "0ull",
                    4 => "0u",
                    _ => "0",
                };
                stmts.push(format!("  self->m_{offset:x} = {zero};"));
            }
            DtorStep::CallDtor { offset, target } => {
                let callee = fn_name(target);
                if seen_syms.insert(callee.clone()) {
                    decls.push(ExternDecl {
                        symbol: callee.clone(),
                        decl: format!("void {callee}(void*);"),
                    });
                }
                if offset == 0 {
                    stmts.push(format!("  {callee}(self);"));
                } else {
                    stmts.push(format!("  {callee}(&self->m_{offset:x});"));
                }
            }
        }
    }

    let tag = format!("L0_{address:x}");
    let mut types = format!("struct {tag} {{\n{fields_str}}};");
    let del_stmt = match delete_kind {
        DeleteKind::DirectSized { target, size } => {
            let del_fn = fn_name(target);
            if seen_syms.insert(del_fn.clone()) {
                decls.push(ExternDecl {
                    symbol: del_fn.clone(),
                    decl: format!("void {del_fn}(void*, unsigned long long);"),
                });
            }
            format!("{del_fn}(self, {size:#x}ull);")
        }
        DeleteKind::DirectUnsized { target } => {
            let del_fn = fn_name(target);
            if seen_syms.insert(del_fn.clone()) {
                decls.push(ExternDecl {
                    symbol: del_fn.clone(),
                    decl: format!("void {del_fn}(void*);"),
                });
            }
            format!("{del_fn}(self);")
        }
        DeleteKind::EngineMemAlloc {
            alloc_ptr_va,
            slot_off,
        } => {
            let alloc_sym = format!("PTR_{alloc_ptr_va:x}");
            let alloc_ty = format!("L0Alloc_{address:x}");
            let slot_idx = slot_off / 8;
            let mut slots = String::new();
            for i in 0..slot_idx {
                slots.push_str(&format!("  virtual void slot_{i}() = 0;\n"));
            }
            slots.push_str("  virtual void free_mem(void*) = 0;\n");
            types.push_str(&format!("\nstruct {alloc_ty} {{\n{slots}}};"));
            if seen_syms.insert(alloc_sym.clone()) {
                decls.push(ExternDecl {
                    symbol: alloc_sym.clone(),
                    decl: format!("extern {alloc_ty}* {alloc_sym};"),
                });
            }
            format!("{alloc_sym}->free_mem(self);")
        }
    };

    Some(GeneratedFn {
        pattern: "scalar-deleting-dtor-seq",
        decls,
        types,
        body: format!(
            "void* {name}({tag}* self, unsigned int flags) {{\n{}\n  if (flags & 1u) {{\n    {del_stmt}\n  }}\n  return self;\n}}",
            stmts.join("\n")
        ),
    })
}
