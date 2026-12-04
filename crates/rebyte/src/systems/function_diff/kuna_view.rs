//! Kuna-vs-Kuna view: decompiles the game's function and the compiled object's function with
//! Kuna and diffs the normalised pseudo-C, segmented at the regions' anchor calls.

use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::analysis::Analysis;
use super::decoded::CallSig;
use crate::Error;
use crate::engines::kuna::runner::{KunaRunner, SubprocessKunaRunner};
use crate::engines::kuna::semantic_diff::{BodyLine, body_lines, cut_at_landmarks, diff_lines};
use crate::engines::kuna::{decompile_targets_cached, require_kuna_for};
use rebyte_core::workspace as paths;

/// Unchanged lines shown around each change.
const CONTEXT_LINES: usize = 2;

/// One Kuna segment: the code from one landmark call to the next.
#[derive(Debug, Clone, Serialize)]
pub struct KunaSegment {
    pub index: usize,
    /// Regions the segment covers (regions whose anchor is not a direct call merge forward).
    pub first_region: usize,
    pub last_region: usize,
    pub landmark: Option<String>,
    pub orig_lines: usize,
    pub recomp_lines: usize,
    pub similarity_pct: f64,
    /// Diff lines, filled for the requested region's segment.
    pub diff: Vec<String>,
}

/// `rebyte diff kuna`.
#[derive(Debug, Clone, Serialize)]
pub struct KunaReport {
    pub address: u64,
    pub orig_lines: usize,
    pub recomp_lines: usize,
    pub similarity_pct: f64,
    pub recomp_from_cache: bool,
    pub segments: Vec<KunaSegment>,
}

fn hex_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    std::fs::write(path, bytes).map_err(|source| Error::Io {
        op: "writing",
        path: path.to_path_buf(),
        source,
    })
}

/// Kuna pseudo-C of `FUN_<address>` in `obj_bytes`, cached under `.rebyte/cache/kuna_diff/`
/// by the object's SHA-256.
fn recomp_pseudo_c(root: &Path, address: u64, obj_bytes: &[u8]) -> Result<(String, bool), Error> {
    let dir = paths::cache_for(root).join("kuna_diff");
    std::fs::create_dir_all(&dir).map_err(|source| Error::Io {
        op: "creating",
        path: dir.clone(),
        source,
    })?;
    let sha = hex_sha256(obj_bytes);
    let cached = dir.join(format!("{sha}_{address:x}.c"));
    if let Ok(text) = std::fs::read_to_string(&cached) {
        return Ok((text, true));
    }
    let install = require_kuna_for(root)?;
    let obj = dir.join(format!("{sha}.obj"));
    write(&obj, obj_bytes)?;
    let runner = SubprocessKunaRunner::new(install, dir.clone());
    let batch = runner.decompile_coff_obj(&obj);
    let _ = std::fs::remove_file(&obj);
    let needle = format!("FUN_{address:x}");
    let code = batch?
        .functions
        .into_iter()
        .find(|f| f.name.contains(&needle))
        .and_then(|f| f.code)
        .ok_or_else(|| Error::Service(format!("Kuna produced no pseudo-C for {needle}")))?;
    write(&cached, code.as_bytes())?;
    Ok((code, false))
}

/// Decompiles both sides of `analysis` and diffs them per segment; the segment holding
/// `region` (if given) carries its diff lines.
pub fn kuna_report(
    address: u64,
    class_name: Option<&str>,
    obj_bytes: &[u8],
    analysis: &Analysis,
    region: Option<usize>,
) -> Result<KunaReport, Error> {
    let root = paths::root()?;
    let orig_c = decompile_targets_cached(&root, class_name, &[address])?
        .remove(&address)
        .map(|f| f.pseudo_c)
        .filter(|c| !c.trim().is_empty())
        .ok_or_else(|| Error::Service(format!("Kuna produced no pseudo-C for {address:#x}")))?;
    let (recomp_c, recomp_from_cache) = recomp_pseudo_c(&root, address, obj_bytes)?;
    Ok(segment_report(
        address,
        &body_lines(&orig_c),
        &body_lines(&recomp_c),
        analysis,
        region,
        recomp_from_cache,
    ))
}

/// Segments both bodies at the regions' direct-call anchors and diffs each segment.
pub(super) fn segment_report(
    address: u64,
    orig: &[BodyLine],
    recomp: &[BodyLine],
    analysis: &Analysis,
    region: Option<usize>,
    recomp_from_cache: bool,
) -> KunaReport {
    // (first region of the segment, landmark address)
    let landmarks: Vec<(usize, u64)> = analysis
        .regions
        .iter()
        .skip(1)
        .filter_map(|r| {
            let call = analysis
                .orig
                .calls
                .iter()
                .find(|c| c.insn == r.orig.start)?;
            match call.sig {
                CallSig::Address(a) => Some((r.index, a)),
                _ => None,
            }
        })
        .collect();
    let addresses: Vec<u64> = landmarks.iter().map(|&(_, a)| a).collect();
    let (kept, o_cuts, r_cuts) = cut_at_landmarks(orig, recomp, &addresses);
    // (first region, landmark address) of each segment after the entry segment.
    let starts: Vec<(usize, u64)> = kept.iter().map(|&k| landmarks[k]).collect();
    let last_region = analysis.regions.len().saturating_sub(1);
    let mut matched = 0usize;
    let segments = (0..o_cuts.len())
        .map(|k| {
            let first_region = if k == 0 { 0 } else { starts[k - 1].0 };
            let end_region = starts
                .get(k)
                .map_or(last_region, |&(r, _)| r.saturating_sub(1))
                .max(first_region);
            let wanted = region.is_some_and(|r| r >= first_region && r <= end_region);
            let diff = diff_lines(
                &orig[o_cuts[k].clone()],
                &recomp[r_cuts[k].clone()],
                CONTEXT_LINES,
            );
            matched += diff.matched;
            KunaSegment {
                index: k,
                first_region,
                last_region: end_region,
                landmark: (k > 0).then(|| format!("FUN_{:x}", starts[k - 1].1)),
                orig_lines: o_cuts[k].len(),
                recomp_lines: r_cuts[k].len(),
                similarity_pct: diff.similarity_pct,
                diff: if wanted { diff.lines } else { Vec::new() },
            }
        })
        .collect();
    let total = orig.len() + recomp.len();
    KunaReport {
        address,
        orig_lines: orig.len(),
        recomp_lines: recomp.len(),
        similarity_pct: if total == 0 {
            100.0
        } else {
            200.0 * matched as f64 / total as f64
        },
        recomp_from_cache,
        segments,
    }
}

/// Text rendering of a [`KunaReport`]: the segment table and any requested diff.
pub fn kuna_text(report: &KunaReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "=== Kuna FUN_{:x}: {} vs {} body lines, {:.1}% similar (recomp pseudo-C {})",
        report.address,
        report.orig_lines,
        report.recomp_lines,
        report.similarity_pct,
        if report.recomp_from_cache {
            "cached"
        } else {
            "decompiled"
        }
    );
    let _ = writeln!(
        out,
        "  seg  regions   starts at          orig L  recomp L   similar"
    );
    for s in &report.segments {
        let _ = writeln!(
            out,
            "  {:>3}  {:>3}..{:<4} {:<18} {:>6}  {:>8}  {:>7.1}%",
            s.index,
            s.first_region,
            s.last_region,
            s.landmark.as_deref().unwrap_or("(entry)"),
            s.orig_lines,
            s.recomp_lines,
            s.similarity_pct
        );
    }
    let mut shown = false;
    for s in report.segments.iter().filter(|s| !s.diff.is_empty()) {
        shown = true;
        let _ = writeln!(
            out,
            "\n=== Segment {} (regions {}..{}): `-` game, `+` compiled ===",
            s.index, s.first_region, s.last_region
        );
        for line in &s.diff {
            let _ = writeln!(out, "{line}");
        }
    }
    if !shown {
        let _ = writeln!(
            out,
            "\n(pass --region K to print the diff of the segment holding region K)"
        );
    }
    out
}
