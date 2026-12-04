//! CodeView `.debug$T` type-table parser and Win64 ABI callable resolver.

use std::collections::HashMap;

use super::codeview::{
    CV_SIGNATURE_C13, LF_ARGLIST, LF_CLASS, LF_ENUM, LF_FUNC_ID, LF_INTERFACE, LF_MFUNC_ID,
    LF_MFUNCTION, LF_MODIFIER, LF_POINTER, LF_PROCEDURE, LF_STRUCTURE, LF_UNION,
    classify_primitive, read_cstr_bytes, read_numeric_leaf, u16_le, u32_le,
};
use crate::engines::binary::signature::{
    ObjectSizes, Signature, Slot, SlotKind, WIDEST_STACK_WRITE, one_object_by_address,
};

#[derive(Debug, Clone, Copy)]
struct UdtInfo {
    size: u64,
    has_ctor_or_dtor: bool,
    has_virtuals: bool,
    /// Another complete type of this name has another size or other virtual functions.
    ambiguous: bool,
}

impl UdtInfo {
    /// The most bytes a callee writes to an object of this type.
    fn write_cap(self) -> u8 {
        match u8::try_from(self.size) {
            Ok(size) if (1..WIDEST_STACK_WRITE).contains(&size) && !self.ambiguous => size,
            _ => WIDEST_STACK_WRITE,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum TypeRecord<'a> {
    Modifier {
        underlying: u32,
    },
    Pointer {
        underlying: u32,
    },
    Procedure {
        ret_type: u32,
        func_attr: u8,
        arg_list: u32,
    },
    MFunction {
        ret_type: u32,
        this_type: u32,
        func_attr: u8,
        arg_list: u32,
    },
    ArgList(&'a [u8]),
    Udt {
        name: &'a [u8],
        is_fwdref: bool,
        info: UdtInfo,
    },
    Enum {
        underlying: u32,
    },
    FuncId {
        func_type: u32,
    },
    Other,
}

pub(super) struct TypeTable<'a> {
    records: Vec<TypeRecord<'a>>,
    complete_udts: HashMap<&'a [u8], UdtInfo>,
}

impl<'a> TypeTable<'a> {
    pub(super) fn parse(data: &'a [u8]) -> Option<Self> {
        if data.len() < 4 || u32_le(data, 0)? != CV_SIGNATURE_C13 {
            return None;
        }
        let mut records = Vec::with_capacity((data.len() / 32).min(65_536));
        let mut complete_udts = HashMap::new();
        let mut pos = 4usize;
        while pos + 4 <= data.len() {
            let rec_len = u16_le(data, pos)? as usize;
            if rec_len < 2 || pos + 2 + rec_len > data.len() {
                break;
            }
            let leaf = u16_le(data, pos + 2)?;
            let body = &data[pos + 4..pos + 2 + rec_len];
            let record = parse_type_record(leaf, body);
            if let TypeRecord::Udt {
                name,
                is_fwdref: false,
                info,
            } = record
                && !name.is_empty()
            {
                let ambiguous = complete_udts.get(name).is_some_and(|known: &UdtInfo| {
                    known.ambiguous
                        || known.size != info.size
                        || known.has_virtuals != info.has_virtuals
                });
                complete_udts.insert(name, UdtInfo { ambiguous, ..info });
            }
            records.push(record);
            pos += 2 + rec_len;
        }
        Some(Self {
            records,
            complete_udts,
        })
    }

    fn get(&self, tid: u32) -> Option<&TypeRecord<'a>> {
        if tid < 0x1000 {
            return None;
        }
        self.records.get((tid - 0x1000) as usize)
    }

    /// The complete types by name, for the slots of declarations given as text.
    pub(super) fn object_sizes(&self) -> ObjectSizes {
        let mut sizes = ObjectSizes::default();
        for (name, info) in &self.complete_udts {
            let size = if info.ambiguous { 0 } else { info.size };
            sizes.note(&String::from_utf8_lossy(name), size, info.has_virtuals);
        }
        sizes
    }

    /// The complete struct, class or union that type `tid` names.
    fn complete(&self, tid: u32) -> Option<UdtInfo> {
        match self.get(self.unwrap_modifiers(tid))? {
            TypeRecord::Udt {
                name,
                is_fwdref: true,
                ..
            } => self.complete_udts.get(*name).copied(),
            TypeRecord::Udt { info, .. } => Some(*info),
            _ => None,
        }
    }

    fn unwrap_modifiers(&self, mut tid: u32) -> u32 {
        for _ in 0..16 {
            match self.get(tid) {
                Some(TypeRecord::Modifier { underlying }) => tid = *underlying,
                _ => break,
            }
        }
        tid
    }

    /// Resolves a CodeView type index referenced by `S_CALLSITEINFO` or `S_*PROC32*`
    /// (`LF_PROCEDURE`, `LF_MFUNCTION`, `LF_FUNC_ID`, `LF_MFUNC_ID`, or `LF_POINTER` to one)
    /// into a Win64 ABI [`Signature`].
    pub(super) fn resolve_callable(&self, raw_tid: u32) -> Option<Signature> {
        let mut tid = self.unwrap_modifiers(raw_tid);
        if let Some(TypeRecord::FuncId { func_type }) = self.get(tid) {
            tid = self.unwrap_modifiers(*func_type);
        }
        if let Some(TypeRecord::Pointer { underlying }) = self.get(tid) {
            tid = self.unwrap_modifiers(*underlying);
        }
        match self.get(tid)? {
            TypeRecord::Procedure {
                ret_type,
                func_attr,
                arg_list,
            } => self.build_signature(*ret_type, 0, *func_attr, *arg_list),
            TypeRecord::MFunction {
                ret_type,
                this_type,
                func_attr,
                arg_list,
            } => self.build_signature(*ret_type, *this_type, *func_attr, *arg_list),
            _ => None,
        }
    }

    fn build_signature(
        &self,
        ret_type: u32,
        this_type: u32,
        func_attr: u8,
        arg_list: u32,
    ) -> Option<Signature> {
        let is_member = this_type != 0;
        let cxx_return_udt = (func_attr & 1) != 0;
        let mut result = self.classify_slot(ret_type, true, cxx_return_udt, is_member)?;
        let mut slots = Vec::new();
        let mut stack_write_caps = Vec::new();
        let mut by_value = Vec::new();
        if is_member {
            slots.push(Slot {
                kind: SlotKind::Int,
                bits: 64,
            });
            stack_write_caps.push(self.stack_write_cap_for_arg(this_type));
            by_value.push(false);
        }
        if result.kind == SlotKind::Aggregate {
            slots.push(Slot {
                kind: SlotKind::Int,
                bits: 64,
            });
            stack_write_caps.push(self.by_value_write_cap(ret_type));
            by_value.push(self.by_address(ret_type));
            result = Slot {
                kind: SlotKind::Int,
                bits: 64,
            };
        }
        if arg_list != 0
            && let Some(TypeRecord::ArgList(payload)) = self.get(arg_list)
        {
            for &chunk in payload.as_chunks::<4>().0 {
                let arg_tid = u32::from_le_bytes(chunk);
                // `T_NOTYPE (0)` marks the variadic `...` tail; stop after fixed arguments.
                if arg_tid == 0 {
                    break;
                }
                let slot = self.classify_slot(arg_tid, false, false, false)?;
                if slot.kind == SlotKind::None {
                    continue;
                }
                let cap = if slot.kind == SlotKind::Aggregate {
                    self.by_value_write_cap(arg_tid)
                } else {
                    self.stack_write_cap_for_arg(arg_tid)
                };
                slots.push(if slot.kind == SlotKind::Aggregate {
                    Slot {
                        kind: SlotKind::Int,
                        bits: 64,
                    }
                } else {
                    slot
                });
                stack_write_caps.push(cap);
                by_value.push(slot.kind == SlotKind::Aggregate && self.by_address(arg_tid));
            }
        }
        let text = format_signature_text(result, &slots, is_member);
        Some(Signature {
            result,
            slots,
            stack_write_caps,
            by_value,
            text,
        })
    }

    /// The most bytes a callee writes through a slot of type `raw_tid`: 8 behind a pointer to
    /// a pointer, the object's size behind a pointer to a small type of more than one byte
    /// without virtual functions (see [`ObjectSizes`]).
    fn stack_write_cap_for_arg(&self, raw_tid: u32) -> u8 {
        let tid = self.unwrap_modifiers(raw_tid);
        if let Some(TypeRecord::Pointer { underlying }) = self.get(tid) {
            let inner = self.unwrap_modifiers(*underlying);
            if (inner < 0x1000 && ((inner >> 8) & 0xf) != 0)
                || matches!(self.get(inner), Some(TypeRecord::Pointer { .. }))
            {
                return 8;
            }
            let bounds = |info: &UdtInfo| info.size > 1 && !info.has_virtuals;
            if let Some(object) = self.complete(inner).filter(bounds) {
                return object.write_cap();
            }
        }
        WIDEST_STACK_WRITE
    }

    /// The most bytes a callee writes to the object of type `tid` it got or returns by value.
    fn by_value_write_cap(&self, tid: u32) -> u8 {
        self.complete(tid)
            .map_or(WIDEST_STACK_WRITE, UdtInfo::write_cap)
    }

    /// Whether an object of type `tid` that a callee gets or returns by value travels as the
    /// address of that one object (see [`one_object_by_address`]).
    fn by_address(&self, tid: u32) -> bool {
        let Some(TypeRecord::Udt { name, .. }) = self.get(self.unwrap_modifiers(tid)) else {
            return false;
        };
        let name = String::from_utf8_lossy(name);
        self.complete(tid)
            .is_some_and(|object| !object.ambiguous && one_object_by_address(&name, object.size))
    }

    fn classify_slot(
        &self,
        raw_tid: u32,
        is_return: bool,
        cxx_return_udt: bool,
        is_member_return: bool,
    ) -> Option<Slot> {
        let tid = self.unwrap_modifiers(raw_tid);
        if tid < 0x1000 {
            return Some(classify_primitive(tid));
        }
        match self.get(tid)? {
            TypeRecord::Pointer { .. } => Some(Slot {
                kind: SlotKind::Int,
                bits: 64,
            }),
            TypeRecord::Enum { underlying } => {
                if *underlying == 0 {
                    Some(Slot {
                        kind: SlotKind::Int,
                        bits: 32,
                    })
                } else {
                    self.classify_slot(*underlying, is_return, false, false)
                }
            }
            TypeRecord::Udt {
                name,
                is_fwdref,
                info,
            } => {
                let resolved = if *is_fwdref {
                    self.complete_udts.get(*name).copied()
                } else {
                    Some(*info)
                };
                if is_return {
                    // Win64 C++ ABI: member functions returning any UDT (or any function with
                    // `cxxreturnudt`, non-trivial UDT, or size not in {1, 2, 4, 8}) use a hidden
                    // return pointer parameter.
                    let needs_hidden = cxx_return_udt
                        || is_member_return
                        || match resolved {
                            Some(u) => u.has_ctor_or_dtor || !matches!(u.size, 1 | 2 | 4 | 8),
                            None => true,
                        };
                    if needs_hidden {
                        Some(Slot {
                            kind: SlotKind::Aggregate,
                            bits: 64,
                        })
                    } else {
                        let bits = (resolved.expect("resolved udt").size * 8) as u32;
                        Some(Slot {
                            kind: SlotKind::Int,
                            bits,
                        })
                    }
                } else {
                    // Win64 parameter ABI: trivially copyable structs of size 1, 2, 4, or 8 bytes
                    // pass by value in an integer slot of that width; everything else passes via
                    // a hidden pointer.
                    match resolved {
                        Some(u) if !u.has_ctor_or_dtor && matches!(u.size, 1 | 2 | 4 | 8) => {
                            Some(Slot {
                                kind: SlotKind::Int,
                                bits: (u.size * 8) as u32,
                            })
                        }
                        _ => Some(Slot {
                            kind: SlotKind::Aggregate,
                            bits: 64,
                        }),
                    }
                }
            }
            _ => Some(Slot {
                kind: SlotKind::Int,
                bits: 64,
            }),
        }
    }
}

fn format_slot(slot: Slot) -> &'static str {
    match (slot.kind, slot.bits) {
        (SlotKind::None, _) => "void",
        (SlotKind::Float, 32) => "float",
        (SlotKind::Float, _) => "double",
        (SlotKind::Int, 8) => "char",
        (SlotKind::Int, 16) => "short",
        (SlotKind::Int, 32) => "int",
        _ => "__int64",
    }
}

fn format_signature_text(result: Slot, slots: &[Slot], is_member: bool) -> String {
    let ret = format_slot(result);
    let params = slots
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            if i == 0 && is_member {
                "this"
            } else {
                format_slot(s)
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{ret} __cdecl indirect({params})")
}

fn parse_type_record(leaf: u16, body: &[u8]) -> TypeRecord<'_> {
    match leaf {
        LF_MODIFIER => u32_le(body, 0)
            .map(|underlying| TypeRecord::Modifier { underlying })
            .unwrap_or(TypeRecord::Other),
        LF_POINTER => u32_le(body, 0)
            .map(|underlying| TypeRecord::Pointer { underlying })
            .unwrap_or(TypeRecord::Other),
        LF_PROCEDURE => {
            if let (Some(ret_type), Some(&func_attr), Some(arg_list)) =
                (u32_le(body, 0), body.get(5), u32_le(body, 8))
            {
                TypeRecord::Procedure {
                    ret_type,
                    func_attr,
                    arg_list,
                }
            } else {
                TypeRecord::Other
            }
        }
        LF_MFUNCTION => {
            if let (Some(ret_type), Some(this_type), Some(&func_attr), Some(arg_list)) = (
                u32_le(body, 0),
                u32_le(body, 8),
                body.get(13),
                u32_le(body, 16),
            ) {
                TypeRecord::MFunction {
                    ret_type,
                    this_type,
                    func_attr,
                    arg_list,
                }
            } else {
                TypeRecord::Other
            }
        }
        LF_ARGLIST => {
            let Some(count) = u32_le(body, 0).map(|c| c as usize) else {
                return TypeRecord::Other;
            };
            let payload = body.get(4..).unwrap_or(&[]);
            let used = count.min(payload.len() / 4);
            TypeRecord::ArgList(&payload[..used * 4])
        }
        LF_CLASS | LF_STRUCTURE | LF_INTERFACE => {
            let Some(prop) = u16_le(body, 2) else {
                return TypeRecord::Other;
            };
            let Some((size, name_off)) = read_numeric_leaf(body, 16) else {
                return TypeRecord::Other;
            };
            TypeRecord::Udt {
                name: read_cstr_bytes(body, name_off),
                is_fwdref: (prop & 0x0080) != 0,
                info: UdtInfo {
                    size,
                    has_ctor_or_dtor: (prop & 0x0002) != 0,
                    // The type index of the table's shape: zero without virtual functions.
                    has_virtuals: u32_le(body, 12).is_some_and(|shape| shape != 0),
                    ambiguous: false,
                },
            }
        }
        LF_UNION => {
            let Some(prop) = u16_le(body, 2) else {
                return TypeRecord::Other;
            };
            let Some((size, name_off)) = read_numeric_leaf(body, 8) else {
                return TypeRecord::Other;
            };
            TypeRecord::Udt {
                name: read_cstr_bytes(body, name_off),
                is_fwdref: (prop & 0x0080) != 0,
                info: UdtInfo {
                    size,
                    has_ctor_or_dtor: (prop & 0x0002) != 0,
                    has_virtuals: false,
                    ambiguous: false,
                },
            }
        }
        LF_ENUM => u32_le(body, 4)
            .map(|underlying| TypeRecord::Enum { underlying })
            .unwrap_or(TypeRecord::Other),
        LF_FUNC_ID | LF_MFUNC_ID => u32_le(body, 4)
            .map(|func_type| TypeRecord::FuncId { func_type })
            .unwrap_or(TypeRecord::Other),
        _ => TypeRecord::Other,
    }
}
