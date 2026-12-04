//! CodeView C13 record constants and little-endian / numeric-leaf readers.

use crate::engines::binary::signature::{Slot, SlotKind};

pub(super) const CV_SIGNATURE_C13: u32 = 4;
pub(super) const DEBUG_S_SYMBOLS: u32 = 0xf1;
pub(super) const S_LPROC32: u16 = 0x110f;
pub(super) const S_GPROC32: u16 = 0x1110;
pub(super) const S_CALLSITEINFO: u16 = 0x1139;
pub(super) const S_LPROC32_ID: u16 = 0x1146;
pub(super) const S_GPROC32_ID: u16 = 0x1147;
pub(super) const IMAGE_REL_AMD64_SECREL: u16 = 11;

pub(super) const LF_MODIFIER: u16 = 0x1001;
pub(super) const LF_POINTER: u16 = 0x1002;
pub(super) const LF_PROCEDURE: u16 = 0x1008;
pub(super) const LF_MFUNCTION: u16 = 0x1009;
pub(super) const LF_ARGLIST: u16 = 0x1201;
pub(super) const LF_CLASS: u16 = 0x1504;
pub(super) const LF_STRUCTURE: u16 = 0x1505;
pub(super) const LF_UNION: u16 = 0x1506;
pub(super) const LF_ENUM: u16 = 0x1507;
pub(super) const LF_INTERFACE: u16 = 0x1519;
pub(super) const LF_FUNC_ID: u16 = 0x1601;
pub(super) const LF_MFUNC_ID: u16 = 0x1602;

pub(super) fn read_numeric_leaf(data: &[u8], off: usize) -> Option<(u64, usize)> {
    let val = u16_le(data, off)?;
    if val < 0x8000 {
        return Some((u64::from(val), off + 2));
    }
    match val {
        0x8000 => Some(((*data.get(off + 2)? as i8).max(0) as u64, off + 3)),
        0x8001 => Some(((u16_le(data, off + 2)? as i16).max(0) as u64, off + 4)),
        0x8002 => Some((u64::from(u16_le(data, off + 2)?), off + 4)),
        0x8003 => Some(((u32_le(data, off + 2)? as i32).max(0) as u64, off + 6)),
        0x8004 => Some((u64::from(u32_le(data, off + 2)?), off + 6)),
        0x8009 => Some(((u64_le(data, off + 2)? as i64).max(0) as u64, off + 10)),
        0x800a => Some((u64_le(data, off + 2)?, off + 10)),
        _ => None,
    }
}

pub(super) fn read_cstr_bytes(data: &[u8], off: usize) -> &[u8] {
    let slice = data.get(off..).unwrap_or(&[]);
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    &slice[..end]
}

pub(super) fn read_cstr(data: &[u8], off: usize) -> String {
    String::from_utf8_lossy(read_cstr_bytes(data, off)).into_owned()
}

pub(super) fn u16_le(data: &[u8], off: usize) -> Option<u16> {
    data.get(off..off + 2)?
        .try_into()
        .ok()
        .map(u16::from_le_bytes)
}

pub(super) fn u32_le(data: &[u8], off: usize) -> Option<u32> {
    data.get(off..off + 4)?
        .try_into()
        .ok()
        .map(u32::from_le_bytes)
}

pub(super) fn u64_le(data: &[u8], off: usize) -> Option<u64> {
    data.get(off..off + 8)?
        .try_into()
        .ok()
        .map(u64::from_le_bytes)
}

/// Where a value of the built-in type `tid` travels: a pointer mode makes it an address.
pub(super) fn classify_primitive(tid: u32) -> Slot {
    let mode = (tid >> 8) & 0xf;
    if mode != 0 {
        return Slot {
            kind: SlotKind::Int,
            bits: 64,
        };
    }
    match tid & 0xff {
        0x00 | 0x03 => Slot {
            kind: SlotKind::None,
            bits: 0,
        },
        0x10 | 0x20 | 0x30 | 0x68 | 0x69 | 0x70 | 0x7c => Slot {
            kind: SlotKind::Int,
            bits: 8,
        },
        0x11 | 0x21 | 0x31 | 0x71 | 0x72 | 0x73 | 0x7a => Slot {
            kind: SlotKind::Int,
            bits: 16,
        },
        0x08 | 0x12 | 0x22 | 0x32 | 0x74 | 0x75 | 0x7b => Slot {
            kind: SlotKind::Int,
            bits: 32,
        },
        0x13 | 0x23 | 0x33 | 0x76 | 0x77 => Slot {
            kind: SlotKind::Int,
            bits: 64,
        },
        0x40 => Slot {
            kind: SlotKind::Float,
            bits: 32,
        },
        0x41 | 0x42 => Slot {
            kind: SlotKind::Float,
            bits: 64,
        },
        _ => Slot {
            kind: SlotKind::Int,
            bits: 64,
        },
    }
}
