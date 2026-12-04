//! `rebyte c2 subsume`: why `NColSubsumption` merged two lifetimes into one register candidate
//! or kept them apart.
//!
//! Per copy between lifetimes `A` (kept) and `B` (absorbed), the pass (disassembly of `0x27450`):
//! 1. requires both lifetimes' `+0xe8` words to be equal;
//! 2. calls the interference test `0x2d8750(A, B, tuple, 1)` and skips on a nonzero result;
//! 3. calls it again as `0x2d8750(B, A, 0, 1)`; a nonzero result skips unless `B` has no uses;
//! 4. merges with `0x2a2140(kept, absorbed)`; some paths swap the two first, so the merge site
//!    decides which lifetime survives.
//!
//! Hooks sit at each of those points, so every considered pair shows the step that decided it.

use std::fmt::Write as _;

use regex::RegexBuilder;
use serde::Serialize;

use crate::Error;
use crate::engines::c2trace::layout::ncolor;
use crate::engines::c2trace::layout::ncolor::subsumption::{
    AFTER_FIRST_TEST, AFTER_SECOND_TEST, BEFORE_MERGE, WORD_COMPARE,
};
use crate::engines::c2trace::log::{Event, EventKind};
use crate::systems::c2_tools::tracer::Probe;

/// The subsumption probe.
pub fn probe() -> Result<Probe, Error> {
    let s = ncolor::SUBSUMPTION;
    Probe::new(
        "subsume",
        &[
            (
                s,
                WORD_COMPARE - s,
                "rbx,r13,rbx>8>8>0x18$,r13>8>8>0x18$,rbx>4:0xe8,r13>4:0xe8,r12:i,\
                 rbx>8>1:0x10,rbx>8>4:0x4,r13>8>1:0x10,r13>8>4:0x4",
            ),
            (s, AFTER_FIRST_TEST - s, "rbx,r13,rax"),
            (s, AFTER_SECOND_TEST - s, "rbx,r13,rax"),
            (
                s,
                BEFORE_MERGE - s,
                "rdi,r9,rdi>8>8>0x18$,r9>8>8>0x18$,rdi>8>1:0x10,rdi>8>4:0x4,r9>8>1:0x10,r9>8>4:0x4",
            ),
        ],
    )
}

/// What decided a considered pair.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum Outcome {
    /// The pair was merged.
    Merged,
    /// The `+0xe8` words differ.
    WordsDiffer,
    /// `A` interferes with `B`.
    Interferes,
    /// `B` interferes with `A` and `B` has uses.
    ReverseInterferes,
    /// The pass moved on without merging for another reason.
    NotMerged,
}

impl Outcome {
    fn text(self) -> &'static str {
        match self {
            Outcome::Merged => "MERGED",
            Outcome::WordsDiffer => "separate: +0xe8 words differ",
            Outcome::Interferes => "separate: A interferes with B",
            Outcome::ReverseInterferes => "separate: B interferes with A",
            Outcome::NotMerged => "separate: later check",
        }
    }
}

/// One considered pair.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Pair {
    /// Copy tuple number.
    pub tuple: i64,
    /// Kept lifetime.
    pub kept: String,
    /// Absorbed lifetime.
    pub absorbed: String,
    /// `+0xe8` words of kept and absorbed.
    pub words: (u64, u64),
    /// Decision.
    pub outcome: Outcome,
    #[serde(skip)]
    ptrs: (u64, u64),
}

/// The lifetime's name, or `tN`/`kN`/`sN` like the allocator report, or its address.
fn name(event: &Event, index: usize, ptr: u64) -> String {
    let (kind_at, num_at) = match index {
        2 => (
            if event.hook == 0 { 7 } else { 4 },
            if event.hook == 0 { 8 } else { 5 },
        ),
        _ => (
            if event.hook == 0 { 9 } else { 6 },
            if event.hook == 0 { 10 } else { 7 },
        ),
    };
    let label = super::sym_label(
        event.value(kind_at),
        event.value(num_at),
        event.value(index),
    );
    if label == "?" {
        format!("L@{ptr:x}")
    } else {
        label
    }
}

/// Decodes the probe's events into considered pairs, in order.
pub fn parse(events: &[Event]) -> Vec<Pair> {
    let mut pairs: Vec<Pair> = Vec::new();
    for event in events.iter().filter(|e| e.kind == EventKind::Entry) {
        let ptr = |i: usize| event.value(i).as_u64().unwrap_or(0);
        let current = pairs
            .last_mut()
            .filter(|pair| pair.ptrs == (ptr(0), ptr(1)));
        match event.hook {
            0 => {
                let words = (ptr(4), ptr(5));
                pairs.push(Pair {
                    tuple: event.value(6).as_i64().unwrap_or(0),
                    kept: name(event, 2, ptr(0)),
                    absorbed: name(event, 3, ptr(1)),
                    words,
                    outcome: if words.0 == words.1 {
                        Outcome::NotMerged
                    } else {
                        Outcome::WordsDiffer
                    },
                    ptrs: (ptr(0), ptr(1)),
                });
            }
            1 => {
                if let Some(pair) = current
                    && ptr(2) & 0xff != 0
                {
                    pair.outcome = Outcome::Interferes;
                }
            }
            2 => {
                if let Some(pair) = current
                    && ptr(2) & 0xff != 0
                {
                    pair.outcome = Outcome::ReverseInterferes;
                }
            }
            3 => match pairs
                .last_mut()
                .filter(|pair| pair.ptrs == (ptr(0), ptr(1)) || pair.ptrs == (ptr(1), ptr(0)))
            {
                Some(pair) => {
                    pair.outcome = Outcome::Merged;
                    pair.kept = name(event, 2, ptr(0));
                    pair.absorbed = name(event, 3, ptr(1));
                    pair.ptrs = (ptr(0), ptr(1));
                }
                None => pairs.push(Pair {
                    tuple: -1,
                    kept: name(event, 2, ptr(0)),
                    absorbed: name(event, 3, ptr(1)),
                    words: (0, 0),
                    outcome: Outcome::Merged,
                    ptrs: (ptr(0), ptr(1)),
                }),
            },
            _ => {}
        }
    }
    pairs
}

/// The report: every considered pair (or those matching `grep`), then merge counts per kept
/// lifetime.
pub fn render(pairs: &[Pair], function: &str, grep: Option<&str>) -> Result<String, Error> {
    let regex = grep
        .map(|g| RegexBuilder::new(g).case_insensitive(true).build())
        .transpose()
        .map_err(|error| Error::Service(format!("bad --grep: {error}")))?;
    let merged = pairs
        .iter()
        .filter(|p| p.outcome == Outcome::Merged)
        .count();
    let mut out = format!(
        "\n=== NColSubsumption for {function}: {} pairs considered, {merged} merged ===\n",
        pairs.len()
    );
    for pair in pairs {
        let line = format!(
            "  t{:5}  {:28} <- {:28} words={:x}/{:x}  {}",
            pair.tuple,
            pair.kept,
            pair.absorbed,
            pair.words.0,
            pair.words.1,
            pair.outcome.text()
        );
        if regex.as_ref().is_none_or(|r| r.is_match(&line)) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for pair in pairs.iter().filter(|p| p.outcome == Outcome::Merged) {
        match groups.iter_mut().find(|(kept, _)| *kept == pair.kept) {
            Some((_, absorbed)) => absorbed.push(&pair.absorbed),
            None => groups.push((&pair.kept, vec![&pair.absorbed])),
        }
    }
    groups.retain(|(kept, absorbed)| {
        regex
            .as_ref()
            .is_none_or(|r| r.is_match(kept) || absorbed.iter().any(|a| r.is_match(a)))
    });
    out.push_str("\n--- Lifetimes that absorbed others ---\n");
    for (kept, absorbed) in groups {
        let _ = writeln!(
            out,
            "  {kept:28} absorbed {}: {}",
            absorbed.len(),
            absorbed.join(", ")
        );
    }
    Ok(out)
}
