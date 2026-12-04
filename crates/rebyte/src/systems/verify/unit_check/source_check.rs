//! Compiles a unit source file and checks its functions in one entry point.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::FunctionCheck;
use super::compile::compile_object_with_flags;
use super::object_check::judge_coff_with_seconds;
use crate::engines::llm::model_reply::hole_placeholder_refusal;
use rebyte_core::units as recipe;

/// Compiles `source` with explicit `flags` and an optional wall-clock time budget override in
/// seconds, returning verdicts for `addresses` (or all rows placed in the unit's default `.cpp`).
#[allow(clippy::too_many_arguments)]
pub fn judge_with_flags_and_seconds(
    unit: &recipe::UnitFile,
    source: &Path,
    addresses: Option<&[u64]>,
    includes: &[PathBuf],
    flags: &str,
    name: Option<&str>,
    runs: u64,
    seconds: Option<u64>,
) -> Result<HashMap<u64, FunctionCheck>, crate::Error> {
    let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let rows: Vec<&recipe::UnitFunction> = unit
        .rows
        .iter()
        .filter(|row| match addresses {
            Some(wanted) => wanted.contains(&row.address),
            None => row.source == relative,
        })
        .collect();
    if let Ok(src_text) = std::fs::read_to_string(source) {
        let hole_refusal = hole_placeholder_refusal(&src_text);
        if !hole_refusal.is_empty() {
            return Ok(rows
                .iter()
                .map(|row| {
                    (
                        row.address,
                        FunctionCheck {
                            verdict: "refused-hole-placeholder".to_string(),
                            text: Some(hole_refusal.clone()),
                            ..FunctionCheck::default()
                        },
                    )
                })
                .collect());
        }
    }
    let coff = match compile_object_with_flags(unit, source, includes, flags, name)? {
        Ok(coff) => coff,
        Err(text) => {
            return Ok(rows
                .iter()
                .map(|row| {
                    (
                        row.address,
                        FunctionCheck {
                            verdict: "no-build".to_string(),
                            text: Some(text.clone()),
                            ..FunctionCheck::default()
                        },
                    )
                })
                .collect());
        }
    };
    judge_coff_with_seconds(&coff, unit, addresses, runs, seconds)
}

/// Compiles `source` with explicit `flags` and returns verdicts for `addresses` (or all rows
/// placed in the unit's default `.cpp`).
#[allow(clippy::too_many_arguments)]
pub fn judge_with_flags(
    unit: &recipe::UnitFile,
    source: &Path,
    addresses: Option<&[u64]>,
    includes: &[PathBuf],
    flags: &str,
    name: Option<&str>,
    runs: u64,
) -> Result<HashMap<u64, FunctionCheck>, crate::Error> {
    judge_with_flags_and_seconds(unit, source, addresses, includes, flags, name, runs, None)
}

/// Compiles `source` with default flags and an optional wall-clock time budget override in
/// seconds, returning verdicts for `addresses` (or all rows placed in the unit's default `.cpp`).
pub fn judge_with_seconds(
    unit: &recipe::UnitFile,
    source: &Path,
    addresses: Option<&[u64]>,
    includes: &[PathBuf],
    name: Option<&str>,
    runs: u64,
    seconds: Option<u64>,
) -> Result<HashMap<u64, FunctionCheck>, crate::Error> {
    judge_with_flags_and_seconds(
        unit,
        source,
        addresses,
        includes,
        crate::engines::msvc::toolset::FLAGS,
        name,
        runs,
        seconds,
    )
}

/// Compiles `source` with default flags and returns verdicts for `addresses` (or all rows
/// placed in the unit's default `.cpp`).
pub fn judge(
    unit: &recipe::UnitFile,
    source: &Path,
    addresses: Option<&[u64]>,
    includes: &[PathBuf],
    name: Option<&str>,
    runs: u64,
) -> Result<HashMap<u64, FunctionCheck>, crate::Error> {
    judge_with_seconds(unit, source, addresses, includes, name, runs, None)
}
