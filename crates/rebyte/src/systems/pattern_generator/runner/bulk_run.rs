//! Standalone bulk pattern and clone generation across areas or units.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use rayon::prelude::*;

use super::super::clones::{match_clones_decoded, warm_index};
use super::super::{
    GenOptions, GenSummary, GeneratedFn, MAX_CLONE_BYTES, MAX_RECOGNIZE_BYTES, recognize_decoded,
};
use super::bulk_unit::{
    JudgeUnitContext, LeftOpen, StageContext, StagedUnit, judge_and_commit_unit, stage_unit,
};
use super::decoded_insn;
use super::dependents::stale_callers;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::msvc;
use crate::systems::claims;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Runs standalone bulk pattern and clone generation across the named areas or units.
pub fn run_gen(names: &[String], options: &GenOptions) -> Result<GenSummary, crate::Error> {
    let ctx = rebyte_core::CoreContext::discover()?;
    let root = ctx.root();
    let image = OrigImage::load_cached(&paths::executable()?)?;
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
    let claims_rows = claims::load()?;
    let me = paths::owner();
    let all_areas = recipe::areas()?;
    let engine = claims::engine_set(&all_areas);

    let use_clones =
        !options.no_clones && rebyte_core::job_context::stage_switches().pattern.clones;
    // Warm the clone index once sequentially before entering the parallel scan pool.
    if use_clones {
        warm_index(&image);
    }

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(options.jobs.max(1))
        .build()
        .expect("l0 scan pool");

    let owns = |area: &str, bytes: u64| {
        claims::blocker_for_rows(area, bytes, &me, &claims_rows, &engine).is_empty()
    };

    let mut summary = GenSummary::default();
    let mut updated_unit_indices: HashSet<usize> = HashSet::new();
    let mut left_open = LeftOpen::new();
    let mut unbuildable_units: HashSet<usize> = HashSet::new();
    let mut baseline_by_unit: HashMap<usize, HashMap<u64, String>> = HashMap::new();
    let max_passes = if options.dry_run || !use_clones { 1 } else { 5 };
    let max_scan_bytes = options.max_bytes.min(if use_clones {
        MAX_CLONE_BYTES
    } else {
        MAX_RECOGNIZE_BYTES
    });

    for pass in 0..max_passes {
        if rebyte_core::job_context::is_stop_requested() {
            break;
        }
        // 1. Scan all unclaimed open functions in parallel with Capstone (decoding each once).
        let parent_ctx = rebyte_core::job_context::capture();
        type UnitCands = (usize, Vec<(u64, u64, GeneratedFn)>);
        let per_unit: Vec<UnitCands> = pool.install(|| {
            units
                .par_iter()
                .enumerate()
                .filter(|(uidx, _)| !unbuildable_units.contains(uidx))
                .filter_map(|(uidx, unit)| {
                    rebyte_core::job_context::with_context(parent_ctx.clone(), || {
                        let header_text = std::fs::read_to_string(unit.header_path(root)).ok();
                        let mut hits = Vec::new();
                        for row in &unit.rows {
                            if row.state != recipe::FunctionState::Open
                                || row.bytes == 0
                                || row.bytes > max_scan_bytes
                                || left_open.contains_key(&row.address)
                                || !owns(&unit.area, row.bytes)
                            {
                                continue;
                            }
                            let Some(insns) =
                                decoded_insn::decode(&image, row.address, row.bytes as usize)
                            else {
                                continue;
                            };
                            if row.bytes <= MAX_RECOGNIZE_BYTES
                                && let Some(generated) =
                                    recognize_decoded(&image, row.address, &insns)
                            {
                                hits.push((row.address, row.bytes, generated));
                            } else if use_clones
                                && let Some(clone) = match_clones_decoded(
                                    &image,
                                    unit,
                                    row.address,
                                    row.bytes as usize,
                                    &insns,
                                    header_text.as_deref(),
                                )
                                .into_iter()
                                .next()
                            {
                                hits.push((row.address, row.bytes, clone));
                            }
                        }
                        // A unit without hits is staged too when an accepted generated
                        // function still declares a function its source defines.
                        let repairs = !options.dry_run
                            && pass == 0
                            && unit
                                .rows
                                .iter()
                                .any(|row| row.state == recipe::FunctionState::Generated)
                            && std::fs::read_to_string(unit.source_path(root)).is_ok_and(
                                |source| {
                                    let mine = |bytes: u64| owns(&unit.area, bytes);
                                    !stale_callers(&image, unit, &source, &mine).is_empty()
                                },
                            );
                        (!hits.is_empty() || repairs).then_some((uidx, hits))
                    })
                })
                .collect()
        });

        if pass == 0 {
            for (_, hits) in &per_unit {
                for (_, bytes, generated) in hits {
                    summary.recognized += 1;
                    summary.recognized_bytes += *bytes;
                    if generated.pattern.starts_with("clone-") {
                        summary.clone_recognized += 1;
                    } else {
                        summary.pattern_recognized += 1;
                    }
                    let entry = summary
                        .by_pattern
                        .entry(generated.pattern.to_string())
                        .or_insert((0, 0));
                    entry.0 += 1;
                    entry.1 += *bytes;
                }
            }
        }

        if options.dry_run || per_unit.is_empty() {
            if pass == 0 {
                let mode = if options.dry_run { " (dry-run)" } else { "" };
                rebyte_core::job_context::emit_stdout(format!(
                    "generate{mode}: {} functions ({:.1} kB; patterns: {}, clones: {}) recognised across {} units",
                    summary.recognized,
                    summary.recognized_bytes as f64 / 1024.0,
                    summary.pattern_recognized,
                    summary.clone_recognized,
                    per_unit.len()
                ));
                for (pattern, (count, bytes)) in &summary.by_pattern {
                    rebyte_core::job_context::emit_stdout(format!(
                        "  {pattern:28} {count:5} fns  {:7.1} kB",
                        *bytes as f64 / 1024.0
                    ));
                }
                return Ok(summary);
            }
            break;
        }

        // 2. Stage candidate `.cpp` files per unit in a unique per-run trials folder, then
        //    compile units per area in batched `cl.exe /MP` invocations (preserving `include/<area>`).
        static BATCH_DIR_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let batch_seq = BATCH_DIR_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let batch_dir = crate::engines::llm::work_files::work_dir()?
            .join(format!("_l0_batch_{}_{batch_seq}", std::process::id()));
        std::fs::create_dir_all(&batch_dir).map_err(|source| crate::Error::Io {
            op: "creating",
            path: batch_dir.clone(),
            source,
        })?;

        let sctx = StageContext {
            root,
            image: &image,
            batch_dir: &batch_dir,
            pass,
            mine: &owns,
        };
        let mut staged: Vec<StagedUnit> = Vec::new();
        for (uidx, hits) in per_unit {
            if let Some(unit_staged) = stage_unit(
                &sctx,
                uidx,
                &units[uidx],
                hits,
                &mut unbuildable_units,
                &mut left_open,
            )? {
                staged.push(unit_staged);
            }
        }

        let mut by_area: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for item in &staged {
            // Units with a custom trial patched header compile against their own include dir
            // inside `judge_and_commit_unit` rather than the shared unpatched area include dir.
            if !item.trial_includes.is_empty() {
                continue;
            }
            by_area
                .entry(units[item.uidx].area.clone())
                .or_default()
                .push(item.probe_cpp.clone());
        }
        let engine_include = paths::engine_include_dir(root);
        for (area, probe_paths) in by_area {
            let mut include_dirs = Vec::new();
            let area_inc = engine_include.join(&area);
            if area_inc.is_dir() {
                include_dirs.push(area_inc);
            }
            include_dirs.push(engine_include.clone());
            let _ = msvc::compile_batch_cached(
                &probe_paths,
                &include_dirs,
                crate::engines::msvc::toolset::FLAGS,
                options.jobs.max(4),
            )?;
        }

        // 3. Judge each staged unit, isolating compiling blocks, verifying siblings, and committing.
        let jctx = JudgeUnitContext {
            ctx: &ctx,
            image: &image,
            batch_dir: &batch_dir,
            pass,
            use_clones,
        };
        let mut pass_accepted = 0usize;
        for item in staged {
            let uidx = item.uidx;
            let baseline_ids = baseline_by_unit.entry(uidx).or_default();
            let rewritten_before = summary.rewritten;
            let accepted_here = judge_and_commit_unit(
                &jctx,
                &mut units[uidx],
                item,
                baseline_ids,
                &mut left_open,
                &mut summary,
            )?;
            if accepted_here > 0 || summary.rewritten > rewritten_before {
                pass_accepted += accepted_here;
                updated_unit_indices.insert(uidx);
            }
        }

        let _ = std::fs::remove_dir_all(&batch_dir);
        if pass_accepted == 0 {
            break;
        }
    }

    summary.units_updated = updated_unit_indices.len();
    if summary.units_updated > 0 {
        rebyte_core::db_access::record_dirty_units(root)?;
    }
    if !options.dry_run {
        let digest = crate::systems::pattern_generator::generator_digest().to_string();
        let _ = rebyte_core::db_access::write_db(root, move |db, _| {
            db.meta().cache_set(
                crate::systems::pattern_generator::CACHE_META_LAST_GENERATOR_DIGEST,
                &digest,
            )
        });
    }
    rebyte_core::job_context::emit_stdout(format!(
        "generate: {} accepted ({:.1} kB; patterns: {}, clones: {}) / {} recognised across {} units updated (0 tokens)",
        summary.accepted,
        summary.accepted_bytes as f64 / 1024.0,
        summary.pattern_accepted,
        summary.clone_accepted,
        summary.recognized,
        summary.units_updated
    ));
    if summary.rewritten > 0 {
        rebyte_core::job_context::emit_stdout(format!(
            "  written again to call their target through its own declaration: {}",
            summary.rewritten
        ));
    }
    for (addr, reason) in left_open {
        summary.left_open.entry(reason).or_default().push(addr);
    }
    for (reason, addrs) in &mut summary.left_open {
        addrs.sort_unstable();
        rebyte_core::job_context::emit_stdout(format!("  left open, {reason}: {}", addrs.len()));
        let list: Vec<String> = addrs.iter().map(|addr| format!("{addr:#x}")).collect();
        rebyte_core::job_context::emit_debug(format!(
            "generate: left open, {reason}: {}",
            list.join(" ")
        ));
    }
    Ok(summary)
}
