//! Read-only constants the SSE code of each side loads (`0.5f`, `__xmm@` masks), counted by
//! value: a changed count exposes re-materialised, spilled or folded floating-point constants.

use std::collections::BTreeMap;

use rebyte_core::number_text::float_repr;
use serde::Serialize;

use super::decoded::Insn;

/// One constant value whose reference count differs between the sides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConstantDelta {
    /// `0.5f`, `1.0`, or `xmm@7fffffff…` (big-endian hex, as MSVC names it).
    pub value: String,
    /// Bytes the instructions read.
    pub size: usize,
    pub orig: usize,
    pub recomp: usize,
}

impl ConstantDelta {
    /// Compiled-side count minus game-side count.
    pub fn delta(&self) -> i64 {
        self.recomp as i64 - self.orig as i64
    }
}

/// Renders the bytes of a constant by its width.
pub(super) fn render_constant(bytes: &[u8]) -> String {
    match bytes.len() {
        4 => {
            let bits = u32::from_le_bytes(bytes.try_into().unwrap_or([0; 4]));
            format!("{}f", float_repr(f64::from(f32::from_bits(bits))))
        }
        8 => {
            let bits = u64::from_le_bytes(bytes.try_into().unwrap_or([0; 8]));
            float_repr(f64::from_bits(bits))
        }
        _ => {
            let hex: String = bytes.iter().rev().map(|b| format!("{b:02x}")).collect();
            format!("xmm@{hex}")
        }
    }
}

fn counts(insns: &[Insn]) -> BTreeMap<Vec<u8>, usize> {
    let mut map = BTreeMap::new();
    for bytes in insns.iter().filter_map(|i| i.constant.as_ref()) {
        *map.entry(bytes.clone()).or_insert(0) += 1;
    }
    map
}

/// Constant values with different reference counts (or every value when `all`), largest
/// change first.
pub(super) fn constant_deltas(orig: &[Insn], recomp: &[Insn], all: bool) -> Vec<ConstantDelta> {
    let (o, r) = (counts(orig), counts(recomp));
    let mut keys: Vec<&Vec<u8>> = o.keys().chain(r.keys()).collect();
    keys.sort();
    keys.dedup();
    let mut out: Vec<ConstantDelta> = keys
        .into_iter()
        .map(|bytes| ConstantDelta {
            value: render_constant(bytes),
            size: bytes.len(),
            orig: o.get(bytes).copied().unwrap_or(0),
            recomp: r.get(bytes).copied().unwrap_or(0),
        })
        .filter(|d| all || d.orig != d.recomp)
        .collect();
    out.sort_by(|a, b| {
        b.delta()
            .abs()
            .cmp(&a.delta().abs())
            .then_with(|| a.value.cmp(&b.value))
    });
    out
}

/// Total constant references of one side.
pub(super) fn reference_count(insns: &[Insn]) -> usize {
    insns.iter().filter(|i| i.constant.is_some()).count()
}
