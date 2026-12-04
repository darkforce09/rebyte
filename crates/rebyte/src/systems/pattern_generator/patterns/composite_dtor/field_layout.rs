//! Struct field typing and padded layout builder for composite destructors.

use std::collections::HashMap;

use super::cleanup_actions::{CompStep, FreeAction};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FieldTy {
    VoidPtr,
    RStringPtr,
    RefCountPtr,
    U8,
    U16,
    U32,
    U64,
    CharTag,
}

impl FieldTy {
    pub(super) fn size(self) -> u8 {
        match self {
            FieldTy::VoidPtr | FieldTy::RStringPtr | FieldTy::RefCountPtr | FieldTy::U64 => 8,
            FieldTy::U32 => 4,
            FieldTy::U16 => 2,
            FieldTy::U8 | FieldTy::CharTag => 1,
        }
    }

    pub(super) fn cpp(self) -> &'static str {
        match self {
            FieldTy::VoidPtr => "void*",
            FieldTy::RStringPtr => "RStringData*",
            FieldTy::RefCountPtr => "RefCountBase*",
            FieldTy::U64 => "unsigned long long",
            FieldTy::U32 => "unsigned int",
            FieldTy::U16 => "unsigned short",
            FieldTy::U8 => "unsigned char",
            FieldTy::CharTag => "char",
        }
    }

    fn is_ptr(self) -> bool {
        matches!(
            self,
            FieldTy::VoidPtr | FieldTy::RStringPtr | FieldTy::RefCountPtr
        )
    }

    pub(super) fn zero_expr(self) -> &'static str {
        match self {
            FieldTy::VoidPtr | FieldTy::RStringPtr | FieldTy::RefCountPtr => "nullptr",
            FieldTy::U64 => "0ull",
            FieldTy::U32 => "0u",
            FieldTy::U16 | FieldTy::U8 | FieldTy::CharTag => "0",
        }
    }
}

pub(super) struct DtorFieldLayout {
    pub(super) fields: HashMap<u64, FieldTy>,
    pub(super) fields_str: String,
}

pub(super) fn build_field_layout(steps: &[CompStep]) -> Option<DtorFieldLayout> {
    let mut fields: HashMap<u64, FieldTy> = HashMap::new();
    let mut assign_field = |off: u64, ty: FieldTy| -> Option<()> {
        if !off.is_multiple_of(u64::from(ty.size())) {
            return None;
        }
        match fields.get(&off).copied() {
            None => {
                fields.insert(off, ty);
                Some(())
            }
            Some(existing) if existing == ty => Some(()),
            Some(FieldTy::CharTag) => {
                fields.insert(off, ty);
                Some(())
            }
            Some(_) if ty == FieldTy::CharTag => Some(()),
            Some(FieldTy::U64) if ty.is_ptr() => {
                fields.insert(off, ty);
                Some(())
            }
            Some(existing) if existing.is_ptr() && ty == FieldTy::U64 => Some(()),
            Some(FieldTy::VoidPtr) if ty == FieldTy::RStringPtr || ty == FieldTy::RefCountPtr => {
                fields.insert(off, ty);
                Some(())
            }
            Some(existing)
                if (existing == FieldTy::RStringPtr || existing == FieldTy::RefCountPtr)
                    && ty == FieldTy::VoidPtr =>
            {
                Some(())
            }
            _ => None,
        }
    };

    for step in steps {
        match step {
            CompStep::WriteVft { offset, .. } => assign_field(*offset, FieldTy::VoidPtr)?,
            CompStep::WriteZero { offset, size } => {
                let ty = match size {
                    1 => FieldTy::U8,
                    2 => FieldTy::U16,
                    4 => FieldTy::U32,
                    8 => FieldTy::U64,
                    _ => return None,
                };
                assign_field(*offset, ty)?;
            }
            CompStep::CallDtor { offset, .. } => {
                if *offset > 0 {
                    assign_field(*offset, FieldTy::CharTag)?;
                }
            }
            CompStep::RefRelease {
                field_off,
                ref_off,
                post_zeros,
                ..
            } => {
                let ty = if *ref_off == 0 {
                    FieldTy::RStringPtr
                } else {
                    FieldTy::RefCountPtr
                };
                assign_field(*field_off, ty)?;
                for &(zoff, zsz) in post_zeros {
                    let zty = match zsz {
                        1 => FieldTy::U8,
                        2 => FieldTy::U16,
                        4 => FieldTy::U32,
                        8 => FieldTy::U64,
                        _ => return None,
                    };
                    assign_field(zoff, zty)?;
                }
            }
            CompStep::NullCheckFree {
                field_off,
                action,
                post_zeros,
            } => {
                let ty = match action {
                    FreeAction::DestroyVcall { .. } => FieldTy::RefCountPtr,
                    _ => FieldTy::VoidPtr,
                };
                assign_field(*field_off, ty)?;
                for &(zoff, zsz) in post_zeros {
                    let zty = match zsz {
                        1 => FieldTy::U8,
                        2 => FieldTy::U16,
                        4 => FieldTy::U32,
                        8 => FieldTy::U64,
                        _ => return None,
                    };
                    assign_field(zoff, zty)?;
                }
            }
            CompStep::ScalarDelete(_) => {}
        }
    }

    let mut sorted_fields: Vec<(u64, FieldTy)> = fields.iter().map(|(&k, &v)| (k, v)).collect();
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
    if fields_str.is_empty() {
        fields_str.push_str("  char m_0;\n");
    }

    Some(DtorFieldLayout { fields, fields_str })
}
