//! End-to-end runner for the `library` command across MSVC archives and compiled vendor sources.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rayon::prelude::*;

use super::candidates::{Candidate, extract_candidates_from_coff};
use super::match_passes::{MatchPass, match_candidates_with_proven};
use super::options::{DEFAULT_MSVC_LIBS, MatchOptions, MatchSummary};
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::msvc;
use crate::systems::verify::library_check::{
    MSVC_SOURCE_PREFIX, cached_archive, cached_vtables_by_va, invalidate_library_rows_cache,
    load_library_rows_from_disk, msvc_lib_dir, msvc_ucrt_lib_dir, trim_padding,
};
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

fn collect_c_cpp_sources(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), crate::Error> {
    let entries = std::fs::read_dir(dir).map_err(|source| crate::Error::Read {
        path: dir.to_path_buf(),
        source,
    })?;
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_c_cpp_sources(&path, out)?;
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str())
            && matches!(
                ext.to_ascii_lowercase().as_str(),
                "c" | "cc" | "cpp" | "cxx"
            )
        {
            out.push(path);
        }
    }
    Ok(())
}

/// Runs library matching over the named target areas or units and marks proven hits `library`.
pub fn run_match(names: &[String], options: &MatchOptions) -> Result<MatchSummary, crate::Error> {
    if !options.msvc_archive && options.libs.is_empty() && options.vendor_source.is_none() {
        return Err(crate::Error::Service(
            "specify at least one source: --msvc, --lib <FILE>, or --source-dir <DIR>".to_string(),
        ));
    }
    let root = paths::root()?;
    let image = OrigImage::load_cached(&paths::executable()?)?;

    // 1. Load target units and collect all open functions with trimmed orig bytes.
    let mut units: Vec<recipe::UnitFile> = Vec::new();
    for name in names {
        units.extend(recipe::find(name)?);
    }
    if units.is_empty() {
        return Err(crate::Error::Service(format!(
            "no units matched {:?}",
            names
        )));
    }
    let mut targets: HashMap<u64, (u64, Vec<u8>)> = HashMap::new();
    for unit in &units {
        for row in &unit.rows {
            if row.state == recipe::FunctionState::Open {
                let raw = image.read(row.address, row.bytes as usize);
                let trimmed = trim_padding(&raw).to_vec();
                if !trimmed.is_empty() {
                    targets.insert(row.address, (row.bytes, trimmed));
                }
            }
        }
    }
    if targets.is_empty() {
        rebyte_core::job_context::emit_stdout(format!("no open functions in {:?}", names));
        return Ok(MatchSummary::default());
    }

    // 2. Collect candidate COFF functions from MSVC archives and/or compiled vendor sources.
    let mut lib_jobs: Vec<(String, PathBuf)> = Vec::new();
    if options.msvc_archive {
        let lib_dir = msvc_lib_dir()?;
        for &lib_name in DEFAULT_MSVC_LIBS {
            let path = lib_dir.join(lib_name);
            if path.is_file() {
                lib_jobs.push((format!("{MSVC_SOURCE_PREFIX}{lib_name}"), path));
            }
        }
        if let Some(ucrt_dir) = msvc_ucrt_lib_dir() {
            let ucrt = ucrt_dir.join("libucrt.lib");
            if ucrt.is_file() {
                lib_jobs.push((format!("{MSVC_SOURCE_PREFIX}ucrt/libucrt.lib"), ucrt));
            }
        }
    }
    for lib_path in &options.libs {
        let resolved = if lib_path.is_absolute() {
            lib_path.clone()
        } else {
            root.join(lib_path)
        };
        let label = resolved
            .strip_prefix(&root)
            .map(|rel| rel.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| resolved.to_string_lossy().replace('\\', "/"));
        lib_jobs.push((label, resolved));
    }

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(options.jobs.max(1))
        .build()
        .expect("library scan pool");

    type LibScanResult = (Vec<Candidate>, Vec<(String, Arc<ObjectFile>)>);
    let keep_lib_coffs = options.emulate;
    let lib_results: Vec<LibScanResult> = pool.install(|| {
        lib_jobs
            .par_iter()
            .map(|(prefix, path)| {
                let Ok(archive) = cached_archive(path) else {
                    return (Vec::new(), Vec::new());
                };
                let mut local = Vec::new();
                let mut local_coffs = Vec::new();
                for member_index in 0..archive.len() {
                    let Some((bytes, _)) = archive.coff_member(member_index) else {
                        continue;
                    };
                    let Ok(coff) = ObjectFile::from_bytes(bytes) else {
                        continue;
                    };
                    let tag = format!("{prefix}#{member_index}");
                    let cands = extract_candidates_from_coff(&coff, &tag, "");
                    if !cands.is_empty() {
                        local.extend(cands);
                        if keep_lib_coffs {
                            local_coffs.push((tag, Arc::new(coff)));
                        }
                    }
                }
                (local, local_coffs)
            })
            .collect()
    });

    let mut candidates: Vec<Candidate> = Vec::new();
    let mut compiled_coffs: HashMap<String, Arc<ObjectFile>> = HashMap::new();
    for (local, local_coffs) in lib_results {
        candidates.extend(local);
        for (tag, coff) in local_coffs {
            compiled_coffs.insert(tag, coff);
        }
    }

    if let Some(ref vendor_source) = options.vendor_source {
        let abs_dir = if vendor_source.is_absolute() {
            vendor_source.clone()
        } else {
            paths::resolve_engine_path(&root, &vendor_source.to_string_lossy())
        };
        let mut sources = Vec::new();
        collect_c_cpp_sources(&abs_dir, &mut sources)?;
        if sources.is_empty() {
            return Err(crate::Error::Service(format!(
                "no C/C++ source files found in {}",
                abs_dir.display()
            )));
        }
        let engine_dir = paths::engine_dir(&root);
        let engine_include = paths::engine_include_dir(&root);
        let mut include_dirs = vec![engine_include.clone()];
        let mut area_includes: HashSet<PathBuf> = HashSet::new();
        for unit in &units {
            let area_inc = engine_include.join(&unit.area);
            if area_inc.is_dir() && area_includes.insert(area_inc.clone()) {
                include_dirs.push(area_inc);
            }
        }
        if let Ok(rel_dir) = abs_dir.strip_prefix(paths::engine_src_dir(&root))
            && let Some(src_area) = rel_dir.components().next()
        {
            let src_area_inc = engine_include.join(src_area.as_os_str());
            if src_area_inc.is_dir() && !include_dirs.contains(&src_area_inc) {
                include_dirs.push(src_area_inc);
            }
        }
        let mut extra_flag_includes = Vec::new();
        for inc in &options.includes {
            let abs_inc = if inc.is_absolute() {
                inc.clone()
            } else {
                paths::resolve_engine_path(&root, &inc.to_string_lossy())
            };
            if let Ok(rel_inc) = abs_inc
                .strip_prefix(&engine_dir)
                .or_else(|_| abs_inc.strip_prefix(&root))
            {
                let is_default = abs_inc == engine_include || area_includes.contains(&abs_inc);
                if !is_default {
                    let rel_str = rel_inc.to_string_lossy().replace('\\', "/");
                    extra_flag_includes.push(format!("/I{rel_str}"));
                }
            }
            include_dirs.push(abs_inc);
        }
        let base_flags = options
            .flags
            .as_deref()
            .map(str::trim)
            .filter(|f| !f.is_empty());
        let mut flag_cell = match base_flags {
            Some(f) => f.to_string(),
            None if !extra_flag_includes.is_empty() => msvc::toolset::FLAGS.to_string(),
            None => String::new(),
        };
        for inc_flag in &extra_flag_includes {
            if !flag_cell.split_whitespace().any(|tok| tok == inc_flag) {
                if !flag_cell.is_empty() {
                    flag_cell.push(' ');
                }
                flag_cell.push_str(inc_flag);
            }
        }
        let compile_flags = if flag_cell.is_empty() {
            msvc::toolset::FLAGS
        } else {
            flag_cell.as_str()
        };

        let _ = msvc::compile_batch_cached(
            &sources,
            &include_dirs,
            compile_flags,
            options.jobs.max(4),
        )?;
        let parent_ctx = rebyte_core::job_context::capture();
        type CompileResult = (Result<(Vec<Candidate>, Arc<ObjectFile>), String>, String);
        let compiled_results: Vec<CompileResult> = pool.install(|| {
            sources
                .par_iter()
                .map(|src| {
                    rebyte_core::job_context::with_context(parent_ctx.clone(), || {
                        let rel = src
                            .strip_prefix(&engine_dir)
                            .or_else(|_| src.strip_prefix(&root))
                            .map(|p| p.to_string_lossy().replace('\\', "/"))
                            .unwrap_or_else(|_| src.to_string_lossy().replace('\\', "/"));
                        let obj_name = format!("lib__{}", rel.replace(['/', '\\', '.'], "_"));
                        match msvc::compile_unit(src, &include_dirs, compile_flags, Some(&obj_name))
                        {
                            Ok((Some(obj_path), _log)) => {
                                let loaded = ObjectFile::load(&obj_path);
                                msvc::cleanup_scratch_obj(&obj_path);
                                match loaded {
                                    Ok(coff) => {
                                        let cands =
                                            extract_candidates_from_coff(&coff, &rel, &flag_cell);
                                        (Ok((cands, Arc::new(coff))), rel)
                                    }
                                    Err(err) => (Err(format!("COFF parse error: {err}")), rel),
                                }
                            }
                            Ok((None, log)) => {
                                let first_err = log
                                    .lines()
                                    .find(|line| line.contains("error"))
                                    .or_else(|| log.lines().find(|line| !line.trim().is_empty()))
                                    .unwrap_or("compile failed")
                                    .trim()
                                    .to_string();
                                (Err(first_err), rel)
                            }
                            Err(err) => (Err(err.to_string()), rel),
                        }
                    })
                })
                .collect()
        });
        let mut compiled_ok = 0usize;
        let mut failed_logs: Vec<(String, String)> = Vec::new();
        for (res, rel) in compiled_results {
            match res {
                Ok((cands, coff)) => {
                    compiled_ok += 1;
                    candidates.extend(cands);
                    if options.emulate {
                        compiled_coffs.insert(rel, coff);
                    }
                }
                Err(msg) => failed_logs.push((rel, msg)),
            }
        }
        if !failed_logs.is_empty() {
            rebyte_core::job_context::emit_stderr(format!(
                "source-dir compile: {compiled_ok}/{} succeeded ({} failed)",
                sources.len(),
                failed_logs.len()
            ));
            for (rel, msg) in failed_logs.iter().take(5) {
                rebyte_core::job_context::emit_stderr(format!("  FAIL {rel}: {msg}"));
            }
        }
    }

    // Sort candidates deterministically so runs across OS/thread schedules match identically.
    candidates.sort_by(|a, b| {
        a.source_tag
            .cmp(&b.source_tag)
            .then_with(|| a.symbol.cmp(&b.symbol))
    });

    let scanned_candidates = candidates.len();
    let vtables = cached_vtables_by_va();
    let (mut matched, sym_to_vas) =
        match_candidates_with_proven(&image, &targets, &candidates, options.min_bytes, &vtables);

    if options.emulate && !compiled_coffs.is_empty() {
        let mut known_rows = load_library_rows_from_disk(&root);
        let mut seen_addrs: HashSet<u64> = known_rows.iter().map(|(_, _, a, _)| *a).collect();
        for (&addr, hit) in &matched {
            if seen_addrs.insert(addr) {
                known_rows.push((hit.source_tag.clone(), hit.symbol.clone(), addr, hit.bytes));
            }
        }
        let export = rebyte_core::db_access::export_db_path_for(&root);
        let cache_db = rebyte_core::db_access::db_path_for(&root);
        let _ = super::emulate_unmatched::emulate_remaining_targets(
            &image,
            &export,
            &cache_db,
            &targets,
            &candidates,
            &compiled_coffs,
            &mut matched,
            &sym_to_vas,
            &mut known_rows,
            &vtables,
            options,
        )?;
    }

    let mut by_source: BTreeMap<String, (usize, u64)> = BTreeMap::new();
    let mut exact_seed_matches = 0usize;
    let mut call_propagation_matches = 0usize;
    let mut folded_tiebreak_matches = 0usize;
    let mut emulator_proof_matches = 0usize;
    let mut matched_bytes = 0u64;
    for item in matched.values() {
        matched_bytes += item.bytes;
        match item.pass {
            MatchPass::ExactSeed => exact_seed_matches += 1,
            MatchPass::CallPropagation => call_propagation_matches += 1,
            MatchPass::FoldedTiebreak => folded_tiebreak_matches += 1,
            MatchPass::EmulatorProof => emulator_proof_matches += 1,
        }
        let bucket = item
            .source_tag
            .split('#')
            .next()
            .unwrap_or(&item.source_tag)
            .to_string();
        let entry = by_source.entry(bucket).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += item.bytes;
    }

    let mut units_updated = 0usize;
    if !options.dry_run && !matched.is_empty() {
        let ctx = rebyte_core::CoreContext::for_root(&root);
        for unit in &mut units {
            let mut changed = false;
            for row in &mut unit.rows {
                if row.state == recipe::FunctionState::Open
                    && let Some(hit) = matched.get(&row.address)
                {
                    row.state = recipe::FunctionState::Library;
                    row.source = hit.source_tag.clone();
                    row.symbol = hit.symbol.clone();
                    row.flags = hit.flags.clone();
                    changed = true;
                }
            }
            if changed {
                rebyte_core::units::save_unit(unit, &ctx)?;
                units_updated += 1;
            }
        }
        if units_updated > 0 {
            rebyte_core::db_access::record_dirty_units(&root)?;
            invalidate_library_rows_cache();
        }
    }

    let mode = if options.dry_run { " (dry-run)" } else { "" };
    rebyte_core::job_context::emit_stdout(format!(
        "library match{mode}: {} matched ({:.1} kB) [pass1 {}, pass2 {}, icf {}, emu {}] from {} COFF functions across {} open targets",
        matched.len(),
        matched_bytes as f64 / 1024.0,
        exact_seed_matches,
        call_propagation_matches,
        folded_tiebreak_matches,
        emulator_proof_matches,
        scanned_candidates,
        targets.len(),
    ));
    for (src, (count, bytes)) in &by_source {
        rebyte_core::job_context::emit_stdout(format!(
            "  {src:36} {count:5} fns  {:7.1} kB",
            *bytes as f64 / 1024.0
        ));
    }
    if !options.dry_run {
        rebyte_core::job_context::emit_stdout(format!("updated {units_updated} unit files"));
    }

    Ok(MatchSummary {
        matched_functions: matched.len(),
        matched_bytes,
        exact_seed_matches,
        call_propagation_matches,
        folded_tiebreak_matches,
        emulator_proof_matches,
        units_updated,
        scanned_candidates,
    })
}
