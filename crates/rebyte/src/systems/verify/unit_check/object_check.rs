//! Evaluates compiled functions in a COFF object via byte comparison, parallel emulation, and waivers.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use super::function_identity::demangle_coff;
use super::{FunctionCheck, SECONDS};
use crate::engines::binary::byte_compare as compare;
use crate::engines::binary::constant_guard::HandedObjects;
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::verify::waiver::ledger as waiver;
use crate::systems::verify::{emulation_check, library_check};
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Checks `addresses` (or every row pointing to the unit's default `.cpp`) from an
/// already-compiled COFF object using the default check time budget.
pub fn judge_coff(
    coff: &ObjectFile,
    unit: &recipe::UnitFile,
    addresses: Option<&[u64]>,
    runs: u64,
) -> Result<HashMap<u64, FunctionCheck>, crate::Error> {
    judge_coff_with_seconds(coff, unit, addresses, runs, None)
}

struct PendingFn<'a> {
    row: &'a recipe::UnitFunction,
    compared: compare::Compared,
    symbols: HashMap<String, u64>,
}

/// Checks `addresses` from an already-compiled COFF object with an optional per-call
/// wall-clock time budget override in seconds.
pub fn judge_coff_with_seconds(
    coff: &ObjectFile,
    unit: &recipe::UnitFile,
    addresses: Option<&[u64]>,
    runs: u64,
    seconds_override: Option<u64>,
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
    let orig = OrigImage::load_cached(&paths::executable()?)?;
    let root = paths::root()?;
    let export = rebyte_core::db_access::export_db_path_for(&root);
    let cache = rebyte_core::db_access::db_path_for(&root);
    let mut results = HashMap::new();
    let mut lib_symbols_by_source: HashMap<String, HashMap<String, u64>> = HashMap::new();
    let target_slots: Vec<usize> = rows
        .iter()
        .filter_map(|row| {
            coff.function(row.address, &row.symbol)
                .or_else(|| {
                    (row.state == recipe::FunctionState::Library)
                        .then(|| coff.function_by_symbol(&row.symbol))
                        .flatten()
                })
                .map(|(sym, _)| sym)
        })
        .collect();

    let overload_clashes: HashMap<u64, Vec<String>> =
        coff.conflicting_fun_overloads().into_iter().collect();

    // Pass 1: resolve byte-identical and missing functions serially, collecting non-identical rows.
    let mut pending: Vec<PendingFn<'_>> = Vec::new();
    let mut any_library = false;
    for row in rows {
        let address = row.address;
        let size = checked_size(&orig, row);
        let is_library = row.state == recipe::FunctionState::Library;
        if !is_library && let Some(clashing_syms) = overload_clashes.get(&address) {
            results.insert(
                address,
                FunctionCheck {
                    verdict: "differs".to_string(),
                    notes: vec![format!(
                        "same-TU C++ overload clash on FUN_{address:x}: {}",
                        clashing_syms.join(" vs ")
                    )],
                    ..FunctionCheck::default()
                },
            );
            continue;
        }
        if is_library && let Some(lib_slot) = coff.function_by_symbol(&row.symbol) {
            let cmp = library_check::compare_library_function(
                &orig, coff, lib_slot.0, lib_slot.1, address, size,
            );
            if cmp.matched {
                results.insert(
                    address,
                    FunctionCheck {
                        verdict: "identical".to_string(),
                        same: Some(cmp.same),
                        bytes: Some(cmp.bytes),
                        notes: cmp.notes,
                        ..FunctionCheck::default()
                    },
                );
                continue;
            }
        }
        let found = if is_library {
            coff.function_by_symbol(&row.symbol)
                .or_else(|| coff.function(address, &row.symbol))
        } else {
            coff.function(address, &row.symbol)
        };
        let Some(found) = found else {
            results.insert(
                address,
                FunctionCheck {
                    verdict: "no-function".to_string(),
                    ..FunctionCheck::default()
                },
            );
            continue;
        };
        let compared = compare::compare(&orig, coff, found.0, found.1, address, size);
        if compared.identical {
            results.insert(
                address,
                FunctionCheck {
                    verdict: "identical".to_string(),
                    same: Some(compared.same),
                    bytes: Some(compared.bytes),
                    notes: compared.notes,
                    ..FunctionCheck::default()
                },
            );
            continue;
        }
        let symbols = if is_library {
            any_library = true;
            let base = lib_symbols_by_source
                .entry(row.source.clone())
                .or_insert_with(|| {
                    library_check::resolve_library_symbols(&orig, coff, &row.source)
                });
            let mut filtered = base.clone();
            filtered.remove(&row.symbol);
            filtered
        } else {
            HashMap::new()
        };
        pending.push(PendingFn {
            row,
            compared,
            symbols,
        });
    }

    if pending.is_empty() {
        return Ok(results);
    }

    // Single-pass demangle for all non-identical functions in this COFF.
    let mut extra = target_slots;
    let mut demangle_attempted: HashSet<String> = HashSet::new();
    if any_library {
        for (sym_idx, slot) in coff.symbols.iter().enumerate() {
            if let Some(sym) = slot.as_ref()
                && sym.name.starts_with('?')
                && pending.iter().any(|p| p.symbols.contains_key(&sym.name))
            {
                demangle_attempted.insert(sym.name.clone());
                extra.push(sym_idx);
            }
        }
    }
    let mut undec_map = demangle_coff(coff, &extra)?;
    if any_library {
        let mut missing: Vec<String> = coff
            .symbols
            .iter()
            .flatten()
            .filter(|sym| {
                sym.name.starts_with('?')
                    && pending.iter().any(|p| p.symbols.contains_key(&sym.name))
                    && !undec_map.contains_key(&sym.name)
                    && !demangle_attempted.contains(&sym.name)
            })
            .map(|sym| sym.name.clone())
            .collect();
        if !missing.is_empty() {
            missing.sort_unstable();
            missing.dedup();
            undec_map.extend(crate::engines::msvc::demangle(&missing)?);
        }
    }

    let need_waiver = pending.iter().any(|p| !p.row.waiver.is_empty());
    let waiver_entries = if need_waiver {
        Some(waiver::load_ledger(&root)?)
    } else {
        None
    };
    let unit_waiver_key = waiver::unit_key(unit);

    // Pass 2: run emulation checks in parallel across multi-function COFFs when the host isn't
    // already saturated by sibling units, bounding inner worker fan-out to avoid thread explosions.
    let pool_threads = crate::runtime::slot_scheduler::emulation_thread_count();
    let workers = if pending.len() <= 1 || rayon::current_thread_index().is_some() {
        1
    } else {
        pending.len().min(pool_threads.min(8))
    };

    let evaluate_one = |item: &PendingFn<'_>| -> Result<(u64, FunctionCheck), crate::Error> {
        let address = item.row.address;
        let report = check_function(&CheckInputs {
            coff,
            orig: &orig,
            export: &export,
            cache: &cache,
            symbols: &item.symbols,
            undecorated: &undec_map,
            address,
            size: checked_size(&orig, item.row),
            decorated: &item.row.symbol,
            runs,
            seconds_override,
        })?;
        let handed = if report.verdict == "not-covered" {
            coff.function(address, &item.row.symbol)
                .map(|found| {
                    emulation_check::handed_objects(coff, found, &item.symbols, &undec_map)
                })
                .unwrap_or_default()
        } else {
            HandedObjects::default()
        };
        let mut verdict_name = report.verdict.clone();
        let mut waived_by = None;
        let mut waived_count = 0usize;
        let mut unsigned_waiver = false;
        if report.verdict == "not-covered"
            && !item.row.waiver.is_empty()
            && let Some(entries) = waiver_entries.as_deref()
        {
            match waiver::check_signed_waiver_with_entries(
                &unit_waiver_key,
                address,
                item.row.bytes,
                &item.row.waiver,
                &report,
                entries,
            ) {
                waiver::WaiverCheck::Signed { signer, count } => {
                    verdict_name = "equivalent".to_string();
                    waived_by = Some(signer);
                    waived_count = count;
                }
                waiver::WaiverCheck::Unsigned => {
                    unsigned_waiver = true;
                }
                waiver::WaiverCheck::None => {}
            }
        }
        let (diff, diff_metrics) = if verdict_name == "differs" {
            let classified =
                disasm::classified_diff_with_metrics(&item.compared.orig, &item.compared.recomp)?;
            (classified.lines, Some(classified.metrics))
        } else {
            (Vec::new(), None)
        };
        Ok((
            address,
            FunctionCheck {
                verdict: verdict_name,
                same: Some(item.compared.same),
                bytes: Some(item.compared.bytes),
                notes: item.compared.notes.clone(),
                diff,
                diff_metrics,
                report: Some(report),
                text: None,
                waived_by,
                waived_count,
                unsigned_waiver,
                handed,
            },
        ))
    };

    if workers <= 1 {
        for item in &pending {
            let (addr, check) = evaluate_one(item)?;
            results.insert(addr, check);
        }
    } else {
        let next_idx = AtomicUsize::new(0);
        let out = Mutex::new(Vec::with_capacity(pending.len()));
        let first_err: Mutex<Option<crate::Error>> = Mutex::new(None);
        let parent_ctx = rebyte_core::job_context::capture();
        std::thread::scope(|scope| {
            for _ in 0..workers {
                let next_idx = &next_idx;
                let out = &out;
                let first_err = &first_err;
                let pending = &pending;
                let evaluate_one = &evaluate_one;
                let parent_ctx = parent_ctx.clone();
                scope.spawn(move || {
                    rebyte_core::job_context::with_context(parent_ctx, || {
                        loop {
                            if first_err
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .is_some()
                            {
                                break;
                            }
                            let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                            if idx >= pending.len() {
                                break;
                            }
                            match evaluate_one(&pending[idx]) {
                                Ok(pair) => {
                                    out.lock().unwrap_or_else(|e| e.into_inner()).push(pair);
                                }
                                Err(err) => {
                                    let mut slot =
                                        first_err.lock().unwrap_or_else(|e| e.into_inner());
                                    if slot.is_none() {
                                        *slot = Some(err);
                                    }
                                    break;
                                }
                            }
                        }
                    });
                });
            }
        });
        if let Some(err) = first_err.into_inner().unwrap_or_else(|e| e.into_inner()) {
            return Err(err);
        }
        for (addr, check) in out.into_inner().unwrap_or_else(|e| e.into_inner()) {
            results.insert(addr, check);
        }
    }
    Ok(results)
}

/// Inputs for one in-process emulation check of a single compiled function.
struct CheckInputs<'a> {
    coff: &'a ObjectFile,
    orig: &'a Arc<OrigImage>,
    export: &'a Path,
    cache: &'a Path,
    symbols: &'a HashMap<String, u64>,
    undecorated: &'a HashMap<String, String>,
    address: u64,
    size: usize,
    decorated: &'a str,
    runs: u64,
    seconds_override: Option<u64>,
}

/// Runs the in-process emulation check for one function against the cached orig image and
/// verdict database, forwarding progress updates to the global scheduler.
fn check_function(inputs: &CheckInputs) -> Result<emulation_check::Report, crate::Error> {
    let options = emulation_check::Options {
        runs: inputs.runs,
        min_runs: inputs.runs,
        min_coverage: 1.0,
        seconds: inputs.seconds_override.map(|s| s.max(1)).unwrap_or(SECONDS) as f64,
        strict_float: false,
    };
    let addr = inputs.address;
    let tick = |run: u64, of: u64| {
        crate::runtime::slot_scheduler::update_emu_progress(addr, run, of);
    };
    emulation_check::check(
        inputs.coff,
        inputs.orig,
        &emulation_check::Target {
            address: inputs.address,
            size: inputs.size,
            decorated: inputs.decorated,
            symbols: inputs.symbols,
            undecorated: inputs.undecorated,
            export: inputs.export,
            cache: Some(inputs.cache),
            options: &options,
            progress: Some(emulation_check::ProgressCallback(&tick)),
        },
    )
}

/// The size a function is checked over: its real code size, or for a library function the
/// recorded size its library code was matched on.
pub(in crate::systems::verify) fn checked_size(
    orig: &OrigImage,
    row: &recipe::UnitFunction,
) -> usize {
    let recorded = row.bytes as usize;
    if row.state == recipe::FunctionState::Library {
        recorded
    } else {
        disasm::code_size_bounded(
            orig,
            row.address,
            recorded,
            crate::engines::ghidra_data::next_function_address(row.address),
        )
    }
}
