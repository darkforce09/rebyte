//! Implements `waive inspect`: displays disassembly around unreached instructions of `review` functions.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::super::ledger::unit_key;
use super::row_compile_spec;
use crate::engines::binary::{disasm, orig_image::OrigImage};
use crate::systems::verify::{library_check, unit_check};
use rebyte_core::number_text::parse_hex;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Inspects unreached instructions of `review` (or `--only`) functions across `names`.
pub fn inspect_cmd(names: &[String], only: &[u64]) -> Result<i32, crate::Error> {
    let units: Vec<recipe::UnitFile> = if names.is_empty() {
        recipe::units(None)?
    } else {
        let mut seen_units: HashSet<(String, String)> = HashSet::new();
        let mut found = Vec::new();
        for name in names {
            for unit in recipe::find(name)? {
                if seen_units.insert((unit.area.clone(), unit.stem.clone())) {
                    found.push(unit);
                }
            }
        }
        found
    };
    let root = paths::root()?;
    let orig = OrigImage::load_cached(&paths::executable()?)?;
    let mut inspected = 0usize;
    for unit in units {
        let targets: Vec<&recipe::UnitFunction> = unit
            .rows
            .iter()
            .filter(|row| {
                !row.source.is_empty()
                    && if only.is_empty() {
                        row.state == recipe::FunctionState::Review
                    } else {
                        only.contains(&row.address)
                    }
            })
            .collect();
        if targets.is_empty() {
            continue;
        }
        let mut results: HashMap<u64, unit_check::FunctionCheck> = HashMap::new();
        let mut groups: BTreeMap<(String, String), Vec<u64>> = BTreeMap::new();
        for row in &targets {
            if row.source.starts_with(library_check::MSVC_SOURCE_PREFIX) {
                results.insert(row.address, library_check::verify_msvc_row(row)?);
            } else {
                groups
                    .entry((row.source.clone(), row.flags.clone()))
                    .or_default()
                    .push(row.address);
            }
        }
        for ((src_rel, flags_raw), addrs) in groups {
            let (src_path, flags, obj_name) = row_compile_spec(&root, &unit, &src_rel, &flags_raw);
            let judged = unit_check::judge_with_flags(
                &unit,
                &src_path,
                Some(&addrs),
                &[],
                &flags,
                obj_name.as_deref(),
                unit_check::RUNS,
            )?;
            results.extend(judged);
        }
        for row in targets {
            inspected += 1;
            let res = results.get(&row.address);
            let verdict = res.map_or("missing", |r| r.verdict.as_str());
            rebyte_core::job_context::emit_stdout(format!(
                "=== {} {:#x} ({} B) [state: {}, verdict: {}] ===",
                unit_key(&unit),
                row.address,
                row.bytes,
                row.state.as_str(),
                verdict
            ));
            let Some(res) = res else {
                continue;
            };
            if verdict == "equivalent" || verdict == "identical" {
                if let Some(signer) = &res.waived_by {
                    rebyte_core::job_context::emit_stdout(format!(
                        "  already equivalent via signed waiver by {signer}"
                    ));
                } else {
                    rebyte_core::job_context::emit_stdout(format!(
                        "  now {verdict} with full coverage! Settle with: rebyte verify {} --update",
                        unit.stem
                    ));
                }
                continue;
            }
            if let Some(rep) = &res.report {
                rebyte_core::job_context::emit_stdout(format!(
                    "  runs={} skipped={} coverage={:?} missed={} stopped={:?}",
                    rep.runs,
                    rep.skipped,
                    rep.coverage,
                    if rep.missed_total > 0 {
                        rep.missed_total
                    } else {
                        rep.missed.len()
                    },
                    rep.stopped
                ));
                if rep.missed.is_empty() {
                    rebyte_core::job_context::emit_stdout(
                        "  no missed instructions (low Ok run count; cannot waive)",
                    );
                    continue;
                }
                let missed_addrs: Vec<u64> =
                    rep.missed.iter().filter_map(|s| parse_hex(s)).collect();
                let diagnoses = disasm::classify_missed_with(
                    &orig,
                    row.address,
                    row.bytes as usize,
                    &missed_addrs,
                    &res.handed,
                )?;
                for diag in &diagnoses {
                    rebyte_core::job_context::emit_stdout(format!(
                        "  diagnosis: [{}] {}",
                        diag.category.label(),
                        diag.detail
                    ));
                }
                let snippet =
                    disasm::inspect_missed(&orig, row.address, row.bytes as usize, &missed_addrs)?;
                rebyte_core::job_context::emit_stdout(snippet);
                if diagnoses
                    .iter()
                    .any(|d| d.category == disasm::MissedCategory::PostRetTailBlock)
                {
                    rebyte_core::job_context::emit_stdout(format!(
                        "  hint: inspect tail block with: rebyte split {} --dry-run",
                        unit.stem
                    ));
                }
                let proved = |d: &disasm::MissedDiagnosis| {
                    d.category == disasm::MissedCategory::ConstantGuard
                };
                let conforming = |d: &disasm::MissedDiagnosis| {
                    proved(d) || d.category == disasm::MissedCategory::OwnFrameCompare
                };
                let below_limit = |d: &disasm::MissedDiagnosis| {
                    conforming(d) || d.category == disasm::MissedCategory::CountAtLimit
                };
                let kept = |d: &disasm::MissedDiagnosis| {
                    below_limit(d) || d.category == disasm::MissedCategory::KeptLocal
                };
                let listed_all = rep.missed_total <= rep.missed.len();
                if listed_all && !diagnoses.is_empty() && diagnoses.iter().all(proved) {
                    rebyte_core::job_context::emit_stdout(
                        "  every missed instruction cannot run (constant jumps)",
                    );
                } else if listed_all && !diagnoses.is_empty() && diagnoses.iter().all(conforming) {
                    rebyte_core::job_context::emit_stdout(
                        "  every missed instruction cannot run for a conforming caller (own-local compares)",
                    );
                } else if listed_all && !diagnoses.is_empty() && diagnoses.iter().all(below_limit) {
                    rebyte_core::job_context::emit_stdout(
                        "  every missed instruction cannot run below the largest count (array growth)",
                    );
                } else if listed_all && !diagnoses.is_empty() && diagnoses.iter().all(kept) {
                    rebyte_core::job_context::emit_stdout(
                        "  every missed instruction cannot run while calls write only into what they are handed (kept locals)",
                    );
                }
                // One reason has to cover every stretch, so each distinct one is named.
                let mut reasons: Vec<&str> = Vec::new();
                for reason in diagnoses
                    .iter()
                    .filter_map(|d| d.suggested_reason.as_deref())
                {
                    if !reasons.contains(&reason) {
                        reasons.push(reason);
                    }
                }
                let reason_hint = if reasons.is_empty() {
                    "<why unreachable>".to_string()
                } else {
                    reasons.join("; ")
                };
                rebyte_core::job_context::emit_stdout(format!(
                    "  sign if unreachable: rebyte waive sign {} {:#x} --reason \"{reason_hint}\"",
                    unit.stem, row.address
                ));
            }
        }
    }
    if inspected == 0 {
        rebyte_core::job_context::emit_stdout("no matching review functions found");
    }
    Ok(0)
}
