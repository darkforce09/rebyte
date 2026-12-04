//! Struct field typing and padded layout builder for composite constructors.

use std::collections::HashMap;

use super::state::{CVal, CtorStep};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CFieldTy {
    VoidPtr,
    F32,
    F64,
    U64,
    U32,
    U16,
    U8,
    CharTag,
}

impl CFieldTy {
    fn size(self) -> u8 {
        match self {
            CFieldTy::VoidPtr | CFieldTy::F64 | CFieldTy::U64 => 8,
            CFieldTy::F32 | CFieldTy::U32 => 4,
            CFieldTy::U16 => 2,
            CFieldTy::U8 | CFieldTy::CharTag => 1,
        }
    }

    fn cpp(self) -> &'static str {
        match self {
            CFieldTy::VoidPtr => "void*",
            CFieldTy::F64 => "double",
            CFieldTy::F32 => "float",
            CFieldTy::U64 => "unsigned long long",
            CFieldTy::U32 => "unsigned int",
            CFieldTy::U16 => "unsigned short",
            CFieldTy::U8 => "unsigned char",
            CFieldTy::CharTag => "char",
        }
    }
}

pub(super) struct CtorFieldLayout {
    pub(super) fields: HashMap<u64, CFieldTy>,
    pub(super) fields_str: String,
}

pub(super) fn build_field_layout(steps: &[CtorStep]) -> Option<CtorFieldLayout> {
    let mut fields: HashMap<u64, CFieldTy> = HashMap::new();
    let mut assign = |off: u64, ty: CFieldTy| -> Option<()> {
        if !off.is_multiple_of(u64::from(ty.size())) {
            return None;
        }
        match fields.get(&off).copied() {
            None => {
                fields.insert(off, ty);
                Some(())
            }
            Some(ex) if ex == ty => Some(()),
            Some(CFieldTy::CharTag) => {
                fields.insert(off, ty);
                Some(())
            }
            Some(_) if ty == CFieldTy::CharTag => Some(()),
            Some(CFieldTy::U64) if ty == CFieldTy::VoidPtr => {
                fields.insert(off, CFieldTy::VoidPtr);
                Some(())
            }
            Some(CFieldTy::VoidPtr) if ty == CFieldTy::U64 => Some(()),
            _ => None,
        }
    };

    for step in steps {
        match step {
            CtorStep::Write { offset, size, val } => {
                let ty = match (val, *size) {
                    (
                        CVal::RipAddr(_)
                        | CVal::RipLoad { .. }
                        | CVal::ThisPlus(_)
                        | CVal::RefCopy { .. }
                        | CVal::ArgDeref { .. },
                        8,
                    ) => CFieldTy::VoidPtr,
                    (CVal::ArgFloat { size: 4, .. }, 4) => CFieldTy::F32,
                    (CVal::ArgFloat { size: 8, .. }, 8) => CFieldTy::F64,
                    (_, 8) => CFieldTy::U64,
                    (_, 4) => CFieldTy::U32,
                    (_, 2) => CFieldTy::U16,
                    (_, 1) => CFieldTy::U8,
                    _ => return None,
                };
                assign(*offset, ty)?;
            }
            CtorStep::InterlockedZero { offset } => {
                assign(*offset, CFieldTy::U32)?;
            }
            CtorStep::RefIncCopy { .. } => {}
            CtorStep::Call {
                this_off,
                extra_args,
                ..
            } => {
                if *this_off > 0 {
                    assign(*this_off, CFieldTy::CharTag)?;
                }
                for (_, v) in extra_args {
                    if let CVal::ThisPlus(off) = v
                        && *off > 0
                    {
                        assign(*off, CFieldTy::CharTag)?;
                    }
                }
            }
        }
    }

    let mut sorted_fields: Vec<(u64, CFieldTy)> = fields.iter().map(|(&k, &v)| (k, v)).collect();
    sorted_fields.sort_by_key(|(off, _)| *off);
    let mut cursor = 0u64;
    let mut fields_str = String::new();
    for &(off, ty) in &sorted_fields {
        if off < cursor {
            return None;
        }
        if off > cursor {
            let pad = off - cursor;
            fields_str.push_str(&format!("  char pad_{cursor:x}[{pad:#x}];\n"));
        }
        fields_str.push_str(&format!("  {} m_{off:x};\n", ty.cpp()));
        cursor = off + u64::from(ty.size());
    }

    Some(CtorFieldLayout { fields, fields_str })
}
