//! Splits both sides of a function into regions that start at the same aligned call, so a
//! large function can be compared one region at a time even after code sizes drift apart.

use std::collections::BTreeMap;
use std::ops::Range;

use serde::Serialize;

use super::calls::{CallAlignment, CallSite};
use super::decoded::{Insn, mnemonic_name};

/// Target bytes per region when the count is chosen automatically.
pub(super) const AUTO_REGION_BYTES: usize = 1_700;
/// Most regions chosen automatically.
pub(super) const AUTO_REGION_MAX: usize = 16;

/// How to choose region boundaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegionSpec {
    /// About one region per [`AUTO_REGION_BYTES`], at most [`AUTO_REGION_MAX`].
    Auto,
    /// This many regions, cut at the aligned calls nearest to even byte boundaries.
    Count(usize),
    /// One region per gap between aligned calls.
    PerCall,
    /// Game-side offset ranges; each range's first aligned call starts a region.
    Ranges(Vec<(u32, u32)>),
}

/// One region: instruction index ranges on each side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub index: usize,
    pub orig: Range<usize>,
    pub recomp: Range<usize>,
}

/// Parses `--regions`: a count or `calls`.
pub fn parse_region_count(text: &str) -> Result<RegionSpec, String> {
    if text.eq_ignore_ascii_case("calls") {
        return Ok(RegionSpec::PerCall);
    }
    match text.parse::<usize>() {
        Ok(0) | Err(_) => Err(format!(
            "`{text}` is neither a positive region count nor `calls`"
        )),
        Ok(n) => Ok(RegionSpec::Count(n)),
    }
}

/// Parses `--ranges 0x0-0x9c,0x9c-0x4b9`: function-relative game offsets.
pub fn parse_ranges(text: &str) -> Result<RegionSpec, String> {
    let number = |s: &str| {
        let s = s.trim();
        let parsed = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => s.parse::<u32>(),
        };
        parsed.map_err(|_| format!("`{s}` is not an offset"))
    };
    let mut ranges = Vec::new();
    for part in text.split(',').filter(|p| !p.trim().is_empty()) {
        let (start, end) = part
            .split_once('-')
            .ok_or_else(|| format!("`{part}` is not a START-END range"))?;
        let (start, end) = (number(start)?, number(end)?);
        if end <= start {
            return Err(format!("range `{part}` is empty"));
        }
        ranges.push((start, end));
    }
    if ranges.is_empty() {
        return Err("no ranges given".to_string());
    }
    ranges.sort_unstable();
    Ok(RegionSpec::Ranges(ranges))
}

/// Regions for `spec`. Cuts sit on aligned calls; a region starts with its anchor call.
pub(super) fn plan(
    orig: &[Insn],
    recomp: &[Insn],
    orig_calls: &[CallSite],
    recomp_calls: &[CallSite],
    alignment: &CallAlignment,
    spec: &RegionSpec,
) -> Vec<Region> {
    let orig_size = orig.last().map_or(0, |i| i.end() as usize);
    // (orig insn, recomp insn, orig offset) of each aligned call, increasing on both sides.
    let anchors: Vec<(usize, usize, u32)> = alignment
        .anchors()
        .map(|p| {
            let o = &orig_calls[p.orig];
            (o.insn, recomp_calls[p.recomp].insn, o.off)
        })
        .filter(|&(o, r, _)| o > 0 && r > 0)
        .collect();
    let cuts: Vec<(usize, usize)> = match spec {
        RegionSpec::PerCall => anchors.iter().map(|&(o, r, _)| (o, r)).collect(),
        RegionSpec::Auto => {
            let count = orig_size
                .div_ceil(AUTO_REGION_BYTES)
                .clamp(1, AUTO_REGION_MAX);
            nearest_cuts(&anchors, orig_size, count)
        }
        RegionSpec::Count(count) => nearest_cuts(&anchors, orig_size, *count),
        RegionSpec::Ranges(ranges) => {
            let mut cuts = Vec::new();
            for &(start, end) in ranges {
                if let Some(&(o, r, _)) = anchors
                    .iter()
                    .find(|&&(_, _, off)| off >= start && off < end)
                    && cuts.last().is_none_or(|&(lo, _)| o > lo)
                {
                    cuts.push((o, r));
                }
            }
            cuts
        }
    };
    let mut bounds = vec![(0usize, 0usize)];
    bounds.extend(cuts);
    bounds.push((orig.len(), recomp.len()));
    bounds
        .windows(2)
        .enumerate()
        .map(|(index, w)| Region {
            index,
            orig: w[0].0..w[1].0,
            recomp: w[0].1..w[1].1,
        })
        .collect()
}

/// For `count` regions: the anchor nearest each even byte boundary, strictly increasing.
fn nearest_cuts(
    anchors: &[(usize, usize, u32)],
    orig_size: usize,
    count: usize,
) -> Vec<(usize, usize)> {
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let mut next = 0usize;
    for k in 1..count.max(1) {
        let target = (orig_size * k / count) as i64;
        let Some(best) =
            (next..anchors.len()).min_by_key(|&a| ((anchors[a].2 as i64 - target).abs(), a))
        else {
            break;
        };
        cuts.push((anchors[best].0, anchors[best].1));
        next = best + 1;
    }
    cuts
}

/// One mnemonic whose count differs between the sides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpcodeDelta {
    pub mnemonic: String,
    pub orig: usize,
    pub recomp: usize,
}

impl OpcodeDelta {
    /// Compiled-side count minus game-side count.
    pub fn delta(&self) -> i64 {
        self.recomp as i64 - self.orig as i64
    }
}

fn counts(insns: &[Insn]) -> BTreeMap<String, usize> {
    let mut map = BTreeMap::new();
    for insn in insns {
        *map.entry(mnemonic_name(insn.mnemonic())).or_insert(0) += 1;
    }
    map
}

/// Mnemonics whose counts differ, largest change first.
pub(super) fn opcode_deltas(orig: &[Insn], recomp: &[Insn]) -> Vec<OpcodeDelta> {
    let (o, r) = (counts(orig), counts(recomp));
    let mut names: Vec<&String> = o.keys().chain(r.keys()).collect();
    names.sort();
    names.dedup();
    let mut out: Vec<OpcodeDelta> = names
        .into_iter()
        .map(|name| OpcodeDelta {
            mnemonic: name.clone(),
            orig: o.get(name).copied().unwrap_or(0),
            recomp: r.get(name).copied().unwrap_or(0),
        })
        .filter(|d| d.orig != d.recomp)
        .collect();
    out.sort_by(|a, b| {
        b.delta()
            .abs()
            .cmp(&a.delta().abs())
            .then_with(|| a.mnemonic.cmp(&b.mnemonic))
    });
    out
}

/// `ja:+1 jbe:-1` for the first `limit` deltas.
pub(super) fn render_deltas(deltas: &[OpcodeDelta], limit: usize) -> String {
    let mut parts: Vec<String> = deltas
        .iter()
        .take(limit)
        .map(|d| format!("{}:{:+}", d.mnemonic, d.delta()))
        .collect();
    if deltas.len() > limit {
        parts.push(format!("(+{} more)", deltas.len() - limit));
    }
    parts.join(" ")
}
