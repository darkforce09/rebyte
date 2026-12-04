//! Top-level equivalence check entry point: links recomp, reads cache, runs emulation, stores verdict.

use std::collections::HashMap;
use std::sync::Arc;

use super::report::{Report, Target};
use super::run_diff::STACK_PROBE_NAME;
use super::seed_loop::run_all;
use super::verdict_record::{
    fingerprint_with_strict, report_from_verdict_record, verdict_record_from_report,
};
use crate::engines::binary::call_sites as callsite;
use crate::engines::binary::constant_guard::HandedObjects;
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::{ObjectFile, address_of_name};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::link;
use crate::engines::binary::signature::Signature;
use crate::engines::ghidra_data::vtable_index::GhidraVftableLookup;

/// Resolves the target function's own signature and all direct-callee signatures from demangled
/// COFF declarations, CodeView `/Z7` procedure types, and explicitly bound library `symbols`.
pub(in crate::systems::verify::emulation_check) fn resolve_signatures(
    coff: &ObjectFile,
    found: (usize, usize),
    symbols: &HashMap<String, u64>,
    undecorated: &HashMap<String, String>,
) -> (Option<Signature>, Arc<HashMap<u64, Signature>>) {
    let mut names: Vec<&str> = coff
        .symbols
        .iter()
        .flatten()
        .filter(|symbol| address_of_name(&symbol.name).is_some())
        .map(|symbol| symbol.name.as_str())
        .collect();
    let found_name = &coff.symbols[found.0]
        .as_ref()
        .expect("a function slot")
        .name;
    names.push(found_name);
    names.sort_unstable();
    names.dedup();
    let sizes = callsite::object_sizes(coff);
    let mut signatures: HashMap<u64, Signature> = HashMap::new();
    let mut own = None;
    for name in names {
        let Some(declaration) = undecorated.get(name) else {
            continue;
        };
        if !declaration.contains("__cdecl") || !declaration.contains('(') {
            continue;
        }
        let Some(signature) = Signature::parse_sized(declaration, sizes) else {
            continue;
        };
        if name == found_name {
            own = Some(signature.clone());
        }
        if let Some(named) = address_of_name(name) {
            signatures.insert(named, signature);
        }
    }
    // For unmangled C / library functions, fall back to CodeView `/Z7` procedure types
    // and map any explicitly linked `symbols` whose signatures are known.
    let proc_sigs = if own.is_none() || !symbols.is_empty() {
        Some(callsite::extract_proc_signatures(coff))
    } else {
        None
    };
    if own.is_none()
        && let Some(ref procs) = proc_sigs
        && let Some(sig) = procs.get(found_name)
    {
        own = Some(sig.clone());
    }
    if !symbols.is_empty() {
        let mut sorted_syms: Vec<(&str, u64)> = symbols
            .iter()
            .map(|(name, &va)| (name.as_str(), va))
            .collect();
        sorted_syms.sort_unstable();
        for (sym_name, va) in sorted_syms {
            if signatures.contains_key(&va) {
                continue;
            }
            if let Some(declaration) = undecorated.get(sym_name)
                && declaration.contains("__cdecl")
                && declaration.contains('(')
                && let Some(sig) = Signature::parse_sized(declaration, sizes)
            {
                signatures.insert(va, sig);
            } else if let Some(ref procs) = proc_sigs
                && let Some(sig) = procs.get(sym_name)
            {
                signatures.insert(va, sig.clone());
            }
        }
    }
    (own, Arc::new(signatures))
}

/// What our declarations say of the objects the calls of the function at `found` are handed:
/// of a direct call by the declaration of the function it goes to, of an indirect one by the
/// types of our own calls through the same table entry.
pub fn handed_objects(
    coff: &ObjectFile,
    found: (usize, usize),
    symbols: &HashMap<String, u64>,
    undecorated: &HashMap<String, String>,
) -> HandedObjects {
    let (_, signatures) = resolve_signatures(coff, found, symbols, undecorated);
    let mut handed = HandedObjects::default();
    for (&target, signature) in signatures.iter() {
        handed.note_direct(target, signature);
    }
    for (displacement, signature) in callsite::calls_through(coff, found.1) {
        handed.note_through(displacement, signature);
    }
    handed
}

/// Runs the orig's function at `address` and the object's version of it side by side.
pub fn check(
    coff: &ObjectFile,
    orig: &Arc<OrigImage>,
    target: &Target,
) -> Result<Report, crate::Error> {
    let Target {
        address,
        size,
        decorated,
        symbols,
        undecorated,
        export,
        cache,
        options,
        progress,
    } = *target;
    let Some(found) = coff.function(address, decorated).or_else(|| {
        (!decorated.is_empty())
            .then(|| coff.function_by_symbol(decorated))
            .flatten()
    }) else {
        return Ok(Report {
            verdict: "no-function".to_string(),
            seed: 0,
            detail: vec![format!("the unit defines no function for {address:#x}")],
            runs: 0,
            skipped: 0,
            coverage: 0.0,
            missed: Vec::new(),
            missed_total: 0,
            statuses: HashMap::new(),
            stopped: String::new(),
            seconds: 0.0,
            signature: String::new(),
            cached: false,
            divergence: None,
        });
    };
    let analysis = disasm::analyze_orig_function(orig, address, size)?;
    // Our frame is probed by the routine that probes the orig's.
    let with_probe;
    let symbols = match analysis.probes.first() {
        Some(probe) => {
            let mut all = symbols.clone();
            all.insert(STACK_PROBE_NAME.to_string(), *probe);
            with_probe = all;
            &with_probe
        }
        None => symbols,
    };
    let vftables = GhidraVftableLookup::new(export);
    let linked = match link(
        coff,
        orig,
        found,
        symbols,
        &analysis.references,
        &vftables,
        undecorated,
    ) {
        Ok(linked) => linked,
        Err(error) => {
            return Ok(Report {
                verdict: "differs".to_string(),
                seed: 0,
                detail: vec![error.to_string()],
                runs: 0,
                skipped: 0,
                coverage: 0.0,
                missed: Vec::new(),
                missed_total: 0,
                statuses: HashMap::new(),
                stopped: String::new(),
                seconds: 0.0,
                signature: String::new(),
                cached: false,
                divergence: None,
            });
        }
    };
    let call_sites = Arc::new(callsite::extract_call_sites(coff, &linked.section_bases));
    let (own, signatures) = resolve_signatures(coff, found, symbols, undecorated);
    let fp = cache.map(|_| {
        fingerprint_with_strict(
            &linked,
            &call_sites,
            own.as_ref(),
            &signatures,
            address,
            size,
            options.runs,
            options.min_runs,
            options.min_coverage,
            options.strict_float,
        )
    });
    if let (Some(db_path), Some(fp)) = (cache, fp.as_deref())
        && db_path.is_file()
        && let Ok(db) = rebyte_storage::Database::open_ro(db_path)
        && let Ok(Some(record)) = db.verdicts().get(fp)
    {
        return Ok(report_from_verdict_record(record));
    }
    let report = run_all(
        orig,
        &linked,
        &analysis,
        address,
        size,
        own.as_ref(),
        &signatures,
        &call_sites,
        symbols,
        undecorated,
        options,
        progress,
    )?;
    if report.stopped != "time budget"
        && report.stopped != "cancelled"
        && let (Some(db_path), Some(fp)) = (cache, fp)
    {
        let record = verdict_record_from_report(&fp, address, &report);
        let _ =
            rebyte_core::db_access::write_db_at(db_path, move |db| db.verdicts().upsert(&record));
    }
    Ok(report)
}
