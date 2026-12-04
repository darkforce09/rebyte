//! Per-unit verification: checks default, custom, and MSVC-archive rows and formats result lines.

use std::collections::{BTreeMap, HashMap};

use super::custom_sources::{CustomCoffCache, custom_obj_name};
use super::settle::{Settle, head, option_number, settle_with_accept};
use crate::systems::verify::library_check;
use crate::systems::verify::unit_check;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// One checked function: where it is, what was recorded, and what the check found.
#[derive(Debug, Clone)]
pub struct Line {
    pub unit: String,
    pub address: u64,
    pub bytes: u64,
    pub state: String,
    pub verdict: String,
    /// The evidence, led by `BROKEN: ` when the verdict does not hold the state.
    pub detail: String,
    pub holds: bool,
    /// The emulator stopped on its time budget.
    pub timed_out: bool,
    pub settles: Settle,
}

/// Returns `true` when running out of time is what breaks at least one function of the unit,
/// qualifying the unit for one retry at a larger time budget.
pub fn broken_by_time(lines: &[Line]) -> bool {
    lines.iter().any(|line| line.timed_out && !line.holds)
}

/// Re-checks one unit: every function with source must still earn its state. `reopen` names
/// accepted functions `--update` may reopen.
pub fn check_loaded_unit(
    unit: &recipe::UnitFile,
    reopen: &[u64],
) -> Result<Vec<Line>, crate::Error> {
    check_loaded_unit_with(unit, reopen, &[], None, None)
}

/// Re-checks an already-loaded unit, reusing `precompiled` objects for shared custom sources
/// and applying an optional per-function emulator time budget `seconds`.
pub(super) fn check_loaded_unit_with(
    unit: &recipe::UnitFile,
    reopen: &[u64],
    accept: &[u64],
    precompiled: Option<&CustomCoffCache>,
    seconds: Option<u64>,
) -> Result<Vec<Line>, crate::Error> {
    let rows: Vec<&recipe::UnitFunction> = unit
        .rows
        .iter()
        .filter(|row| !row.source.is_empty() || accept.contains(&row.address))
        .collect();
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let default_source = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let mut results: HashMap<u64, unit_check::FunctionCheck> = HashMap::new();
    let mut default_addrs: Vec<u64> = Vec::new();
    let mut custom_groups: BTreeMap<(String, String), Vec<u64>> = BTreeMap::new();

    for row in &rows {
        if row.source.is_empty() {
            default_addrs.push(row.address);
        } else if row.source.starts_with(library_check::MSVC_SOURCE_PREFIX) {
            results.insert(
                row.address,
                library_check::verify_msvc_row_with_seconds(row, seconds)?,
            );
        } else if row.source == default_source && row.flags.is_empty() {
            default_addrs.push(row.address);
        } else {
            custom_groups
                .entry((row.source.clone(), row.flags.clone()))
                .or_default()
                .push(row.address);
        }
    }

    if !default_addrs.is_empty() || !custom_groups.is_empty() {
        let root = paths::root()?;
        if !default_addrs.is_empty() {
            let judged = unit_check::judge_with_seconds(
                unit,
                &unit.source_path(&root),
                Some(&default_addrs),
                &[],
                None,
                unit_check::RUNS,
                seconds,
            )?;
            results.extend(judged);
        }
        for ((src_rel, flags_str), addrs) in custom_groups {
            let key = (unit.area.clone(), src_rel.clone(), flags_str.clone());
            if let Some(cached) = precompiled.and_then(|map| map.get(&key)) {
                match cached {
                    Ok(coff) => {
                        let judged = unit_check::judge_coff_with_seconds(
                            coff,
                            unit,
                            Some(&addrs),
                            unit_check::RUNS,
                            seconds,
                        )?;
                        results.extend(judged);
                    }
                    Err(text) => {
                        for addr in addrs {
                            results.insert(
                                addr,
                                unit_check::FunctionCheck {
                                    verdict: "no-build".to_string(),
                                    text: Some(text.clone()),
                                    ..unit_check::FunctionCheck::default()
                                },
                            );
                        }
                    }
                }
                continue;
            }
            let src_path = paths::resolve_engine_path(&root, &src_rel);
            let flags = if flags_str.trim().is_empty() {
                crate::engines::msvc::toolset::FLAGS
            } else {
                flags_str.trim()
            };
            let obj_name = custom_obj_name(&unit.area, &src_rel, flags, Some(&unit.stem));
            let judged = unit_check::judge_with_flags_and_seconds(
                unit,
                &src_path,
                Some(&addrs),
                &[],
                flags,
                Some(&obj_name),
                unit_check::RUNS,
                seconds,
            )?;
            results.extend(judged);
        }
    }
    let mut lines = Vec::new();
    for row in rows {
        let result = results.get(&row.address).ok_or_else(|| {
            crate::Error::Service(format!(
                "the judge returned no verdict for {:#x} in {}",
                row.address, unit.name
            ))
        })?;
        let mut detail = format!(
            "identical {}/{}",
            option_number(result.same),
            option_number(result.bytes)
        );
        if let Some(report) = &result.report {
            detail += &format!(", {} runs, coverage {:?}", report.runs, report.coverage);
            if let Some(signer) = &result.waived_by {
                detail += &format!(" (waived {} by {signer})", result.waived_count);
            } else if result.unsigned_waiver {
                detail += " (unsigned waiver: sign with `rebyte waive sign`)";
            } else if result.verdict == "not-covered" && !report.missed.is_empty() {
                let total = if report.missed_total > 0 {
                    report.missed_total
                } else {
                    report.missed.len()
                };
                let preview = report
                    .missed
                    .iter()
                    .take(4)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ");
                let suffix = if total > 4 { ", ..." } else { "" };
                detail += &format!(", missed {total} ({preview}{suffix})");
            }
            if result.timed_out() {
                detail += &format!(
                    ", stopped on time budget after {} of {} seeds",
                    report.runs + report.skipped,
                    unit_check::RUNS
                );
            }
            if result.verdict == "differs" {
                detail += &format!(": {}", head(&report.detail.join("; "), 160));
            }
        }
        let accept_named = accept.contains(&row.address);
        let holds = if accept_named && matches!(row.state.as_str(), "open" | "parked") {
            matches!(
                result.verdict.as_str(),
                "identical" | "equivalent" | "not-covered"
            ) && !result.timed_out()
        } else {
            unit_check::holds(row.state.as_str(), &result.verdict)
        };
        lines.push(Line {
            unit: unit.name.clone(),
            address: row.address,
            bytes: row.bytes,
            state: row.state.as_str().to_string(),
            verdict: result.verdict.clone(),
            detail: if holds {
                detail
            } else {
                format!("BROKEN: {detail}")
            },
            holds,
            timed_out: result.timed_out(),
            settles: settle_with_accept(
                row.state.as_str(),
                &result.verdict,
                result.timed_out(),
                reopen.contains(&row.address),
                accept_named,
            ),
        });
    }
    Ok(lines)
}
