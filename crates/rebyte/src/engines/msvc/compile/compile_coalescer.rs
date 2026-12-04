//! Micro-batch compiler helper for compiling multiple independent candidate `.cpp` files
//! (such as Best-of-N parallel drafts or concurrent trial builds) in a single `cl.exe /MP` call.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::super::toolset::compile_arguments::{
    has_debug_info_flag, native_with, split_flag_includes,
};
use super::super::wine::run_tool::run_tool_with_timeout;
use super::super::wine::wine_shards::acquire_sharded_launcher;
use super::batch_compile::compile_unit;
use super::object_cache::{obj_cache_key, obj_cache_path, quote_rsp_arg, store_obj_cache};
use super::pch::maybe_pch_flags;
use crate::runtime::slot_scheduler as scheduler;
use rebyte_core::workspace as paths;

/// One candidate translation unit submitted to [`compile_units_micro_batch`].
#[derive(Debug, Clone)]
pub struct MicroCompileRequest {
    pub source: PathBuf,
    pub stem_name: String,
}

/// Compiles `requests` that all share `(includes, flags)` using a single `cl.exe /MP` invocation
/// (with content-addressed cache hits skipped first). Any individual file that fails to emit an
/// `.obj` in the batch is compiled solo once so callers receive exact per-file MSVC diagnostics.
pub fn compile_units_micro_batch(
    requests: &[MicroCompileRequest],
    includes: &[PathBuf],
    flags: &str,
) -> Result<Vec<(Option<PathBuf>, String)>, crate::Error> {
    if requests.is_empty() {
        return Ok(Vec::new());
    }
    if requests.len() == 1 {
        let r = &requests[0];
        return Ok(vec![compile_unit(
            &r.source,
            includes,
            flags,
            Some(&r.stem_name),
        )?]);
    }

    let mut results: Vec<Option<(Option<PathBuf>, String)>> = vec![None; requests.len()];
    let mut pending: Vec<(usize, Option<String>)> = Vec::new();
    let mut seen_stems = std::collections::HashSet::new();
    let mut stem_collision = false;

    for (idx, req) in requests.iter().enumerate() {
        let key = obj_cache_key(&req.source, includes, flags);
        if let Some(ref k) = key
            && let Ok(cached) = obj_cache_path(k)
            && cached.is_file()
        {
            results[idx] = Some((Some(cached), String::new()));
            continue;
        }
        let fstem = req
            .source
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if !seen_stems.insert(fstem) {
            stem_collision = true;
        }
        pending.push((idx, key));
    }

    if pending.len() <= 1 || stem_collision {
        for (idx, _) in pending {
            let r = &requests[idx];
            results[idx] = Some(compile_unit(
                &r.source,
                includes,
                flags,
                Some(&r.stem_name),
            )?);
        }
        return Ok(results
            .into_iter()
            .map(|r| r.unwrap_or((None, String::new())))
            .collect());
    }

    static MB_SEQ: AtomicU64 = AtomicU64::new(0);
    let build = paths::compile_tmp_dir()?;
    std::fs::create_dir_all(&build).map_err(|source| crate::Error::Read {
        path: build.clone(),
        source,
    })?;
    let batch_dir = build.join(format!(
        "micro_{}_{}",
        std::process::id(),
        MB_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&batch_dir).map_err(|source| crate::Error::Read {
        path: batch_dir.clone(),
        source,
    })?;

    let engine = paths::root().ok().map(|root| paths::engine_dir(&root));
    let (kept_flags, flag_includes) = split_flag_includes(flags, engine.as_deref());
    let mut all_includes = includes.to_vec();
    all_includes.extend(flag_includes);
    let pch_args = maybe_pch_flags(&all_includes, flags, cfg!(windows));

    let max_slots = scheduler::global().max_compile_slots();
    let want = pending.len().min(6).min(max_slots).max(1);
    let permit =
        scheduler::acquire_compile(want, "micro_batch", &requests[pending[0].0].stem_name)?;
    let granted = permit.slots();
    let lease = acquire_sharded_launcher()?;

    let mut rsp_lines: Vec<String> = Vec::with_capacity(pending.len() + all_includes.len() + 16);
    rsp_lines.push("/nologo".to_string());
    rsp_lines.push("/c".to_string());
    if granted > 1 {
        rsp_lines.push(format!("/MP{granted}"));
    }
    if lease.launcher().wine {
        rsp_lines.push("/cgthreads1".to_string());
    }
    rsp_lines.extend(kept_flags);
    if !has_debug_info_flag(flags) {
        rsp_lines.push("/Z7".to_string());
    }
    if let Some(ref extra) = pch_args {
        for a in extra {
            rsp_lines.push(quote_rsp_arg(a));
        }
    }
    for dir in &all_includes {
        rsp_lines.push(quote_rsp_arg(&format!(
            "/I{}",
            native_with(dir, cfg!(windows))
        )));
    }
    let mut fo = format!("/Fo{}", native_with(&batch_dir, cfg!(windows)));
    if !fo.ends_with('\\') {
        fo.push('\\');
    }
    rsp_lines.push(quote_rsp_arg(&fo));
    for &(idx, _) in &pending {
        rsp_lines.push(quote_rsp_arg(&native_with(
            &requests[idx].source,
            cfg!(windows),
        )));
    }
    let rsp_path = batch_dir.join("micro.rsp");
    let _ = std::fs::write(&rsp_path, rsp_lines.join("\n") + "\n");
    let arg = format!("@{}", native_with(&rsp_path, cfg!(windows)));
    let _ = run_tool_with_timeout(
        lease.launcher(),
        "cl.exe",
        &[arg],
        &batch_dir,
        Duration::from_secs(180),
    );
    drop(lease);
    drop(permit);

    let mut missed = Vec::new();
    for (idx, key_opt) in pending {
        let stem = requests[idx]
            .source
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        let obj = batch_dir.join(format!("{stem}.obj"));
        if obj.is_file() {
            if let Some(ref key) = key_opt {
                store_obj_cache(&obj, key);
                if let Ok(cached) = obj_cache_path(key)
                    && cached.is_file()
                {
                    results[idx] = Some((Some(cached), String::new()));
                    continue;
                }
            }
            let dest = build.join(format!(
                "{}.{}.{idx}.obj",
                requests[idx].stem_name,
                std::process::id()
            ));
            if std::fs::rename(&obj, &dest).is_ok() || std::fs::copy(&obj, &dest).is_ok() {
                results[idx] = Some((Some(dest), String::new()));
                continue;
            }
        }
        missed.push(idx);
    }
    let _ = std::fs::remove_dir_all(&batch_dir);

    // Solo-compile any failing candidate so callers receive exact per-file diagnostics.
    for idx in missed {
        let r = &requests[idx];
        results[idx] = Some(compile_unit(
            &r.source,
            includes,
            flags,
            Some(&r.stem_name),
        )?);
    }

    Ok(results
        .into_iter()
        .map(|r| r.unwrap_or((None, String::new())))
        .collect())
}
