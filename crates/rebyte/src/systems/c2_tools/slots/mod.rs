//! `rebyte c2 slots`: how `StackPack` packed the stack frame.
//!
//! Shows the frame computed by `MdmCalculateFrameInfo` (size `F`, outgoing args `A`, pushes,
//! `allotemp` total), every `allotemp` reservation by phase (before, inside and after the
//! packer), the packed colors in final order with `[rbp±]`/`[rsp+]` offsets, size rounding,
//! alignment padding and the `(uses * 1000) / size` sort key, and the order elements were
//! visited (new color, join, and which colors interfered).

mod frame;
mod render;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

pub use frame::frame_pointer_offset;
pub use render::{RenderOptions, render};

use crate::Error;
use crate::engines::c2trace::layout::stackpack;
use crate::engines::c2trace::log::{Event, EventKind, Value};
use crate::systems::c2_tools::tracer::Probe;

/// The frame-packer probe (nine hooks; spec text as proven by the original trace session).
pub fn probe() -> Result<Probe, Error> {
    let cse = stackpack::COLOR_STACK_ELEMENTS;
    let ce = stackpack::COLOR_ELEMENTAL;
    Probe::new(
        "slots",
        &[
            (
                cse,
                0,
                "rcx,rcx>4:32:i,rcx>4:148:i,tfb7c>4:0:i/xa0,a0>4:144:i,a0>4:148:i,tfb7c>4:0:i",
            ),
            (
                ce,
                0,
                "rdx>4:100:i,rdx>4:4,rdx>1:16,rdx>1:18,rdx>4:56:i,rdx>1:72,rdx>4:96:i,rdx>8>24$,\
                 r8:i,r9:i/xa1>4:100:i,rax:i",
            ),
            (
                ce,
                stackpack::COLOR_ELEMENTAL_NEW - ce,
                "r13>4:100:i,rbp>4:144:i,r13>4:56:i",
            ),
            (
                ce,
                stackpack::COLOR_ELEMENTAL_JOIN - ce,
                "r15:i,r14:i,r13>4:56:i",
            ),
            (
                stackpack::LIVENESS_INTERFERENCE,
                0,
                "r8:i,rdx:i/xa2:i,a1:i,rax:i",
            ),
            (
                cse,
                stackpack::COLOR_STACK_ELEMENTS_ALLOTEMP_PRE - cse,
                "r14:i,tfb7c>4:0:i",
            ),
            (
                stackpack::ALLOTEMP,
                0,
                "rcx:i,rdx:i,tfb7c>4:0:i/xa0:i,a1:i,rax:i,tfb7c>4:0:i",
            ),
            (
                cse,
                stackpack::COLOR_STACK_ELEMENTS_MEMBER_ASSIGN - cse,
                "r14:i,r15:i,rax>4:100:i,rax>4:4,rax>1:16,rax>4:56:i,rax>1:72,rax>4:96:i,rax>8>24$",
            ),
            (
                stackpack::CALCULATE_FRAME_INFO,
                0,
                "rcx,tfb7c>4:0:i/xa0,a0>4:188:i,a0>4:280:i,a0>4:284:i,a0>4:300:i,a0>1:272,a0>1:273,\
                 tfb7c>4:0:i",
            ),
        ],
    )
}

/// One stack element as `colorElemental` visited it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Element {
    /// Visit order.
    pub visit: usize,
    /// Element index.
    pub index: i64,
    /// Symbol kind.
    pub kind: i64,
    /// Flag byte (`& 4` = never share a color).
    pub flags: u64,
    /// Size in bytes.
    pub size: i64,
    /// Alignment code (`1 << (code - 1)` bytes).
    pub align_code: u64,
    /// Use count.
    pub uses: i64,
    /// Name (or `tN`/`aN`/`pN`/`sN`).
    pub name: String,
    /// Color count after the visit.
    pub colors_after: i64,
    /// `NEW`, `JOIN` or `?`.
    pub action: String,
    /// Color created or joined.
    pub color: i64,
    /// Colors that interfered, in order tried.
    pub conflicts: Vec<i64>,
}

/// One member of a packed color.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Member {
    /// Name.
    pub name: String,
    /// Size in bytes.
    pub size: i64,
    /// Use count.
    pub uses: i64,
    /// Alignment code.
    pub align_code: u64,
}

/// One packed color in final (sorted) order.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Color {
    /// Requested size.
    pub size: i64,
    /// Requested alignment.
    pub align: i64,
    /// Offset `allotemp` returned.
    pub raw_offset: i64,
    /// Frame cursor after the reservation.
    pub cursor_after: i64,
    /// Members.
    pub members: Vec<Member>,
}

/// One `allotemp` reservation.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Reservation {
    /// Call order.
    pub seq: usize,
    /// `PreSP`, `StackPack` or `PostSP`.
    pub phase: &'static str,
    /// Requested size.
    pub size: i64,
    /// Requested alignment.
    pub align: i64,
    /// Returned offset.
    pub raw_offset: i64,
    /// Cursor after.
    pub cursor_after: i64,
}

/// Frame values from `MdmCalculateFrameInfo`.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct FrameInfo {
    /// `sub rsp, F`.
    pub size: i64,
    /// Outgoing argument area.
    pub out_args: i64,
    /// Bytes of callee-saved pushes.
    pub pushed: i64,
    /// Frame bias field.
    pub bias: i64,
    /// Parameter shadow flag.
    pub param_shadow: u64,
    /// Parameter homes flag.
    pub param_homes: u64,
    /// Final `allotemp` total.
    pub allotemp_final: i64,
}

/// The decoded frame-packer trace.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Packing {
    /// Stack elements before packing.
    pub elements_total: Option<i64>,
    /// Colors after packing.
    pub colors_total: Option<i64>,
    /// Parameter colors (not packed).
    pub parameters: Option<i64>,
    /// `allotemp` cursor before packing.
    pub allotemp_before: Option<i64>,
    /// `allotemp` cursor after packing.
    pub allotemp_after: Option<i64>,
    /// Visited elements.
    pub elements: Vec<Element>,
    /// Packed colors by sorted index.
    pub colors: BTreeMap<i64, Color>,
    /// Every reservation.
    pub reservations: Vec<Reservation>,
    /// Final frame.
    pub frame: Option<FrameInfo>,
}

/// `tN`, `aN`, `pN` or `sN` for an unnamed symbol, else its name.
pub fn sym_label(kind: &Value, num: &Value, name: &Value) -> String {
    if let Some(text) = name.as_str().filter(|s| !s.is_empty()) {
        return text.to_string();
    }
    match (kind.as_u64(), num.as_u64()) {
        (Some(k), Some(n)) => format!(
            "{}{n}",
            match k {
                3 => 't',
                4 => 'a',
                5 => 'p',
                _ => 's',
            }
        ),
        _ => "?".to_string(),
    }
}

fn int(value: &Value) -> i64 {
    value.as_i64().unwrap_or(0)
}

fn hex_or(value: &Value, missing: i64) -> i64 {
    value.as_u64().map_or(missing, |v| v as i64)
}

/// Decodes the probe's events.
pub fn parse(events: &[Event]) -> Packing {
    let mut p = Packing::default();
    let mut by_index: HashMap<i64, usize> = HashMap::new();
    let mut in_packer = false;
    let mut current_color: Option<i64> = None;
    for event in events {
        let v = |i: usize| event.value(i);
        match (event.kind, event.hook) {
            (EventKind::Entry, 0) => {
                in_packer = true;
                p.elements_total = Some(int(v(1)));
                p.parameters = Some(int(v(2)));
                p.allotemp_before = Some(int(v(3)));
            }
            (EventKind::Exit, 0) => {
                in_packer = false;
                current_color = None;
                p.colors_total = Some(int(v(1)));
                p.allotemp_after = Some(int(v(3)));
            }
            (EventKind::Entry, 1) => {
                let index = int(v(0));
                by_index.insert(index, p.elements.len());
                p.elements.push(Element {
                    visit: p.elements.len(),
                    index,
                    kind: hex_or(v(2), -1),
                    flags: v(3).as_u64().unwrap_or(0),
                    size: int(v(4)),
                    align_code: v(5).as_u64().unwrap_or(0),
                    uses: int(v(6)),
                    name: sym_label(v(2), v(1), v(7)),
                    colors_after: int(v(8)),
                    action: "?".to_string(),
                    color: -1,
                    conflicts: Vec::new(),
                });
            }
            (EventKind::Exit, 1) => {
                if let Some(&i) = by_index.get(&int(v(0))) {
                    p.elements[i].colors_after = int(v(1));
                }
            }
            (EventKind::Entry, 2 | 3) => {
                if let Some(&i) = by_index.get(&int(v(0))) {
                    p.elements[i].action = if event.hook == 2 { "NEW" } else { "JOIN" }.to_string();
                    p.elements[i].color = int(v(1));
                }
            }
            (EventKind::Exit, 4) => {
                if int(v(2)) & 0xff != 0
                    && let Some(&i) = by_index.get(&int(v(0)))
                {
                    p.elements[i].conflicts.push(int(v(1)));
                }
            }
            (EventKind::Entry, 5) => current_color = Some(int(v(0))),
            (EventKind::Exit, 6) => {
                let phase = if in_packer {
                    "StackPack"
                } else if p.elements_total.is_none() {
                    "PreSP"
                } else {
                    "PostSP"
                };
                let (size, align, raw, after) = (int(v(0)), int(v(1)), int(v(2)), int(v(3)));
                p.reservations.push(Reservation {
                    seq: p.reservations.len(),
                    phase,
                    size,
                    align,
                    raw_offset: raw,
                    cursor_after: after,
                });
                if in_packer && let Some(color) = current_color {
                    let entry = p.colors.entry(color).or_default();
                    entry.size = size;
                    entry.align = align;
                    entry.raw_offset = raw;
                    entry.cursor_after = after;
                }
            }
            (EventKind::Entry, 7) => {
                let entry = p.colors.entry(int(v(0))).or_default();
                entry.raw_offset = int(v(1));
                entry.members.push(Member {
                    name: sym_label(v(4), v(3), v(8)),
                    size: int(v(5)),
                    uses: int(v(7)),
                    align_code: v(6).as_u64().unwrap_or(0),
                });
            }
            (EventKind::Exit, 8) => {
                p.frame = Some(FrameInfo {
                    size: int(v(1)),
                    out_args: int(v(2)),
                    pushed: int(v(3)),
                    bias: int(v(4)),
                    param_shadow: v(5).as_u64().unwrap_or(0),
                    param_homes: v(6).as_u64().unwrap_or(0),
                    allotemp_final: int(v(7)),
                });
            }
            _ => {}
        }
    }
    p
}
