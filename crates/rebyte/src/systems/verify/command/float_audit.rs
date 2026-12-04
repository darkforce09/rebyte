//! Read-only bit-exact IEEE-754 & `/fp:precise` multiplayer float audit for SSE `equivalent` functions.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;

use super::run::VerifyOptions;
use super::settle::head;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data::function_metrics_map;
use crate::engines::msvc;
use crate::runtime::worker_pool::{WorkerOutcome, resilient_map};
use crate::systems::verify::{emulation_check, library_check, unit_check};
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Replaces `/fp:fast` (or `-fp:fast`, case-insensitively) with `/fp:precise` in `flags`,
/// appending `/fp:precise` if no `/fp:*` switch was already specified.
pub fn replace_fp_fast_with_precise(flags: &str) -> String {
    let mut out = Vec::new();
    let mut replaced_or_present = false;
    for tok in flags.split_whitespace() {
        let lower = tok.to_ascii_lowercase();
        if lower == "/fp:fast" || lower == "-fp:fast" {
            out.push("/fp:precise".to_string());
            replaced_or_present = true;
        } else if lower.starts_with("/fp:") || lower.starts_with("-fp:") {
            out.push(tok.to_string());
            replaced_or_present = true;
        } else {
            out.push(tok.to_string());
        }
    }
    if !replaced_or_present {
        out.push("/fp:precise".to_string());
    }
    out.join(" ")
}

/// One audited SSE/float `equivalent` function's strict-float verdict under `/fp:fast` and
/// optional `/fp:precise`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FloatAuditRow {
    pub unit: String,
    pub address: u64,
    pub bytes: u64,
    pub fast_verdict: String,
    pub fast_seed: u64,
    pub fast_detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub precise_verdict: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub precise_seed: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub precise_detail: Option<String>,
    pub classification: String,
}

/// Aggregated read-only audit report for `--float-audit` / `--fp-precise`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FloatAuditReport {
    pub audited: usize,
    pub fp_precise: bool,
    pub fast_agreed: usize,
    pub fast_differs: usize,
    pub fast_other: usize,
    pub precise_agreed: usize,
    pub precise_differs: usize,
    pub precise_other: usize,
    pub fp_fast_dependent_drifts: usize,
    pub precise_only_drifts: usize,
    pub both_differ: usize,
    pub rows: Vec<FloatAuditRow>,
}

impl FloatAuditReport {
    /// Formats a human-readable line-by-line report plus divergence-rate summary.
    pub fn format_text(&self) -> String {
        let mut lines = Vec::new();
        for row in &self.rows {
            if let Some(precise) = &row.precise_verdict {
                lines.push(format!(
                    "{:24} {:#x} {:>6} B  fast={:<11} precise={:<11} [{}] {}",
                    row.unit,
                    row.address,
                    row.bytes,
                    row.fast_verdict,
                    precise,
                    row.classification,
                    if !row.fast_detail.is_empty() {
                        row.fast_detail.as_str()
                    } else {
                        row.precise_detail.as_deref().unwrap_or("")
                    }
                ));
            } else {
                lines.push(format!(
                    "{:24} {:#x} {:>6} B  strict-float={:<11} [{}] {}",
                    row.unit,
                    row.address,
                    row.bytes,
                    row.fast_verdict,
                    row.classification,
                    row.fast_detail
                ));
            }
        }
        if self.fp_precise {
            let fast_rate = pct(self.fast_differs, self.audited);
            let precise_rate = pct(self.precise_differs, self.audited);
            lines.push(format!(
                "float-audit summary: {} SSE equivalent fn(s) | /fp:fast differs={} ({fast_rate:.1}%), /fp:precise differs={} ({precise_rate:.1}%) | fp:fast-dependent drifts={}, precise-only drifts={}, both-differ={}",
                self.audited,
                self.fast_differs,
                self.precise_differs,
                self.fp_fast_dependent_drifts,
                self.precise_only_drifts,
                self.both_differ,
            ));
        } else {
            let fast_rate = pct(self.fast_differs, self.audited);
            lines.push(format!(
                "float-audit summary: {} SSE equivalent fn(s) | agreed={}, differs={} ({fast_rate:.1}%), other={}",
                self.audited, self.fast_agreed, self.fast_differs, self.fast_other,
            ));
        }
        lines.join("\n")
    }

    /// Serializes the report as pretty-printed JSON.
    pub fn to_json(&self) -> Result<String, crate::Error> {
        serde_json::to_string_pretty(self).map_err(|err| crate::Error::Service(err.to_string()))
    }
}

fn pct(num: usize, den: usize) -> f64 {
    if den == 0 {
        0.0
    } else {
        (num as f64) * 100.0 / (den as f64)
    }
}

/// Executes a strictly read-only IEEE-754 float audit over SSE/float `equivalent` functions in
/// `units`. Never mutates `state.db` or any repository source file.
pub(super) fn run_on_units(
    units: &[recipe::UnitFile],
    options: &VerifyOptions,
) -> Result<i32, crate::Error> {
    let metrics = function_metrics_map()?;
    let selected: Vec<(recipe::UnitFile, Vec<u64>)> = units
        .iter()
        .filter_map(|unit| {
            let addrs: Vec<u64> = unit
                .rows
                .iter()
                .filter(|row| {
                    row.state == recipe::FunctionState::Equivalent
                        && !row.source.is_empty()
                        && !row.source.starts_with(library_check::MSVC_SOURCE_PREFIX)
                        && metrics.get(&row.address).is_some_and(|m| m.has_float_sse)
                })
                .map(|row| row.address)
                .collect();
            (!addrs.is_empty()).then(|| (unit.clone(), addrs))
        })
        .collect();

    if selected.is_empty() {
        let empty = FloatAuditReport {
            fp_precise: options.fp_precise,
            ..FloatAuditReport::default()
        };
        if options.json {
            rebyte_core::job_context::emit_stdout(empty.to_json()?);
        } else {
            rebyte_core::job_context::emit_stdout(
                "nothing to audit: no SSE/float `equivalent` functions matched",
            );
        }
        return Ok(0);
    }

    let root = Arc::new(paths::root()?);
    let orig = OrigImage::load_cached(&paths::executable()?)?;
    let export_db = Arc::new(rebyte_core::db_access::export_db_path_for(&root));
    let work: Arc<[(recipe::UnitFile, Vec<u64>)]> = Arc::from(selected);
    let seconds = options.seconds;
    let fp_precise = options.fp_precise;
    let jobs = options.jobs.max(1);

    let root_w = Arc::clone(&root);
    let orig_w = Arc::clone(&orig);
    let export_w = Arc::clone(&export_db);
    let outcomes = resilient_map(Arc::clone(&work), jobs, move |(unit, addrs)| {
        audit_unit(
            unit, addrs, &root_w, &orig_w, &export_w, seconds, fp_precise,
        )
    });

    let mut report = FloatAuditReport {
        fp_precise,
        ..FloatAuditReport::default()
    };
    for ((unit, _), outcome) in work.iter().zip(outcomes) {
        let rows = match outcome {
            WorkerOutcome::Ok(res) => res?,
            WorkerOutcome::Panicked => {
                report.fast_other += 1;
                report.rows.push(FloatAuditRow {
                    unit: unit.name.clone(),
                    address: 0,
                    bytes: 0,
                    fast_verdict: "panic".to_string(),
                    fast_seed: 0,
                    fast_detail: "float-audit worker panicked".to_string(),
                    precise_verdict: None,
                    precise_seed: None,
                    precise_detail: None,
                    classification: "other".to_string(),
                });
                continue;
            }
            WorkerOutcome::Cancelled => break,
        };
        for row in rows {
            report.audited += 1;
            match row.fast_verdict.as_str() {
                "equivalent" | "identical" => report.fast_agreed += 1,
                "differs" => report.fast_differs += 1,
                _ => report.fast_other += 1,
            }
            if let Some(pv) = row.precise_verdict.as_deref() {
                match pv {
                    "equivalent" | "identical" => report.precise_agreed += 1,
                    "differs" => report.precise_differs += 1,
                    _ => report.precise_other += 1,
                }
            }
            match row.classification.as_str() {
                "fp-fast-drift" => report.fp_fast_dependent_drifts += 1,
                "precise-only-drift" => report.precise_only_drifts += 1,
                "both-differ" => report.both_differ += 1,
                _ => {}
            }
            report.rows.push(row);
        }
    }

    if options.json {
        rebyte_core::job_context::emit_stdout(report.to_json()?);
    } else {
        rebyte_core::job_context::emit_stdout(report.format_text());
    }
    Ok(i32::from(
        report.fast_differs > 0 || report.precise_differs > 0,
    ))
}

#[allow(clippy::too_many_arguments)]
fn audit_unit(
    unit: &recipe::UnitFile,
    addrs: &[u64],
    root: &Path,
    orig: &Arc<OrigImage>,
    export_db: &Path,
    seconds_override: Option<u64>,
    fp_precise: bool,
) -> Result<Vec<FloatAuditRow>, crate::Error> {
    let mut groups: BTreeMap<(String, String), Vec<&recipe::UnitFunction>> = BTreeMap::new();
    for row in &unit.rows {
        if !addrs.contains(&row.address) {
            continue;
        }
        let flags = if row.flags.trim().is_empty() {
            msvc::toolset::FLAGS.to_string()
        } else {
            row.flags.trim().to_string()
        };
        groups
            .entry((row.source.clone(), flags))
            .or_default()
            .push(row);
    }

    let emu_options = emulation_check::Options {
        runs: unit_check::RUNS,
        min_runs: unit_check::RUNS,
        min_coverage: 1.0,
        seconds: seconds_override
            .map(|s| s.max(1))
            .unwrap_or(unit_check::SECONDS) as f64,
        strict_float: true,
    };

    let mut out = Vec::new();
    for ((src_rel, base_flags), rows) in groups {
        let src_path = paths::resolve_engine_path(root, &src_rel);
        let fast_name = format!("float_audit_fast__{}__{}", unit.area, unit.stem);
        let fast_map = eval_group_strict(
            unit,
            &src_path,
            &base_flags,
            &fast_name,
            &rows,
            orig,
            export_db,
            &emu_options,
        )?;
        let precise_map = if fp_precise {
            let precise_flags = replace_fp_fast_with_precise(&base_flags);
            let precise_name = format!("float_audit_precise__{}__{}", unit.area, unit.stem);
            Some(eval_group_strict(
                unit,
                &src_path,
                &precise_flags,
                &precise_name,
                &rows,
                orig,
                export_db,
                &emu_options,
            )?)
        } else {
            None
        };

        for row in rows {
            let (fast_verdict, fast_seed, fast_detail) = fast_map
                .get(&row.address)
                .cloned()
                .unwrap_or_else(|| ("missing".to_string(), 0, String::new()));
            let (precise_verdict, precise_seed, precise_detail) = match &precise_map {
                Some(map) => {
                    let (v, s, d) = map
                        .get(&row.address)
                        .cloned()
                        .unwrap_or_else(|| ("missing".to_string(), 0, String::new()));
                    (Some(v), Some(s), Some(d))
                }
                None => (None, None, None),
            };
            let classification = classify_audit_row(&fast_verdict, precise_verdict.as_deref());
            out.push(FloatAuditRow {
                unit: unit.name.clone(),
                address: row.address,
                bytes: row.bytes,
                fast_verdict,
                fast_seed,
                fast_detail,
                precise_verdict,
                precise_seed,
                precise_detail,
                classification: classification.to_string(),
            });
        }
    }
    Ok(out)
}

/// Classifies a strict-float audit pair into a stable summary bucket.
pub(super) fn classify_audit_row(fast: &str, precise: Option<&str>) -> &'static str {
    let fast_ok = matches!(fast, "equivalent" | "identical");
    let fast_diff = fast == "differs";
    match precise {
        None => {
            if fast_ok {
                "pass"
            } else if fast_diff {
                "differs"
            } else {
                "other"
            }
        }
        Some(p) => {
            let p_ok = matches!(p, "equivalent" | "identical");
            let p_diff = p == "differs";
            if fast_ok && p_ok {
                "pass"
            } else if fast_diff && p_ok {
                "fp-fast-drift"
            } else if fast_ok && p_diff {
                "precise-only-drift"
            } else if fast_diff && p_diff {
                "both-differ"
            } else {
                "other"
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn eval_group_strict(
    unit: &recipe::UnitFile,
    src_path: &Path,
    flags: &str,
    obj_name: &str,
    rows: &[&recipe::UnitFunction],
    orig: &Arc<OrigImage>,
    export_db: &Path,
    options: &emulation_check::Options,
) -> Result<HashMap<u64, (String, u64, String)>, crate::Error> {
    let coff =
        match unit_check::compile_object_with_flags(unit, src_path, &[], flags, Some(obj_name))? {
            Ok(coff) => coff,
            Err(err_text) => {
                let summary = head(err_text.lines().next().unwrap_or("compile failed"), 140);
                return Ok(rows
                    .iter()
                    .map(|r| (r.address, ("no-build".to_string(), 0, summary.clone())))
                    .collect());
            }
        };
    let target_slots: Vec<usize> = rows
        .iter()
        .filter_map(|r| coff.function(r.address, &r.symbol).map(|(sym, _)| sym))
        .collect();
    let undecorated = unit_check::demangle_coff(&coff, &target_slots)?;
    let empty_syms = HashMap::new();
    let mut results = HashMap::with_capacity(rows.len());
    for row in rows {
        let report = emulation_check::check(
            &coff,
            orig,
            &emulation_check::Target {
                address: row.address,
                size: unit_check::checked_size(orig, row),
                decorated: &row.symbol,
                symbols: &empty_syms,
                undecorated: &undecorated,
                export: export_db,
                // Diagnostic audit never reads or writes `cache.db::verdicts` or `state.db`.
                cache: None,
                options,
                progress: None,
            },
        )?;
        let detail = if report.verdict == "differs" {
            head(&report.detail.join("; "), 160)
        } else {
            format!(
                "{} runs, coverage {:.3} ({})",
                report.runs, report.coverage, report.stopped
            )
        };
        results.insert(row.address, (report.verdict, report.seed, detail));
    }
    Ok(results)
}
