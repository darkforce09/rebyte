//! C++ statement, parameter list, and function emission for composite constructors.

use std::collections::BTreeSet;

use super::field_layout::{CFieldTy, CtorFieldLayout};
use super::state::{CVal, CtorStep, RefSrc, SlotKind, record_slot_in};
use crate::systems::pattern_generator::decoded_insn::{dat_name, fn_name};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn};

pub(super) fn emit_composite_ctor(
    address: u64,
    steps: &[CtorStep],
    layout: &CtorFieldLayout,
    used_slots: &mut [Option<SlotKind>; 5],
) -> Option<GeneratedFn> {
    let fields = &layout.fields;
    let mut decls: Vec<ExternDecl> = Vec::new();
    let mut seen_syms: BTreeSet<String> = BTreeSet::new();
    let mut stmts: Vec<String> = Vec::new();

    for step in steps {
        match step {
            CtorStep::InterlockedZero { offset } => {
                stmts.push(format!(
                    "  _InterlockedExchange((long*)&self->m_{offset:x}, 0);"
                ));
            }
            CtorStep::RefIncCopy { idx, src, ref_off } => {
                let pty = if *ref_off == 0 {
                    "RStringData*"
                } else {
                    "RefCountBase*"
                };
                let rhs = match src {
                    RefSrc::GlobalPtr(va) => {
                        let dat = dat_name(*va);
                        if seen_syms.insert(dat.clone()) {
                            decls.push(ExternDecl {
                                symbol: dat.clone(),
                                decl: format!("extern void* {dat};"),
                            });
                        }
                        format!("({pty}){dat}")
                    }
                    RefSrc::ArgPtrDeref { slot, offset } => {
                        if *offset == 0 {
                            format!("*({pty}*)a{slot}")
                        } else {
                            format!("*({pty}*)((char*)a{slot} + {offset:#x})")
                        }
                    }
                };
                stmts.push(format!(
                    "  {pty} ref_{idx} = {rhs};\n  if (ref_{idx}) _InterlockedIncrement(&ref_{idx}->refs);"
                ));
            }
            CtorStep::Write { offset, size, val } => {
                let fty = fields[offset];
                let rhs = match (val, *size) {
                    (CVal::RipAddr(va), 8) => {
                        let dat = dat_name(*va);
                        if seen_syms.insert(dat.clone()) {
                            decls.push(ExternDecl {
                                symbol: dat.clone(),
                                decl: format!("extern char {dat}[];"),
                            });
                        }
                        dat
                    }
                    (CVal::RipLoad { va, size: 8 }, 8) => {
                        let dat = dat_name(*va);
                        if seen_syms.insert(dat.clone()) {
                            decls.push(ExternDecl {
                                symbol: dat.clone(),
                                decl: format!("extern void* {dat};"),
                            });
                        }
                        if fty == CFieldTy::VoidPtr {
                            dat
                        } else {
                            format!("(unsigned long long){dat}")
                        }
                    }
                    (CVal::RefCopy { idx, .. }, 8) => {
                        if fty == CFieldTy::VoidPtr {
                            format!("(void*)ref_{idx}")
                        } else {
                            format!("(unsigned long long)ref_{idx}")
                        }
                    }
                    (CVal::ArgDeref { slot, offset: aoff }, 8) => {
                        if !record_slot_in(used_slots, *slot, SlotKind::Int(8)) {
                            return None;
                        }
                        let expr = if *aoff == 0 {
                            format!("*(void**)a{slot}")
                        } else {
                            format!("*(void**)((char*)a{slot} + {aoff:#x})")
                        };
                        if fty == CFieldTy::VoidPtr {
                            expr
                        } else {
                            format!("(unsigned long long)({expr})")
                        }
                    }
                    (CVal::ThisPlus(0), 8) => "(void*)self".to_string(),
                    (CVal::ThisPlus(off), 8) => format!("(void*)&self->m_{off:x}"),
                    (CVal::Zero, 8) if fty == CFieldTy::VoidPtr => "nullptr".to_string(),
                    (CVal::Zero, 8) => "0ull".to_string(),
                    (CVal::Zero, 4) => "0u".to_string(),
                    (CVal::Zero, 2 | 1) => "0".to_string(),
                    (CVal::Imm(v), 8) if fty == CFieldTy::VoidPtr => {
                        format!("(void*){v:#x}ull")
                    }
                    (CVal::Imm(v), 8) => format!("{v:#x}ull"),
                    (CVal::Imm(v), 4) => format!("{:#x}u", *v as u32),
                    (CVal::Imm(v), 2) => format!("{:#x}", *v as u16),
                    (CVal::Imm(v), 1) => format!("{:#x}", *v as u8),
                    (CVal::ArgInt { slot, .. }, 8) if fty == CFieldTy::VoidPtr => {
                        format!("(void*)(unsigned long long)a{slot}")
                    }
                    (CVal::ArgInt { slot, .. }, 8) => format!("(unsigned long long)a{slot}"),
                    (CVal::ArgInt { slot, .. }, 4) => format!("(unsigned int)a{slot}"),
                    (CVal::ArgInt { slot, .. }, 2) => format!("(unsigned short)a{slot}"),
                    (CVal::ArgInt { slot, .. }, 1) => format!("(unsigned char)a{slot}"),
                    (CVal::ArgFloat { slot, .. }, 4 | 8) => format!("a{slot}"),
                    _ => return None,
                };
                stmts.push(format!("  self->m_{offset:x} = {rhs};"));
            }
            CtorStep::Call {
                target,
                this_off,
                extra_args,
            } => {
                let callee = fn_name(*target);
                let max_arg_slot = extra_args.iter().map(|(s, _)| *s).max().unwrap_or(1);
                let mut proto_params = vec!["void*"];
                let mut call_args = vec![if *this_off == 0 {
                    "self".to_string()
                } else {
                    format!("&self->m_{this_off:x}")
                }];
                for s in 2..=max_arg_slot {
                    proto_params.push("unsigned long long");
                    if let Some((_, v)) = extra_args.iter().find(|(es, _)| *es == s) {
                        let expr = match v {
                            CVal::Zero => "0ull".to_string(),
                            CVal::Imm(imm) => format!("{imm:#x}ull"),
                            CVal::RipAddr(va) => {
                                let dat = dat_name(*va);
                                if seen_syms.insert(dat.clone()) {
                                    decls.push(ExternDecl {
                                        symbol: dat.clone(),
                                        decl: format!("extern char {dat}[];"),
                                    });
                                }
                                format!("(unsigned long long){dat}")
                            }
                            CVal::RipLoad { va, size: 8 } => {
                                let dat = dat_name(*va);
                                if seen_syms.insert(dat.clone()) {
                                    decls.push(ExternDecl {
                                        symbol: dat.clone(),
                                        decl: format!("extern void* {dat};"),
                                    });
                                }
                                format!("(unsigned long long){dat}")
                            }
                            CVal::RefCopy { idx, .. } => format!("(unsigned long long)ref_{idx}"),
                            CVal::ThisPlus(0) => "(unsigned long long)self".to_string(),
                            CVal::ThisPlus(off) => {
                                format!("(unsigned long long)&self->m_{off:x}")
                            }
                            CVal::ArgInt { slot, .. } => format!("(unsigned long long)a{slot}"),
                            CVal::ArgDeref { slot, offset: aoff } => {
                                if !record_slot_in(used_slots, *slot, SlotKind::Int(8)) {
                                    return None;
                                }
                                if *aoff == 0 {
                                    format!("*(unsigned long long*)a{slot}")
                                } else {
                                    format!("*(unsigned long long*)((char*)a{slot} + {aoff:#x})")
                                }
                            }
                            _ => return None,
                        };
                        call_args.push(expr);
                    } else {
                        call_args.push("0ull".to_string());
                    }
                }
                if seen_syms.insert(callee.clone()) {
                    decls.push(ExternDecl {
                        symbol: callee.clone(),
                        decl: format!("void {callee}({});", proto_params.join(", ")),
                    });
                }
                stmts.push(format!("  {callee}({});", call_args.join(", ")));
            }
        }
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
        pattern: "composite-ctor",
        decls,
        types: format!("struct {tag} {{\n{}}};", layout.fields_str),
        body: format!(
            "void* {name}({}) {{\n{}\n  return self;\n}}",
            params.join(", "),
            stmts.join("\n")
        ),
    })
}
