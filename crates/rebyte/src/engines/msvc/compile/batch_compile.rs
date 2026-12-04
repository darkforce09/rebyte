//! Single-file and batched `/MP` compilation backed by the content-addressed object cache.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rayon::prelude::*;

use super::super::toolset::compile_arguments::{
    compile_arguments, has_debug_info_flag, native_with, split_flag_includes,
};
use super::super::wine::run_tool::{run_tool_with, run_tool_with_timeout};
use super::super::wine::wine_shards::acquire_sharded_launcher;
use super::object_cache::{
    compiler_stamp, obj_cache_key, obj_cache_key_inner, obj_cache_path,
    partition_stem_unique_batches, quote_rsp_arg, store_obj_cache, system_include_stamp,
};
use super::pch::maybe_pch_flags;
use crate::runtime::slot_scheduler as scheduler;
use rebyte_core::workspace as paths;

/// Pre-compiles uncached `.cpp` files into the content-addressed `.obj` cache using
/// batched `cl.exe /MP` invocations. Files that fail to compile leave no cached
/// `.obj` so individual [`compile_unit`] calls reproduce their exact error logs.
pub fn compile_batch_cached(
    sources: &[PathBuf],
    includes: &[PathBuf],
    flags: &str,
    mp_workers: usize,
) -> Result<usize, crate::Error> {
    static BATCH_SEQ: AtomicU64 = AtomicU64::new(0);
    if sources.len() <= 1 {
        return Ok(0);
    }
    let Some(stamp) = compiler_stamp() else {
        return Ok(0);
    };
    let engine = paths::root().ok().map(|root| paths::engine_dir(&root));
    let (kept_flags, flag_includes) = split_flag_includes(flags, engine.as_deref());
    let mut all_includes = includes.to_vec();
    all_includes.extend(flag_includes);
    let sys_stamp = system_include_stamp();
    let sys_opt = (!sys_stamp.is_empty()).then_some(sys_stamp.as_str());
    let keyed: Vec<(PathBuf, String)> = sources
        .par_iter()
        .filter(|path| path.is_file())
        .filter_map(|path| {
            let key = obj_cache_key_inner(path, &all_includes, flags, &stamp, sys_opt)?;
            let cached = obj_cache_path(&key).ok()?;
            if cached.is_file() {
                return None;
            }
            Some((path.clone(), key))
        })
        .collect();
    // Deduplicate identical cache keys so we never compile the exact same input twice.
    let mut seen_keys = HashSet::with_capacity(keyed.len());
    let misses: Vec<(PathBuf, String)> = keyed
        .into_iter()
        .filter(|(_, key)| seen_keys.insert(key.clone()))
        .collect();
    if misses.len() <= 1 {
        return Ok(0);
    }
    let build = paths::compile_tmp_dir()?;
    std::fs::create_dir_all(&build).map_err(|source_err| crate::Error::Read {
        path: build.clone(),
        source: source_err,
    })?;
    let pch_args = maybe_pch_flags(&all_includes, flags, cfg!(windows));
    let max_slots = scheduler::global().max_compile_slots();
    let requested_mp = mp_workers.clamp(1, max_slots);
    let batches = partition_stem_unique_batches(misses, 48);
    let mut compiled = 0usize;
    for batch in batches {
        if rebyte_core::job_context::is_stop_requested() {
            break;
        }
        let seq = BATCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let batch_dir = build.join(format!("mp_batch_{}_{}", std::process::id(), seq));
        std::fs::create_dir_all(&batch_dir).map_err(|source_err| crate::Error::Read {
            path: batch_dir.clone(),
            source: source_err,
        })?;
        // Acquire global compile permits first, then write `/MP<granted>` so `cl.exe`
        // never spawns more workers than permitted.
        let batch_label = format!("batch_{}", batch.len());
        let first_src = batch[0].0.to_string_lossy().into_owned();
        let permit = scheduler::acquire_compile(requested_mp, &batch_label, &first_src)?;
        let granted_mp = permit.slots();
        let lease = acquire_sharded_launcher()?;
        let launcher = lease.launcher();
        let mut rsp_lines: Vec<String> = Vec::with_capacity(batch.len() + all_includes.len() + 16);
        rsp_lines.push("/nologo".to_string());
        rsp_lines.push("/c".to_string());
        if granted_mp > 1 {
            rsp_lines.push(format!("/MP{granted_mp}"));
        }
        if launcher.wine {
            rsp_lines.push("/cgthreads1".to_string());
        }
        rsp_lines.extend(kept_flags.iter().cloned());
        if !has_debug_info_flag(flags) {
            rsp_lines.push("/Z7".to_string());
        }
        if let Some(ref extra) = pch_args {
            for a in extra {
                rsp_lines.push(quote_rsp_arg(a));
            }
        }
        for folder in &all_includes {
            rsp_lines.push(quote_rsp_arg(&format!(
                "/I{}",
                native_with(folder, cfg!(windows))
            )));
        }
        let mut fo = format!("/Fo{}", native_with(&batch_dir, cfg!(windows)));
        if !fo.ends_with('\\') {
            fo.push('\\');
        }
        rsp_lines.push(quote_rsp_arg(&fo));
        for (source, _) in &batch {
            rsp_lines.push(quote_rsp_arg(&native_with(source, cfg!(windows))));
        }
        let rsp_path = batch_dir.join("args.rsp");
        let write_res = std::fs::write(&rsp_path, rsp_lines.join("\n") + "\n");
        if write_res.is_ok() {
            let arg = format!("@{}", native_with(&rsp_path, cfg!(windows)));
            if run_tool_with_timeout(
                launcher,
                "cl.exe",
                &[arg],
                &batch_dir,
                Duration::from_secs(300),
            )
            .is_ok()
            {
                for (source, key) in &batch {
                    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
                    let obj = batch_dir.join(format!("{stem}.obj"));
                    if obj.is_file() {
                        store_obj_cache(&obj, key);
                        compiled += 1;
                    }
                }
            }
        }
        drop(lease);
        drop(permit);
        let _ = std::fs::remove_dir_all(&batch_dir);
    }
    Ok(compiled)
}

/// Removes a scratch `.obj` file if (and only if) it resides under `.rebyte/tmp/compile/`,
/// leaving `.rebyte/cache/objs/` entries untouched.
pub fn cleanup_scratch_obj(path: &Path) {
    let Ok(compile_dir) = paths::compile_tmp_dir() else {
        return;
    };
    let canon_dir = paths::resolve_path(&compile_dir);
    let canon_path = paths::resolve_path(path);
    if canon_path.starts_with(&canon_dir) {
        let _ = std::fs::remove_file(path);
    }
}

/// Compiles one translation unit to an object file in `.rebyte/tmp/compile/`; returns it
/// and the compiler's output. Holds one global compile permit for the run.
pub fn compile_unit(
    source: &Path,
    includes: &[PathBuf],
    flags: &str,
    name: Option<&str>,
) -> Result<(Option<PathBuf>, String), crate::Error> {
    let cache_key = obj_cache_key(source, includes, flags);
    if let Some(key) = &cache_key
        && let Ok(cached) = obj_cache_path(key)
        && cached.is_file()
    {
        return Ok((Some(cached), String::new()));
    }
    let build = paths::compile_tmp_dir()?;
    std::fs::create_dir_all(&build).map_err(|source_err| crate::Error::Read {
        path: build.clone(),
        source: source_err,
    })?;
    let stem = name.map(str::to_string).unwrap_or_else(|| {
        source
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    });
    static UNIT_SEQ: AtomicU64 = AtomicU64::new(0);
    let unique_stem = format!(
        "{stem}.{}.{}",
        std::process::id(),
        UNIT_SEQ.fetch_add(1, Ordering::Relaxed)
    );
    let obj_name = format!("{unique_stem}.obj");
    let obj = build.join(&obj_name);
    let _ = std::fs::remove_file(&obj);
    let pch_args = maybe_pch_flags(includes, flags, cfg!(windows));
    let output_res = {
        let src_str = source.to_string_lossy().into_owned();
        let _permit = scheduler::acquire_compile(1, &stem, &src_str)?;
        let lease = acquire_sharded_launcher()?;
        let launcher = lease.launcher();
        let mut arguments = compile_arguments(
            source,
            includes,
            flags,
            &obj_name,
            launcher.wine,
            cfg!(windows),
        );
        if let Some(pch_args) = pch_args
            && let Some(src_arg) = arguments.pop()
        {
            arguments.extend(pch_args);
            arguments.push(src_arg);
        }
        run_tool_with(launcher, "cl.exe", &arguments, &build)
    };
    let output = match output_res {
        Ok(output) => output,
        Err(error) => {
            let _ = std::fs::remove_file(&obj);
            return Err(error);
        }
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if output.status.success() && obj.exists() {
        if let Some(key) = &cache_key {
            store_obj_cache(&obj, key);
            if let Ok(cached) = obj_cache_path(key)
                && cached.is_file()
            {
                let _ = std::fs::remove_file(&obj);
                return Ok((Some(cached), text));
            }
        }
        Ok((Some(obj), text))
    } else {
        let _ = std::fs::remove_file(&obj);
        Ok((None, text))
    }
}
