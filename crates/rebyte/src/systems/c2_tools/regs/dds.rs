//! `rebyte c2 dds`: `NColDetectDuplicateSpills`, which renames spilled constants back to their
//! `.rdata` source. It gives each candidate pair one bit of a 32-bit mask in LIFO list order; when
//! the mask overflows, the rest of the list is dropped and those candidates keep their stack spill.
//! The report lists the bit assignment, the dropped tail and every rename, plus the
//! `NColCanRecalc` verdicts that decide which constants become candidates at all.

use std::fmt::Write as _;

use serde::Serialize;

use super::list_text;
use crate::Error;
use crate::engines::c2trace::layout::ncolor::{self, dds};
use crate::engines::c2trace::log::{Event, EventKind};
use crate::systems::c2_tools::tracer::Probe;

/// The duplicate-spill probe (seven hooks).
pub fn probe() -> Result<Probe, Error> {
    Probe::new(
        "dds",
        &[
            (
                ncolor::CAN_RECALC,
                0,
                "rcx,rcx>8>4:4,rcx>8>1:16,rcx>8>8>24$,rdx:i/xa0,a0>8>8>24$,rax:i",
            ),
            (
                ncolor::CAN_RECALC_DEF_CHECK,
                0,
                "rdx,rdx>8>8>24$,rcx>4:8~8d34b0$/xa1,a1>8>8>24$,rax:i",
            ),
            (
                ncolor::CAN_RECALC_INTERFERENCE,
                0,
                "rdx,rdx>8>8>24$,rcx>1:12,rcx>56>8>24$/xa1,a1>8>8>24$,rax:i",
            ),
            (
                dds::IS_CANDIDATE_PAIR,
                0,
                "rcx>4:8~8d34b0$,rcx>72>56>8>24$,rcx>80>56>8>24$,rdx>4:8~8d34b0$,rdx>80>56>8>24$\
                 /xa0>72>56>8>24$,a1>80>56>8>24$,rax:i",
            ),
            (
                dds::RENAME_CANDIDATES,
                0x90,
                "rbp>56>4:4,rbp>56>8>24$,r14>4:4,r14>8>24$,rbx>4:8~8d34b0$",
            ),
            (
                dds::SCAN_AND_ASSIGN_BITS,
                dds::BIT_LOOP - dds::SCAN_AND_ASSIGN_BITS,
                "rbp,rbx>0>8>24$,rbx>8>8>24$,rbx>16>8>24$",
            ),
            (
                dds::TRUNCATE_BLOCK,
                dds::TRUNCATE_32 - dds::TRUNCATE_BLOCK,
                "rbx,rbx>0>8>24$,rbx>24>0>8>24$,rbx>24>24>0>8>24$,rbx>24>24>24>0>8>24$,\
                 rbx>24>24>24>24>0>8>24$",
            ),
        ],
    )
}

/// One bit assignment (bit `None` when the mask overflowed).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BitAssignment {
    /// Bit index, or `None` once 32 bits are used.
    pub bit: Option<u32>,
    /// The mask value.
    pub mask: u32,
    /// Candidate symbol.
    pub candidate: String,
    /// First alternative symbol.
    pub alt1: String,
    /// Second alternative symbol.
    pub alt2: String,
}

/// The decoded duplicate-spill pass.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct DuplicateSpills {
    /// Bit assignments in loop order.
    pub bits: Vec<BitAssignment>,
    /// Candidates dropped at each truncation (keep their stack spill).
    pub truncated: Vec<Vec<String>>,
    /// `(old, new, count)` renames, most frequent first (ties in first-seen order).
    pub renames: Vec<(String, String, usize)>,
    /// `NColCanRecalc` results per candidate (`name -> results`).
    pub can_recalc: Vec<(String, Vec<i64>)>,
}

fn name_of(event: &Event, index: usize) -> String {
    event.value(index).as_str().unwrap_or("").to_string()
}

/// Decodes the probe's events.
pub fn parse(events: &[Event]) -> DuplicateSpills {
    let mut out = DuplicateSpills::default();
    for event in events {
        match (event.kind, event.hook) {
            (EventKind::Exit, 0) => {
                let name = Some(name_of(event, 1))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| event.value(0).raw_text());
                let result = event.value(2).as_i64().unwrap_or(0) & 0xff;
                match out.can_recalc.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, results)) => results.push(result),
                    None => out.can_recalc.push((name, vec![result])),
                }
            }
            (EventKind::Entry, 4) => {
                let (old, new) = (name_of(event, 1), name_of(event, 3));
                match out
                    .renames
                    .iter_mut()
                    .find(|(o, n, _)| *o == old && *n == new)
                {
                    Some((_, _, count)) => *count += 1,
                    None => out.renames.push((old, new, 1)),
                }
            }
            (EventKind::Entry, 5) => {
                let mask = (event.value(0).as_u64().unwrap_or(0) & 0xffff_ffff) as u32;
                out.bits.push(BitAssignment {
                    bit: (mask != 0).then(|| 31 - mask.leading_zeros()),
                    mask,
                    candidate: name_of(event, 1),
                    alt1: name_of(event, 2),
                    alt2: name_of(event, 3),
                });
            }
            (EventKind::Entry, 6) => out.truncated.push(
                (1..6)
                    .map(|i| name_of(event, i))
                    .filter(|n| !n.is_empty())
                    .collect(),
            ),
            _ => {}
        }
    }
    out.renames
        .sort_by_key(|(_, _, count)| std::cmp::Reverse(*count));
    out
}

/// The report.
pub fn render(d: &DuplicateSpills) -> String {
    let mut out = format!(
        "\n=== DDS 32-bit Bitmask Assignment ({:#x}): {} entries ===\n",
        dds::BIT_LOOP,
        d.bits.len()
    );
    for b in &d.bits {
        let label = b
            .bit
            .map_or_else(|| "TRUNC!".to_string(), |bit| format!("bit {bit:2}"));
        let _ = writeln!(
            out,
            "  {label} (0x{:08x})  cand={:44} alt1={} alt2={}",
            b.mask, b.candidate, b.alt1, b.alt2
        );
    }
    if !d.truncated.is_empty() {
        let _ = writeln!(
            out,
            "\n=== DDS Truncated (>32 cap at {:#x}) ===",
            dds::TRUNCATE_32
        );
        for dropped in &d.truncated {
            let _ = writeln!(out, "  DROPPED (keep stack spill): {}", list_text(dropped));
        }
    }
    let _ = writeln!(
        out,
        "\n=== NColDdsRenameCandidates actual renames ({} distinct pairs) ===",
        d.renames.len()
    );
    for (old, new, count) in &d.renames {
        let _ = writeln!(out, "  {count:3}x  {old:44} -> {new}");
    }
    out
}
