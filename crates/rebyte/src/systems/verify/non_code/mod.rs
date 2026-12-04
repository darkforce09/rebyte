//! Non-code COFF verification: vtables, globals/`.rdata`, and `.pdata`/`.xdata` unwind checks.

pub mod globals;
pub mod unwind;
pub mod vtables;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::msvc;
use crate::runtime::worker_pool::{WorkerOutcome, resilient_map};
use crate::systems::verify::{library_check, unit_check};
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Severity of a non-code verification finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FindingSeverity {
    /// Hard mismatch causing `rebyte verify --non-code` to return exit code `1`.
    Error,
    /// Advisory discrepancy reported for visibility without failing verification.
    Warning,
}

/// Non-code COFF artifact category inspected against `OrigImage` and `analysis.db`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NonCodeCategory {
    Vtable,
    Globals,
    Unwind,
}

/// One diagnostic finding produced during non-code verification.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NonCodeFinding {
    pub unit: String,
    pub category: NonCodeCategory,
    pub severity: FindingSeverity,
    pub symbol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<u64>,
    pub detail: String,
}

/// Per-category tally of inspected non-code items.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CategoryCounts {
    pub checked: usize,
    pub matched: usize,
    pub mismatches: usize,
    pub warnings: usize,
}

impl CategoryCounts {
    fn merge(&mut self, other: Self) {
        self.checked += other.checked;
        self.matched += other.matched;
        self.mismatches += other.mismatches;
        self.warnings += other.warnings;
    }
}

/// Structured summary returned by non-code COFF verification across one or more units.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NonCodeReport {
    pub units_checked: usize,
    pub build_failures: usize,
    pub vtables: CategoryCounts,
    pub globals: CategoryCounts,
    pub unwind: CategoryCounts,
    pub findings: Vec<NonCodeFinding>,
}

impl NonCodeReport {
    /// Returns `true` when any build failure or error-severity mismatch was detected.
    pub fn has_mismatches(&self) -> bool {
        self.build_failures > 0
            || self.vtables.mismatches > 0
            || self.globals.mismatches > 0
            || self.unwind.mismatches > 0
    }

    /// Exit code matching `rebyte verify`: `0` on pass, `1` on mismatch.
    pub fn exit_code(&self) -> i32 {
        i32::from(self.has_mismatches())
    }

    /// Formats a concise human-readable text report.
    pub fn format_text(&self) -> String {
        let mut lines = Vec::new();
        for finding in &self.findings {
            let sev = match finding.severity {
                FindingSeverity::Error => "MISMATCH",
                FindingSeverity::Warning => "WARN",
            };
            let cat = match finding.category {
                NonCodeCategory::Vtable => "vtable",
                NonCodeCategory::Globals => "globals",
                NonCodeCategory::Unwind => "unwind",
            };
            let addr = finding
                .address
                .map(|a| format!(" {a:#x}"))
                .unwrap_or_default();
            lines.push(format!(
                "[{sev}] {:24} {cat:7}{addr}  {}",
                finding.unit, finding.detail
            ));
        }
        lines.push(format!(
            "non-code summary: {} unit(s), {} build failure(s) | vtables {}/{} ({} mismatch) | globals/rdata {}/{} ({} mismatch) | unwind {}/{} ({} mismatch, {} warn)",
            self.units_checked,
            self.build_failures,
            self.vtables.matched,
            self.vtables.checked,
            self.vtables.mismatches,
            self.globals.matched,
            self.globals.checked,
            self.globals.mismatches,
            self.unwind.matched,
            self.unwind.checked,
            self.unwind.mismatches,
            self.unwind.warnings,
        ));
        lines.join("\n")
    }

    /// Serializes this report as pretty-printed JSON.
    pub fn to_json(&self) -> Result<String, crate::Error> {
        serde_json::to_string_pretty(self).map_err(|err| crate::Error::Service(err.to_string()))
    }

    fn merge(&mut self, other: Self) {
        self.units_checked += other.units_checked;
        self.build_failures += other.build_failures;
        self.vtables.merge(other.vtables);
        self.globals.merge(other.globals);
        self.unwind.merge(other.unwind);
        self.findings.extend(other.findings);
    }
}

/// Configuration for running non-code verification.
#[derive(Debug, Clone, Default)]
pub struct NonCodeOptions {
    /// Parallel worker count.
    pub jobs: usize,
    /// Emit machine-readable JSON instead of human-readable text.
    pub json: bool,
}

/// Inspects one already-compiled COFF object for vtable, global/`.rdata`, and `.pdata`/`.xdata`
/// consistency against `orig` and `export_db`.
pub fn inspect_object(
    unit_name: &str,
    coff: &ObjectFile,
    orig: &OrigImage,
    export_db: &Path,
    verified_functions: &[(u64, String)],
    undecorated: &HashMap<String, String>,
) -> Result<NonCodeReport, crate::Error> {
    let (vt_counts, vt_findings) =
        vtables::check_vtables(unit_name, coff, orig, export_db, undecorated)?;
    let (gl_counts, gl_findings) = globals::check_globals_and_rdata(unit_name, coff, orig);
    let (uw_counts, uw_findings) =
        unwind::check_unwind_metadata(unit_name, coff, orig, verified_functions);

    let mut findings =
        Vec::with_capacity(vt_findings.len() + gl_findings.len() + uw_findings.len());
    findings.extend(vt_findings);
    findings.extend(gl_findings);
    findings.extend(uw_findings);

    Ok(NonCodeReport {
        units_checked: 1,
        build_failures: 0,
        vtables: vt_counts,
        globals: gl_counts,
        unwind: uw_counts,
        findings,
    })
}

/// Resolves named areas/classes (or all units with source) and runs non-code COFF verification.
pub fn run(names: &[String], options: &NonCodeOptions) -> Result<i32, crate::Error> {
    let units: Vec<recipe::UnitFile> = if names.is_empty() {
        recipe::units(None)?
    } else {
        let mut seen = HashSet::new();
        let mut found = Vec::new();
        for name in names {
            for unit in recipe::find(name)? {
                if seen.insert((unit.area.clone(), unit.stem.clone())) {
                    found.push(unit);
                }
            }
        }
        found
    };
    let with_source: Vec<recipe::UnitFile> = units
        .into_iter()
        .filter(|unit| unit.rows.iter().any(|row| !row.source.is_empty()))
        .collect();
    run_on_units(&with_source, options)
}

/// Runs non-code verification across pre-selected units, printing the structured summary and
/// returning exit code `0` on pass or `1` on any mismatch.
pub fn run_on_units(
    units: &[recipe::UnitFile],
    options: &NonCodeOptions,
) -> Result<i32, crate::Error> {
    if units.is_empty() {
        let report = NonCodeReport::default();
        emit_report(&report, options.json)?;
        return Ok(0);
    }
    let root = paths::root()?;
    let orig = OrigImage::load_cached(&paths::executable()?)?;
    let export_db = Arc::new(rebyte_core::db_access::export_db_path_for(&root));
    let units_arc: Arc<[recipe::UnitFile]> = Arc::from(units.to_vec());
    let root_arc = Arc::new(root);
    let jobs = options.jobs.max(1);

    let orig_for_workers = Arc::clone(&orig);
    let export_for_workers = Arc::clone(&export_db);
    let root_for_workers = Arc::clone(&root_arc);
    let outcomes = resilient_map(Arc::clone(&units_arc), jobs, move |unit| {
        inspect_unit(
            unit,
            &root_for_workers,
            &orig_for_workers,
            &export_for_workers,
        )
    });

    let mut combined = NonCodeReport::default();
    for (unit, outcome) in units_arc.iter().zip(outcomes) {
        match outcome {
            WorkerOutcome::Ok(Ok(part)) => combined.merge(part),
            WorkerOutcome::Ok(Err(err)) => return Err(err),
            WorkerOutcome::Panicked => {
                combined.build_failures += 1;
                combined.findings.push(NonCodeFinding {
                    unit: unit.name.clone(),
                    category: NonCodeCategory::Unwind,
                    severity: FindingSeverity::Error,
                    symbol: String::new(),
                    address: None,
                    detail: "non-code worker panicked before completing verification".to_string(),
                });
            }
            WorkerOutcome::Cancelled => break,
        }
    }
    emit_report(&combined, options.json)?;
    Ok(combined.exit_code())
}

fn emit_report(report: &NonCodeReport, json: bool) -> Result<(), crate::Error> {
    if json {
        rebyte_core::job_context::emit_stdout(report.to_json()?);
    } else {
        rebyte_core::job_context::emit_stdout(report.format_text());
    }
    Ok(())
}

fn inspect_unit(
    unit: &recipe::UnitFile,
    root: &Path,
    orig: &OrigImage,
    export_db: &Path,
) -> Result<NonCodeReport, crate::Error> {
    let mut groups: BTreeMap<(String, String), Vec<(u64, String)>> = BTreeMap::new();
    for row in &unit.rows {
        if row.source.is_empty() || row.source.starts_with(library_check::MSVC_SOURCE_PREFIX) {
            continue;
        }
        let verified = matches!(
            row.state,
            recipe::FunctionState::Identical
                | recipe::FunctionState::Equivalent
                | recipe::FunctionState::Library
        );
        let flags = if row.flags.trim().is_empty() {
            msvc::toolset::FLAGS.to_string()
        } else {
            row.flags.trim().to_string()
        };
        let entry = groups.entry((row.source.clone(), flags)).or_default();
        if verified {
            entry.push((row.address, row.symbol.clone()));
        }
    }

    if groups.is_empty() {
        return Ok(NonCodeReport::default());
    }

    let mut report = NonCodeReport {
        units_checked: 1,
        ..NonCodeReport::default()
    };
    for ((src_rel, flags), verified_fns) in groups {
        let src_path = paths::resolve_engine_path(root, &src_rel);
        if !src_path.is_file() {
            continue;
        }
        let obj_name = format!("noncode__{}__{}", unit.area, unit.stem);
        let coff = match unit_check::compile_object_with_flags(
            unit,
            &src_path,
            &[],
            &flags,
            Some(&obj_name),
        )? {
            Ok(coff) => coff,
            Err(err_text) => {
                report.build_failures += 1;
                report.findings.push(NonCodeFinding {
                    unit: unit.name.clone(),
                    category: NonCodeCategory::Unwind,
                    severity: FindingSeverity::Error,
                    symbol: src_rel,
                    address: None,
                    detail: format!(
                        "compile failed: {}",
                        err_text.lines().next().unwrap_or("unknown error")
                    ),
                });
                continue;
            }
        };
        let undecorated = unit_check::demangle_coff(&coff, &[])?;
        let part = inspect_object(
            &unit.name,
            &coff,
            orig,
            export_db,
            &verified_fns,
            &undecorated,
        )?;
        report.vtables.merge(part.vtables);
        report.globals.merge(part.globals);
        report.unwind.merge(part.unwind);
        report.findings.extend(part.findings);
    }
    Ok(report)
}
