//! C++ statement and function emission for composite destructors.

use std::collections::BTreeSet;

use super::cleanup_actions::{CompStep, DeleteAction, FreeAction};
use super::field_layout::{DtorFieldLayout, FieldTy};
use crate::systems::pattern_generator::decoded_insn::{dat_name, fn_name};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn};

pub(super) fn emit_composite_dtor(
    address: u64,
    steps: &[CompStep],
    layout: &DtorFieldLayout,
    has_delete_guard: bool,
    returns_this: bool,
) -> Option<GeneratedFn> {
    let fields = &layout.fields;
    let mut decls: Vec<ExternDecl> = Vec::new();
    let mut seen_syms: BTreeSet<String> = BTreeSet::new();
    let mut stmts: Vec<String> = Vec::new();

    for (idx_step, step) in steps.iter().enumerate() {
        match step {
            CompStep::WriteVft { offset, vft_va } => {
                let dat = dat_name(*vft_va);
                if seen_syms.insert(dat.clone()) {
                    decls.push(ExternDecl {
                        symbol: dat.clone(),
                        decl: format!("extern char {dat}[];"),
                    });
                }
                let fty = fields[offset];
                if fty == FieldTy::VoidPtr {
                    stmts.push(format!("  self->m_{offset:x} = {dat};"));
                } else {
                    stmts.push(format!("  self->m_{offset:x} = ({}){dat};", fty.cpp()));
                }
            }
            CompStep::WriteZero { offset, .. } => {
                let z = fields[offset].zero_expr();
                stmts.push(format!("  self->m_{offset:x} = {z};"));
            }
            CompStep::CallDtor { offset, target } => {
                let callee = fn_name(*target);
                if seen_syms.insert(callee.clone()) {
                    decls.push(ExternDecl {
                        symbol: callee.clone(),
                        decl: format!("void {callee}(void*);"),
                    });
                }
                if *offset == 0 {
                    stmts.push(format!("  {callee}(self);"));
                } else {
                    stmts.push(format!("  {callee}(&self->m_{offset:x});"));
                }
            }
            CompStep::RefRelease {
                field_off,
                ref_off,
                action,
                post_zeros,
            } => {
                let pvar = format!("p_{idx_step}");
                let pty = if *ref_off == 0 {
                    "RStringData*"
                } else {
                    "RefCountBase*"
                };
                let fty = fields[field_off];
                let load_expr = if fty.cpp() == pty {
                    format!("self->m_{field_off:x}")
                } else {
                    format!("({pty})self->m_{field_off:x}")
                };
                let free_call = match action {
                    FreeAction::MemFree => format!("MemFree({pvar});"),
                    FreeAction::DestroyVcall { vslot_off: 8 } => format!("{pvar}->Destroy();"),
                    FreeAction::DestroyVcall { vslot_off: 0 } => format!("{pvar}->r0();"),
                    FreeAction::DestroyVcall { .. } => return None,
                    FreeAction::DirectCall(target) => {
                        let callee = fn_name(*target);
                        if seen_syms.insert(callee.clone()) {
                            decls.push(ExternDecl {
                                symbol: callee.clone(),
                                decl: format!("void {callee}(void*);"),
                            });
                        }
                        format!("{callee}({pvar});")
                    }
                };
                let mut inner = vec![format!(
                    "    if (_InterlockedExchangeAdd(&{pvar}->refs, -1) == 1) {{\n      {free_call}\n    }}"
                )];
                for &(zoff, _) in post_zeros {
                    let z = fields[&zoff].zero_expr();
                    inner.push(format!("    self->m_{zoff:x} = {z};"));
                }
                stmts.push(format!(
                    "  if ({pty} {pvar} = {load_expr}) {{\n{}\n  }}",
                    inner.join("\n")
                ));
            }
            CompStep::NullCheckFree {
                field_off,
                action,
                post_zeros,
            } => {
                let pvar = format!("p_{idx_step}");
                let fty = fields[field_off];
                let pty = match action {
                    FreeAction::DestroyVcall { .. } => "RefCountBase*",
                    _ => "void*",
                };
                let load_expr = if fty.cpp() == pty {
                    format!("self->m_{field_off:x}")
                } else {
                    format!("({pty})self->m_{field_off:x}")
                };
                let free_call = match action {
                    FreeAction::MemFree => format!("MemFree({pvar});"),
                    FreeAction::DestroyVcall { vslot_off: 8 } => format!("{pvar}->Destroy();"),
                    FreeAction::DestroyVcall { vslot_off: 0 } => format!("{pvar}->r0();"),
                    FreeAction::DestroyVcall { .. } => return None,
                    FreeAction::DirectCall(target) => {
                        let callee = fn_name(*target);
                        if seen_syms.insert(callee.clone()) {
                            decls.push(ExternDecl {
                                symbol: callee.clone(),
                                decl: format!("void {callee}(void*);"),
                            });
                        }
                        format!("{callee}({pvar});")
                    }
                };
                let mut inner = vec![format!("    {free_call}")];
                for &(zoff, _) in post_zeros {
                    let z = fields[&zoff].zero_expr();
                    inner.push(format!("    self->m_{zoff:x} = {z};"));
                }
                stmts.push(format!(
                    "  if ({pty} {pvar} = {load_expr}) {{\n{}\n  }}",
                    inner.join("\n")
                ));
            }
            CompStep::ScalarDelete(del) => {
                let del_stmt = match del {
                    DeleteAction::DirectSized { target, size } => {
                        let del_fn = fn_name(*target);
                        if seen_syms.insert(del_fn.clone()) {
                            decls.push(ExternDecl {
                                symbol: del_fn.clone(),
                                decl: format!("void {del_fn}(void*, unsigned long long);"),
                            });
                        }
                        format!("{del_fn}(self, {size:#x}ull);")
                    }
                    DeleteAction::DirectUnsized { target } => {
                        let del_fn = fn_name(*target);
                        if seen_syms.insert(del_fn.clone()) {
                            decls.push(ExternDecl {
                                symbol: del_fn.clone(),
                                decl: format!("void {del_fn}(void*);"),
                            });
                        }
                        format!("{del_fn}(self);")
                    }
                    DeleteAction::MemFreeSelf => "MemFree(self);".to_string(),
                };
                stmts.push(format!("  if (flags & 1u) {{\n    {del_stmt}\n  }}"));
            }
        }
    }

    let tag = format!("L0_{address:x}");
    let name = fn_name(address);
    let types = format!("struct {tag} {{\n{}}};", layout.fields_str);
    let body = if has_delete_guard {
        format!(
            "void* {name}({tag}* self, unsigned int flags) {{\n{}\n  return self;\n}}",
            stmts.join("\n")
        )
    } else if returns_this {
        format!(
            "void* {name}({tag}* self) {{\n{}\n  return self;\n}}",
            stmts.join("\n")
        )
    } else {
        format!("void {name}({tag}* self) {{\n{}\n}}", stmts.join("\n"))
    };

    Some(GeneratedFn {
        pattern: "composite-dtor",
        decls,
        types,
        body,
    })
}
