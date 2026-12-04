//! `rebyte c2 regs`: `NColor` register-allocation candidates in processing order, with priority,
//! span, def/use counts, the registers each region got (or fold/spill), the preferred register,
//! the foldable/recalc verdicts and their cost/benefit numbers, plus every spill store and reload.
//!
//! `dds` (duplicate-spill renaming and its 32-bit cap) and `subsume` (lifetime merging) live in
//! sibling files because they hook other passes.

pub mod dds;
mod render;
pub mod subsume;

#[cfg(test)]
mod tests;

pub use render::{candidate_line, list_text, render};

use std::collections::HashMap;

use serde::Serialize;

use crate::Error;
use crate::engines::c2trace::layout::ncolor;
use crate::engines::c2trace::log::{Event, EventKind, Value};
use crate::systems::c2_tools::tracer::Probe;

/// The allocator probe (eleven hooks; spec text as proven by the original trace session).
pub fn probe() -> Result<Probe, Error> {
    Probe::new(
        "regs",
        &[
            (
                ncolor::PROCESS_CANDIDATE,
                0,
                "rcx,t12a70>0,rcx>8>4:0,rcx>8>4:4,rcx>8>1:16,rcx>8>8>24$,rcx>4:224:i,rcx>4:216:i,\
                 rcx>4:220:i,rcx>200>4:4~831d40$,rcx>40*64:0:8,rcx>48*64:0:8\
                 /xa0,a0>4:228,a0>16*16:0:q56:80:84",
            ),
            (
                ncolor::PROCESS_CANDIDATE,
                0x80,
                "rdi,r14,r14>4:8~8d34b0$,r14>4:8,r14>72>1:12,r14>72>56>8>24$,r14>72>48>8>24$,\
                 r14>72>40>8>24$,r14>72>64>8>24$,r14>72>4:56,r14>72>4:64,r14>72>4:72,r14>72#8",
            ),
            (
                ncolor::PROCESS_CANDIDATE_REGION,
                0x1d6,
                "rdi,rbx,r13>4:4~831d40$,r12:i,rbx>4:72:i,rbx>4:76:i,rbx>4:80:i,rbx>4:84:i,rbx>4:88:i",
            ),
            (
                ncolor::FOLD_AWAY_REGION,
                0,
                "rdx,rcx,rcx>4:72:i,rcx>4:76:i,rcx>4:88:i,r8>4:8~8d34b0$",
            ),
            (
                ncolor::PROCESS_CANDIDATE_REGION,
                0x329,
                "rdi,r14:i,rax:i,rcx:i,r15:i,r13>4:4~831d40$",
            ),
            (
                ncolor::PROCESS_CANDIDATE_REGION,
                0x52a,
                "rdi,rsi:i,rax:i,r12:i,r15:i,r13>4:4~831d40$",
            ),
            (ncolor::PROCESS_CANDIDATE, 0xc9, "rdi,rax:i"),
            (ncolor::PROCESS_CANDIDATE, 0xdb, "rdi,rax:i"),
            (ncolor::TRY_FOLD_USES, 0, "rdx,rcx>4:72:i,rcx>4:76:i"),
            (
                ncolor::INSERT_CAND_STORE,
                0,
                "rdx>4:4,rdx>1:16,rdx>8>24$,r8>4:4~831d40$,rcx>4:8~8d34b0$,rcx>4:64",
            ),
            (
                ncolor::INSERT_CAND_LOAD,
                0,
                "rdx>4:4,rdx>1:16,rdx>8>24$,r8>4:4~831d40$",
            ),
        ],
    )
}

/// One colored region of a candidate.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Region {
    /// Physical register name.
    pub reg: String,
    /// Whether the region covers the whole lifetime.
    pub full: bool,
    /// Allocated tuple range.
    pub alloc_first: i64,
    /// Allocated tuple range end.
    pub alloc_last: i64,
    /// Net benefit.
    pub net: i64,
}

/// One cost/benefit check of whether recalculating the definition beats a register.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Recalc {
    /// Benefit.
    pub benefit: i64,
    /// Cost.
    pub cost: i64,
    /// Load weight (second check) or definition count (first check).
    pub weight_a: i64,
    /// Definition weight (second check only).
    pub weight_b: i64,
    /// Register considered.
    pub reg: String,
}

/// One `NColor` candidate (lifetime).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Candidate {
    /// Processing order.
    pub order: usize,
    /// Index in the lifetime array (-1 when unknown).
    pub index: i64,
    /// Symbol name (or `tN`/`kN`/`sN`).
    pub name: String,
    /// Whether the candidate is integer class (else XMM).
    pub is_int: bool,
    /// Priority.
    pub priority: i64,
    /// First tuple of the span.
    pub first: i64,
    /// Last tuple of the span.
    pub last: i64,
    /// Definition tuples (first 64).
    pub defs: Vec<u64>,
    /// Use tuples (first 64).
    pub uses: Vec<u64>,
    /// Preferred register.
    pub pref: String,
    /// Final flags.
    pub flags: u64,
    /// Opcode of the first definition.
    pub def_op: String,
    /// Kind of the definition's source operand.
    pub def_src_kind: i64,
    /// `@slot:name` of the definition's source symbol.
    pub def_src_name: String,
    /// `NColMdIsFoldableDef` result.
    pub foldable: Option<i64>,
    /// `NColCanRecalc` result.
    pub can_recalc: Option<i64>,
    /// First recalc checks.
    pub recalc1: Vec<Recalc>,
    /// Second recalc checks.
    pub recalc2: Vec<Recalc>,
    /// Colored regions.
    pub regions: Vec<Region>,
    /// Regions folded into memory operands.
    pub folded: usize,
    /// `NColTryFoldUses` calls.
    pub try_fold_uses: usize,
}

/// One spill store or reload.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SpillEvent {
    /// Candidate name.
    pub name: String,
    /// Register stored or reloaded.
    pub reg: String,
    /// Whether this is a store (else a reload).
    pub store: bool,
}

/// The decoded allocator trace.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Allocation {
    /// Candidates in processing order.
    pub candidates: Vec<Candidate>,
    /// Spill stores and reloads in order.
    pub spills: Vec<SpillEvent>,
}

/// `tN`, `kN` or `sN` for an unnamed symbol, else its name.
pub fn sym_label(kind: &Value, num: &Value, name: &Value) -> String {
    if let Some(text) = name.as_str().filter(|s| !s.is_empty()) {
        return text.to_string();
    }
    match (kind.as_u64(), num.as_u64()) {
        (Some(k), Some(n)) => format!(
            "{}{n}",
            match k {
                3 => 't',
                13 => 'k',
                _ => 's',
            }
        ),
        _ => "?".to_string(),
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or("").to_string()
}

fn int(value: &Value) -> i64 {
    value.as_i64().unwrap_or(0)
}

/// Decodes the probe's events.
pub fn parse(events: &[Event]) -> Allocation {
    let mut out = Allocation::default();
    let mut by_ptr: HashMap<u64, usize> = HashMap::new();
    for event in events {
        let v = |i: usize| event.value(i);
        let lifetime = || v(0).as_u64().and_then(|ptr| by_ptr.get(&ptr).copied());
        match (event.kind, event.hook) {
            (EventKind::Entry, 0) => {
                let ptr = v(0).as_u64().unwrap_or(0);
                let base = v(1).as_u64().unwrap_or(0);
                let index = if base != 0 && ptr >= base {
                    ((ptr - base) / u64::from(ncolor::LIFETIME_STRIDE)) as i64
                } else {
                    -1
                };
                let ty = v(2).as_u64().unwrap_or(0);
                let class = (ty >> 12) & 0x1f;
                let collect = |value: &Value| value.items().iter().flatten().copied().collect();
                by_ptr.insert(ptr, out.candidates.len());
                out.candidates.push(Candidate {
                    order: out.candidates.len(),
                    index,
                    name: sym_label(v(4), v(3), v(5)),
                    is_int: (1u64 << class) & 0x1e != 0,
                    priority: int(v(6)),
                    first: int(v(7)),
                    last: int(v(8)),
                    defs: collect(v(10)),
                    uses: collect(v(11)),
                    pref: text(v(9)),
                    flags: 0,
                    def_op: String::new(),
                    def_src_kind: -1,
                    def_src_name: String::new(),
                    foldable: None,
                    can_recalc: None,
                    recalc1: Vec::new(),
                    recalc2: Vec::new(),
                    regions: Vec::new(),
                    folded: 0,
                    try_fold_uses: 0,
                });
            }
            (EventKind::Exit, 0) => {
                if let Some(i) = lifetime() {
                    out.candidates[i].flags = v(1).as_u64().unwrap_or(0);
                }
            }
            (EventKind::Entry, 1) => {
                if let Some(i) = lifetime() {
                    let c = &mut out.candidates[i];
                    c.def_op = v(2)
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map_or_else(|| format!("op{}", v(3).raw_text()), str::to_string);
                    c.def_src_kind = v(4).as_u64().map_or(-1, |k| k as i64);
                    if let Some((slot, name)) = (5..=8).find_map(|slot| {
                        v(slot)
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .map(|n| (slot, n))
                    }) {
                        c.def_src_name = format!("@{slot}:{name}");
                    }
                }
            }
            (EventKind::Entry, 2) => {
                if let Some(i) = lifetime() {
                    out.candidates[i].regions.push(Region {
                        reg: v(2)
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("?")
                            .to_string(),
                        full: int(v(3)) != 0,
                        alloc_first: int(v(6)),
                        alloc_last: int(v(7)),
                        net: int(v(8)),
                    });
                }
            }
            (EventKind::Entry, 3) => {
                if let Some(i) = lifetime() {
                    out.candidates[i].folded += 1;
                }
            }
            (EventKind::Entry, 4 | 5) => {
                if let Some(i) = lifetime() {
                    let check = Recalc {
                        benefit: int(v(1)),
                        cost: int(v(2)),
                        weight_a: int(v(if event.hook == 4 { 4 } else { 3 })),
                        weight_b: int(v(4)),
                        reg: text(v(5)),
                    };
                    if event.hook == 4 {
                        out.candidates[i].recalc1.push(check);
                    } else {
                        out.candidates[i].recalc2.push(check);
                    }
                }
            }
            (EventKind::Entry, 6) => {
                if let Some(i) = lifetime() {
                    out.candidates[i].foldable = Some(int(v(1)));
                }
            }
            (EventKind::Entry, 7) => {
                if let Some(i) = lifetime() {
                    out.candidates[i].can_recalc = Some(int(v(1)) & 0xff);
                }
            }
            (EventKind::Entry, 8) => {
                if let Some(i) = lifetime() {
                    out.candidates[i].try_fold_uses += 1;
                }
            }
            (EventKind::Entry, 9 | 10) => out.spills.push(SpillEvent {
                name: sym_label(v(1), v(0), v(2)),
                reg: text(v(3)),
                store: event.hook == 9,
            }),
            _ => {}
        }
    }
    out
}
