//! Top-level `verify` command loop: batch precompilation, parallel checking, timeout retry, and updates.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use super::changed_units::{changed_repo_paths, filter_changed_units};
use super::check_unit::{broken_by_time, check_loaded_unit_with};
use super::custom_sources::precompile_custom_sources;
use super::reopen::{Updated, update_unit};
use crate::engines::msvc;
use crate::runtime::worker_pool::{WorkerOutcome, resilient_map};
use crate::systems::verify::unit_check;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Multiplier applied to the default check time budget when a timeout is all that breaks a unit.
pub const RETRY_FACTOR: u64 = 4;

/// Configuration for running unit verification.
#[derive(Debug, Clone, Default)]
pub struct VerifyOptions {
    /// Units checked at the same time.
    pub jobs: usize,
    /// Seconds one emulator check may take; `None` keeps `unit_check::SECONDS`.
    pub seconds: Option<u64>,
    /// Write what the verdicts earn for `review` functions.
    pub update: bool,
    /// Accepted functions `--update` opens again when they differ.
    pub reopen: Vec<u64>,
    /// Open or parked functions in the unit's `.cpp` source to check (and promote with `--update`).
    pub accept: Vec<u64>,
    /// Re-check only units that uncommitted or unmerged git changes can affect.
    pub changed: bool,
    /// Verify non-code COFF artifacts (vtables, globals/`.rdata`, `.pdata`/`.xdata` unwind metadata).
    pub non_code: bool,
    /// Audit SSE/float `equivalent` functions under bit-exact IEEE-754 comparison (read-only).
    pub float_audit: bool,
    /// With `--float-audit`: also recompile with `/fp:precise` and compare divergence rates against `/fp:fast`.
    pub fp_precise: bool,
    /// Emit machine-readable JSON output for diagnostic modes (`--non-code`, `--float-audit`).
    pub json: bool,
}

/// Runs verification over the named areas/classes (default: every unit with source), printing
/// one line per function plus a summary and returning exit code `1` iff anything is broken.
pub fn run(names: &[String], options: &VerifyOptions) -> Result<i32, crate::Error> {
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
    let mut with_source: Vec<recipe::UnitFile> = units
        .into_iter()
        .filter(|unit| {
            unit.rows
                .iter()
                .any(|row| !row.source.is_empty() || options.accept.contains(&row.address))
        })
        .collect();
    if options.changed {
        let root = paths::root()?;
        let changed = changed_repo_paths(&root)?;
        with_source = filter_changed_units(with_source, &changed, &root);
        if with_source.is_empty() {
            if options.non_code {
                return crate::systems::verify::non_code::run_on_units(
                    &[],
                    &crate::systems::verify::non_code::NonCodeOptions {
                        jobs: options.jobs,
                        json: options.json,
                    },
                );
            }
            if options.float_audit {
                return super::float_audit::run_on_units(&[], options);
            }
            rebyte_core::job_context::emit_stdout(
                "nothing to verify: no units affected by changes",
            );
            return Ok(0);
        }
    }
    if options.non_code {
        return crate::systems::verify::non_code::run_on_units(
            &with_source,
            &crate::systems::verify::non_code::NonCodeOptions {
                jobs: options.jobs,
                json: options.json,
            },
        );
    }
    if options.float_audit {
        return super::float_audit::run_on_units(&with_source, options);
    }
    if with_source.is_empty() {
        rebyte_core::job_context::emit_stdout("nothing to verify: no function has source yet");
        return Ok(0);
    }
    if with_source.len() > 1 {
        let root = paths::root()?;
        let engine_include = paths::engine_include_dir(&root);
        let mut seen = HashSet::new();
        let mut by_area: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for unit in &with_source {
            let default_rel = format!("src/{}/{}.cpp", unit.area, unit.stem);
            let has_default = unit.rows.iter().any(|r| {
                (r.source == default_rel && r.flags.is_empty())
                    || (r.source.is_empty() && options.accept.contains(&r.address))
            });
            if has_default {
                let path = unit.source_path(&root);
                if path.is_file() && seen.insert(path.clone()) {
                    by_area.entry(unit.area.clone()).or_default().push(path);
                }
            }
        }
        for (area, sources) in by_area {
            if sources.len() > 1 {
                let mut include_dirs = Vec::with_capacity(2);
                let area_include = engine_include.join(&area);
                if area_include.is_dir() {
                    include_dirs.push(area_include);
                }
                include_dirs.push(engine_include.clone());
                let _ = msvc::compile_batch_cached(
                    &sources,
                    &include_dirs,
                    msvc::toolset::FLAGS,
                    options.jobs.max(8),
                )?;
            }
        }
    }
    let precompiled = Arc::new(precompile_custom_sources(&with_source, options.jobs)?);
    let with_source: Arc<[recipe::UnitFile]> = Arc::from(with_source);
    let reopen: Arc<[u64]> = Arc::from(options.reopen.as_slice());
    let accept: Arc<[u64]> = Arc::from(options.accept.as_slice());
    let pass1_seconds = options.seconds;
    let pass1_precompiled = Arc::clone(&precompiled);
    let pass1_reopen = Arc::clone(&reopen);
    let pass1_accept = Arc::clone(&accept);
    let mut outcomes = resilient_map(Arc::clone(&with_source), options.jobs, move |unit| {
        check_loaded_unit_with(
            unit,
            &pass1_reopen,
            &pass1_accept,
            Some(pass1_precompiled.as_ref()),
            pass1_seconds,
        )
    });
    if options.seconds.is_none() && !rebyte_core::job_context::is_stop_requested() {
        let slow: Vec<usize> = outcomes
            .iter()
            .enumerate()
            .filter(|(_, outcome)| {
                matches!(outcome, WorkerOutcome::Ok(Ok(lines)) if broken_by_time(lines))
            })
            .map(|(index, _)| index)
            .collect();
        if !slow.is_empty() {
            let retry_jobs: Arc<[usize]> = Arc::from(slow.as_slice());
            let retry_units = Arc::clone(&with_source);
            let retry_precompiled = Arc::clone(&precompiled);
            let retry_reopen = Arc::clone(&reopen);
            let retry_accept = Arc::clone(&accept);
            let retry_seconds = Some(unit_check::SECONDS * RETRY_FACTOR);
            let retried = resilient_map(retry_jobs, options.jobs.min(2), move |&index| {
                check_loaded_unit_with(
                    &retry_units[index],
                    &retry_reopen,
                    &retry_accept,
                    Some(retry_precompiled.as_ref()),
                    retry_seconds,
                )
            });
            for (slot, outcome) in slow.into_iter().zip(retried) {
                outcomes[slot] = outcome;
            }
        }
    }
    let mut broken = 0usize;
    let mut checked = 0usize;
    let mut updated = Updated::default();
    let stale_addrs: HashSet<u64> = if options.update {
        rebyte_core::db_access::log_cache::stale_functions(&paths::root()?)?
            .into_iter()
            .map(|s| s.address)
            .collect()
    } else {
        HashSet::new()
    };
    for (unit, outcome) in with_source.iter().zip(outcomes) {
        let outcome = match outcome {
            WorkerOutcome::Ok(res) => res,
            WorkerOutcome::Panicked => {
                rebyte_core::job_context::emit_stdout(format!(
                    "{}/{}: worker died twice, unverified",
                    unit.area, unit.stem
                ));
                broken += 1;
                continue;
            }
            WorkerOutcome::Cancelled => continue,
        };
        let lines = outcome?;
        for line in &lines {
            checked += 1;
            broken += usize::from(!line.holds);
            rebyte_core::job_context::emit_stdout(format!(
                "{:24} {:#x} {:>6} B  {:11} -> {:12} {}",
                line.unit, line.address, line.bytes, line.state, line.verdict, line.detail
            ));
        }
        if options.update {
            let done = update_unit(&unit.area, &unit.stem, &lines, &stale_addrs)?;
            updated.accepted += done.accepted;
            updated.reopened += done.reopened;
            updated.refreshed += done.refreshed;
            // A reopened function has no source any more: nothing of it is left to be broken.
            broken -= done.reopened;
        }
    }
    if options.update {
        if updated.accepted > 0 || updated.reopened > 0 || updated.refreshed > 0 {
            rebyte_core::db_access::record_dirty_units(&paths::root()?)?;
        }
        if updated.refreshed > 0 {
            rebyte_core::job_context::emit_stdout(format!(
                "updated: {} review -> accepted, {} differing -> open, {} stale review refreshed",
                updated.accepted, updated.reopened, updated.refreshed
            ));
        } else {
            rebyte_core::job_context::emit_stdout(format!(
                "updated: {} review -> accepted, {} differing -> open",
                updated.accepted, updated.reopened
            ));
        }
    }
    rebyte_core::job_context::emit_stdout(format!("{checked} functions checked, {broken} broken"));
    Ok(i32::from(broken > 0))
}
