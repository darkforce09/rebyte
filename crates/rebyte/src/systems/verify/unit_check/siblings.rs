//! Shared baseline-identity initialization and settled-sibling regression verification.

use std::collections::HashMap;
use std::path::Path;

use super::{RUNS, compile_object, function_identities, holds, judge_coff};
use crate::engines::binary::object_file::ObjectFile;
use rebyte_core::units as recipe;

/// Result of checking previously settled sibling functions in a candidate COFF object.
#[derive(Debug, Default)]
pub struct SiblingCheckResult {
    /// Human-readable descriptions of any previously settled siblings whose verdict regressed.
    pub broken: Vec<String>,
    /// Function identity hashes computed from the candidate COFF for all `settled` addresses.
    pub trial_settled_ids: HashMap<u64, String>,
}

/// Demangles only the clashing `FUN_14...` symbols of `coff` (zero cost when no overload clash
/// exists).
pub fn demangle_fun_overloads(coff: &ObjectFile) -> HashMap<String, String> {
    let clashes = coff.conflicting_fun_overloads();
    if clashes.is_empty() {
        return HashMap::new();
    }
    let mut names: Vec<String> = clashes
        .into_iter()
        .flat_map(|(_, syms)| syms)
        .filter(|s| s.starts_with('?'))
        .collect();
    names.sort_unstable();
    names.dedup();
    if names.is_empty() {
        return HashMap::new();
    }
    crate::engines::msvc::demangle(&names).unwrap_or_default()
}

/// Compiles `source_path` once before any model call to populate `baseline_identities` and detect
/// pre-existing broken or missing settled siblings at zero LLM token cost.
/// Returns a non-empty list of diagnostics when the baseline fails to build or omits a settled symbol.
pub fn preflight_settled_baseline(
    unit: &recipe::UnitFile,
    source_path: &Path,
    settled: &[u64],
    baseline_identities: &mut HashMap<u64, String>,
) -> Result<Vec<String>, crate::Error> {
    if settled.is_empty() {
        return Ok(Vec::new());
    }
    if !source_path.exists() {
        return Ok(settled
            .iter()
            .map(|addr| format!("{addr:#x} baseline source file is missing"))
            .collect());
    }
    match compile_object(
        unit,
        source_path,
        &[],
        Some(&format!("{}__{}__baseline", unit.area, unit.stem)),
    )? {
        Err(err) => Ok(vec![format!(
            "baseline source does not compile: {}",
            super::compile::tail(&err, 10)
        )]),
        Ok(base_coff) => {
            let missing: Vec<String> = settled
                .iter()
                .filter_map(|&addr| {
                    let row = unit.row(addr)?;
                    base_coff
                        .function(row.address, &row.symbol)
                        .is_none()
                        .then(|| {
                            format!(
                                "{addr:#x} ({}) missing from compiled baseline (no-function)",
                                row.state.as_str()
                            )
                        })
                })
                .collect();
            if missing.is_empty() {
                let base_ids = function_identities(&base_coff, unit, settled)?;
                baseline_identities.extend(base_ids);
            }
            Ok(missing)
        }
    }
}

/// Ensures `baseline_identities` contains every address in `settled` (compiling `source_path`
/// once if needed), hashes `settled` in `coff`, and runs full emulation checks only on siblings
/// whose identity changed from baseline.
pub fn check_settled_siblings(
    coff: &ObjectFile,
    unit: &recipe::UnitFile,
    source_path: &Path,
    settled: &[u64],
    baseline_identities: &mut HashMap<u64, String>,
) -> Result<SiblingCheckResult, crate::Error> {
    check_settled_siblings_inner(coff, unit, source_path, settled, baseline_identities, None)
}

/// Like [`check_settled_siblings`], also forcing re-verification of any settled sibling whose
/// source section in `source_text` references `FUN_<target_address>` so newly defined callees
/// cannot leave an earlier caller bound to a mismatched overload.
pub fn check_settled_siblings_for_target(
    coff: &ObjectFile,
    unit: &recipe::UnitFile,
    source_path: &Path,
    settled: &[u64],
    baseline_identities: &mut HashMap<u64, String>,
    target_address: u64,
    source_text: &str,
) -> Result<SiblingCheckResult, crate::Error> {
    check_settled_siblings_inner(
        coff,
        unit,
        source_path,
        settled,
        baseline_identities,
        Some((target_address, source_text)),
    )
}

fn check_settled_siblings_inner(
    coff: &ObjectFile,
    unit: &recipe::UnitFile,
    source_path: &Path,
    settled: &[u64],
    baseline_identities: &mut HashMap<u64, String>,
    target_ref: Option<(u64, &str)>,
) -> Result<SiblingCheckResult, crate::Error> {
    if settled.is_empty() {
        return Ok(SiblingCheckResult::default());
    }
    let missing_baseline: Vec<u64> = settled
        .iter()
        .copied()
        .filter(|addr| !baseline_identities.contains_key(addr))
        .collect();
    if !missing_baseline.is_empty()
        && source_path.exists()
        && let Ok(Ok(base_coff)) = compile_object(
            unit,
            source_path,
            &[],
            Some(&format!("{}__{}__baseline", unit.area, unit.stem)),
        )
    {
        let base_ids = function_identities(&base_coff, unit, &missing_baseline)?;
        baseline_identities.extend(base_ids);
    }
    let trial_settled_ids = function_identities(coff, unit, settled)?;
    let referencing_siblings = target_ref
        .map(|(target, text)| siblings_referencing_target(text, target))
        .unwrap_or_default();
    let changed_settled: Vec<u64> = settled
        .iter()
        .copied()
        .filter(|other| {
            referencing_siblings.contains(other)
                || match (baseline_identities.get(other), trial_settled_ids.get(other)) {
                    (Some(before), Some(after)) => before != after,
                    _ => true,
                }
        })
        .collect();
    let mut broken = Vec::new();
    if !changed_settled.is_empty() {
        let settled_results = judge_coff(coff, unit, Some(&changed_settled), RUNS)?;
        for other in &changed_settled {
            let prev_state = unit.row(*other).map(|r| r.state.as_str()).unwrap_or("");
            let verdict = settled_results
                .get(other)
                .map(|r| r.verdict.as_str())
                .unwrap_or("");
            if !holds(prev_state, verdict) {
                broken.push(format!("{other:#x} was {prev_state}, now {verdict}"));
            }
        }
    }
    Ok(SiblingCheckResult {
        broken,
        trial_settled_ids,
    })
}

fn siblings_referencing_target(
    source_text: &str,
    target_address: u64,
) -> std::collections::HashSet<u64> {
    let needle = format!("FUN_{target_address:x}");
    let mut out = std::collections::HashSet::new();
    let mut current: Option<u64> = None;
    for line in source_text.lines() {
        if let Some(hex) = line.trim().strip_prefix("// ---- 0x")
            && let Ok(addr) = u64::from_str_radix(hex.trim(), 16)
        {
            current = Some(addr);
            continue;
        }
        if let Some(sec_addr) = current
            && sec_addr != target_address
            && line.contains(&needle)
        {
            out.insert(sec_addr);
        }
    }
    out
}
