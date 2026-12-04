//! Combines both decoded sides of one function: call alignment, regions, per-region
//! statistics, and lockstep positions for side-by-side windows. No I/O.

use serde::Serialize;

use super::calls::{CallAlignment, CallSite, PairKind, align, call_sites};
use super::decoded::Insn;
use super::regions::{OpcodeDelta, Region, RegionSpec, opcode_deltas, plan};
use crate::engines::binary::disasm;

/// The code and instructions of one side.
#[derive(Debug, Clone)]
pub struct Side {
    pub code: Vec<u8>,
    pub insns: Vec<Insn>,
    pub calls: Vec<CallSite>,
}

impl Side {
    /// A side from its code and decoded instructions; collects its calls.
    pub fn new(code: Vec<u8>, insns: Vec<Insn>) -> Self {
        let calls = call_sites(&insns);
        Self { code, insns, calls }
    }

    /// Byte range covered by an instruction index range.
    pub fn byte_range(&self, insns: &std::ops::Range<usize>) -> (u32, u32) {
        if insns.is_empty() {
            let at = self
                .insns
                .get(insns.start)
                .map_or_else(|| self.insns.last().map_or(0, Insn::end), |i| i.off);
            return (at, at);
        }
        (self.insns[insns.start].off, self.insns[insns.end - 1].end())
    }
}

/// Weighted instruction matches of [`disasm::classified_diff_with_metrics`] and its
/// denominator (`max(orig, recomp)` instructions).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Fuzzy {
    pub weighted: f64,
    pub denominator: usize,
}

impl Fuzzy {
    /// The match in percent (100 for an empty function).
    pub fn pct(self) -> f64 {
        if self.denominator == 0 {
            100.0
        } else {
            100.0 * self.weighted / self.denominator as f64
        }
    }
}

/// Fuzzy instruction match of two code slices, through the checker's classified diff.
pub(super) fn fuzzy(orig: &[u8], recomp: &[u8]) -> Fuzzy {
    if orig.is_empty() && recomp.is_empty() {
        return Fuzzy::default();
    }
    match disasm::classified_diff_with_metrics(orig, recomp) {
        Ok(diff) => {
            let m = diff.metrics;
            Fuzzy {
                weighted: m.matched as f64
                    + 0.75 * m.reg_only as f64
                    + 0.25 * (m.offset_imm + m.target) as f64,
                denominator: m.orig_insns.max(m.recomp_insns),
            }
        }
        Err(_) => Fuzzy {
            weighted: 0.0,
            denominator: 1,
        },
    }
}

/// Statistics of one region.
#[derive(Debug, Clone, Serialize)]
pub struct RegionStats {
    pub index: usize,
    pub orig_start: u32,
    pub orig_end: u32,
    pub recomp_start: u32,
    pub recomp_end: u32,
    pub orig_insns: usize,
    pub recomp_insns: usize,
    pub orig_calls: usize,
    pub recomp_calls: usize,
    pub call_mismatches: usize,
    /// The call that starts the region (`FUN_14…`), none for the first region.
    pub anchor: Option<String>,
    /// Every instruction pair is the same in lockstep.
    pub identical: bool,
    pub fuzzy_pct: f64,
    #[serde(skip)]
    pub fuzzy: Fuzzy,
    pub opcodes: Vec<OpcodeDelta>,
}

impl RegionStats {
    /// Bytes of the region on the game side.
    pub fn orig_bytes(&self) -> u32 {
        self.orig_end - self.orig_start
    }

    /// Bytes of the region on the compiled side.
    pub fn recomp_bytes(&self) -> u32 {
        self.recomp_end - self.recomp_start
    }
}

/// Both sides, aligned and split into regions.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub orig: Side,
    pub recomp: Side,
    pub alignment: CallAlignment,
    pub regions: Vec<Region>,
    pub stats: Vec<RegionStats>,
}

fn in_range(calls: &[CallSite], range: &std::ops::Range<usize>) -> Vec<usize> {
    calls
        .iter()
        .enumerate()
        .filter(|(_, c)| range.contains(&c.insn))
        .map(|(k, _)| k)
        .collect()
}

impl Analysis {
    /// Aligns the calls of both sides, plans regions by `spec` and measures each region.
    pub fn new(orig: Side, recomp: Side, spec: &RegionSpec) -> Self {
        let alignment = align(&orig.calls, &recomp.calls);
        let regions = plan(
            &orig.insns,
            &recomp.insns,
            &orig.calls,
            &recomp.calls,
            &alignment,
            spec,
        );
        let stats = regions
            .iter()
            .map(|region| region_stats(&orig, &recomp, &alignment, region))
            .collect();
        Self {
            orig,
            recomp,
            alignment,
            regions,
            stats,
        }
    }

    /// Fuzzy match over the whole function: the sum of the regions' weighted matches.
    pub fn fuzzy(&self) -> Fuzzy {
        self.stats.iter().fold(Fuzzy::default(), |acc, s| Fuzzy {
            weighted: acc.weighted + s.fuzzy.weighted,
            denominator: acc.denominator + s.fuzzy.denominator,
        })
    }

    /// The first lockstep position whose instructions differ: (region, index in region).
    pub fn first_mismatch(&self) -> Option<(usize, usize)> {
        for region in &self.regions {
            let n = region.orig.len().max(region.recomp.len());
            for k in 0..n {
                let o = self
                    .orig
                    .insns
                    .get(region.orig.start + k)
                    .filter(|_| k < region.orig.len());
                let r = self
                    .recomp
                    .insns
                    .get(region.recomp.start + k)
                    .filter(|_| k < region.recomp.len());
                match (o, r) {
                    (Some(o), Some(r)) if o.same_as(r) => {}
                    _ => return Some((region.index, k)),
                }
            }
        }
        None
    }

    /// The lockstep position of the game-side instruction covering function offset `off`.
    pub fn position_of(&self, off: u32) -> Option<(usize, usize)> {
        let idx = self
            .orig
            .insns
            .iter()
            .position(|i| off >= i.off && off < i.end())?;
        let region = self.regions.iter().find(|r| r.orig.contains(&idx))?;
        Some((region.index, idx - region.orig.start))
    }

    /// Lockstep instruction pairs `[k - before, k + after)` of `region`.
    pub fn window(
        &self,
        region: usize,
        k: usize,
        before: usize,
        after: usize,
    ) -> Vec<(Option<&Insn>, Option<&Insn>)> {
        let Some(region) = self.regions.get(region) else {
            return Vec::new();
        };
        let n = region.orig.len().max(region.recomp.len());
        (k.saturating_sub(before)..(k + after).min(n))
            .map(|j| {
                let o = (j < region.orig.len()).then(|| &self.orig.insns[region.orig.start + j]);
                let r =
                    (j < region.recomp.len()).then(|| &self.recomp.insns[region.recomp.start + j]);
                (o, r)
            })
            .collect()
    }
}

fn region_stats(
    orig: &Side,
    recomp: &Side,
    alignment: &CallAlignment,
    region: &Region,
) -> RegionStats {
    let (orig_start, orig_end) = orig.byte_range(&region.orig);
    let (recomp_start, recomp_end) = recomp.byte_range(&region.recomp);
    let orig_calls = in_range(&orig.calls, &region.orig);
    let recomp_calls = in_range(&recomp.calls, &region.recomp);
    let call_mismatches = alignment
        .pairs
        .iter()
        .filter(|p| p.kind == PairKind::Mismatch && orig_calls.contains(&p.orig))
        .count()
        + alignment
            .orig_only
            .iter()
            .filter(|k| orig_calls.contains(k))
            .count()
        + alignment
            .recomp_only
            .iter()
            .filter(|k| recomp_calls.contains(k))
            .count();
    let o = &orig.insns[region.orig.clone()];
    let r = &recomp.insns[region.recomp.clone()];
    let identical = o.len() == r.len() && o.iter().zip(r).all(|(a, b)| a.same_as(b));
    let fuzzy = if identical {
        Fuzzy {
            weighted: o.len() as f64,
            denominator: o.len(),
        }
    } else {
        self::fuzzy(
            &orig.code[orig_start as usize..orig_end as usize],
            &recomp.code[recomp_start as usize..recomp_end as usize],
        )
    };
    let anchor = (region.orig.start > 0)
        .then(|| orig.calls.iter().find(|c| c.insn == region.orig.start))
        .flatten()
        .map(|c| c.sig.label());
    RegionStats {
        index: region.index,
        orig_start,
        orig_end,
        recomp_start,
        recomp_end,
        orig_insns: o.len(),
        recomp_insns: r.len(),
        orig_calls: orig_calls.len(),
        recomp_calls: recomp_calls.len(),
        call_mismatches,
        anchor,
        identical,
        fuzzy_pct: fuzzy.pct(),
        fuzzy,
        opcodes: opcode_deltas(o, r),
    }
}
