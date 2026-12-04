//! Call sequences of both sides and their alignment: the longest common subsequence of
//! compatible calls, with the calls left in each gap paired up as mismatches.

use serde::Serialize;

use super::decoded::{CallSig, Insn};

/// One call instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallSite {
    /// Index into the side's instruction list.
    pub insn: usize,
    pub off: u32,
    pub sig: CallSig,
}

/// The calls of one side, in order.
pub(super) fn call_sites(insns: &[Insn]) -> Vec<CallSite> {
    insns
        .iter()
        .enumerate()
        .filter_map(|(insn, i)| {
            i.call.clone().map(|sig| CallSite {
                insn,
                off: i.off,
                sig,
            })
        })
        .collect()
}

/// How an aligned pair of calls relates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PairKind {
    /// Same target.
    Exact,
    /// One side names a symbol without a game address: equal as far as can be told.
    Soft,
    /// Different targets at the same place in the sequence.
    Mismatch,
}

/// Whether two call signatures can be the same call.
pub(super) fn compatible(orig: &CallSig, recomp: &CallSig) -> Option<PairKind> {
    match (orig, recomp) {
        (a, b) if a == b => Some(PairKind::Exact),
        (CallSig::Name(_), CallSig::Address(_)) | (CallSig::Address(_), CallSig::Name(_)) => {
            Some(PairKind::Soft)
        }
        _ => None,
    }
}

/// A pair of calls, by index into each side's call list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallPair {
    pub orig: usize,
    pub recomp: usize,
    pub kind: PairKind,
}

/// The aligned call sequences.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallAlignment {
    pub pairs: Vec<CallPair>,
    pub orig_only: Vec<usize>,
    pub recomp_only: Vec<usize>,
}

impl CallAlignment {
    /// Calls that align exactly or softly.
    pub fn matched(&self) -> usize {
        self.pairs
            .iter()
            .filter(|p| p.kind != PairKind::Mismatch)
            .count()
    }

    /// Pairs where one side names a symbol without a game address.
    pub fn soft(&self) -> usize {
        self.pairs
            .iter()
            .filter(|p| p.kind == PairKind::Soft)
            .count()
    }

    /// Pairs usable as region anchors (exact or soft), in order.
    pub fn anchors(&self) -> impl Iterator<Item = &CallPair> {
        self.pairs.iter().filter(|p| p.kind != PairKind::Mismatch)
    }
}

/// Aligns the two call sequences.
pub(super) fn align(orig: &[CallSite], recomp: &[CallSite]) -> CallAlignment {
    let (n, m) = (orig.len(), recomp.len());
    let stride = m + 1;
    let mut dp = vec![0u32; (n + 1) * stride];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let diag = if compatible(&orig[i].sig, &recomp[j].sig).is_some() {
                dp[(i + 1) * stride + j + 1] + 1
            } else {
                0
            };
            dp[i * stride + j] = diag
                .max(dp[(i + 1) * stride + j])
                .max(dp[i * stride + j + 1]);
        }
    }
    let mut out = CallAlignment::default();
    let (mut gap_o, mut gap_r) = (Vec::new(), Vec::new());
    let flush = |out: &mut CallAlignment, gap_o: &mut Vec<usize>, gap_r: &mut Vec<usize>| {
        let paired = gap_o.len().min(gap_r.len());
        for k in 0..paired {
            out.pairs.push(CallPair {
                orig: gap_o[k],
                recomp: gap_r[k],
                kind: PairKind::Mismatch,
            });
        }
        out.orig_only.extend_from_slice(&gap_o[paired..]);
        out.recomp_only.extend_from_slice(&gap_r[paired..]);
        gap_o.clear();
        gap_r.clear();
    };
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if let Some(kind) = compatible(&orig[i].sig, &recomp[j].sig)
            && dp[i * stride + j] == dp[(i + 1) * stride + j + 1] + 1
        {
            flush(&mut out, &mut gap_o, &mut gap_r);
            out.pairs.push(CallPair {
                orig: i,
                recomp: j,
                kind,
            });
            i += 1;
            j += 1;
        } else if dp[(i + 1) * stride + j] >= dp[i * stride + j + 1] {
            gap_o.push(i);
            i += 1;
        } else {
            gap_r.push(j);
            j += 1;
        }
    }
    gap_o.extend(i..n);
    gap_r.extend(j..m);
    flush(&mut out, &mut gap_o, &mut gap_r);
    out
}
