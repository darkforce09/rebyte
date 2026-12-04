//! Content-addressed MSVC precompiled header (`/Yc` / `/Yu` / `/Fp`) cache for `engine/engine.h`.
//!
//! Opt-in via `REBYTE_USE_PCH=1`. Stores built `.pch` artifacts under
//! `.rebyte/cache/pch/` keyed by `SHA256(compiler_stamp + flags + engine.h)`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use sha2::{Digest, Sha256};

use super::super::toolset::compile_arguments::{
    has_debug_info_flag, native_with, split_flag_includes,
};
use super::super::wine::run_tool::run_tool_with;
use super::super::wine::wine_shards::acquire_sharded_launcher;
use super::object_cache::compiler_stamp;
use rebyte_core::workspace as paths;

const PCH_HEADER_REL: &str = "engine/engine.h";

fn pch_build_lock(key: &str) -> Arc<Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = OnceLock::new();
    let map = LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    Arc::clone(
        guard
            .entry(key.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(()))),
    )
}

/// Computes the deterministic content-addressed PCH cache key for `(flags, engine.h)`.
pub fn pch_cache_key(flags: &str, engine_header_bytes: &[u8], stamp: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"rebyte-pch-v1\0");
    hasher.update(stamp.as_bytes());
    hasher.update(b"\0");
    hasher.update(flags.as_bytes());
    hasher.update(b"\0");
    hasher.update(engine_header_bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(32);
    for b in &digest[..16] {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

/// Ensures the shared `engine/engine.h` PCH exists for `(flags, includes)` when
/// `REBYTE_USE_PCH=1` is active, returning the extra `cl.exe` flags (`/FI`, `/Yu`, `/Fp`)
/// or `None` when disabled or unavailable.
pub fn maybe_pch_flags(includes: &[PathBuf], flags: &str, windows: bool) -> Option<Vec<String>> {
    let root = paths::root().ok()?;
    if !rebyte_core::config::effective_use_pch(&root) {
        return None;
    }
    let engine_header = paths::engine_shared_header(&root);
    let header_bytes = std::fs::read(&engine_header).ok()?;
    let stamp = compiler_stamp()?;
    let key = pch_cache_key(flags, &header_bytes, &stamp);
    let pch_dir = paths::pch_cache_dir().ok()?;
    let pch_path = pch_dir.join(format!("engine_{key}.pch"));

    if !pch_path.is_file() {
        let lock = pch_build_lock(&key);
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        if !pch_path.is_file()
            && !build_pch(&root, &pch_dir, &pch_path, &key, includes, flags, windows)
        {
            return None;
        }
    }
    Some(vec![
        format!("/FI{PCH_HEADER_REL}"),
        format!("/Yu{PCH_HEADER_REL}"),
        format!("/Fp{}", native_with(&pch_path, windows)),
    ])
}

fn build_pch(
    root: &Path,
    pch_dir: &Path,
    pch_path: &Path,
    key: &str,
    includes: &[PathBuf],
    flags: &str,
    windows: bool,
) -> bool {
    if std::fs::create_dir_all(pch_dir).is_err() {
        return false;
    }
    let pid = std::process::id();
    let stub_cpp = pch_dir.join(format!("stub_{key}.{pid}.cpp"));
    let stub_obj = pch_dir.join(format!("stub_{key}.{pid}.obj"));
    let tmp_pch = pch_dir.join(format!("engine_{key}.tmp.{pid}.pch"));
    if std::fs::write(&stub_cpp, format!("#include \"{PCH_HEADER_REL}\"\n")).is_err() {
        return false;
    }
    let engine = paths::engine_dir(root);
    let (kept_flags, flag_includes) = split_flag_includes(flags, Some(&engine));
    let Ok(_permit) =
        crate::runtime::slot_scheduler::acquire_compile(1, "pch_build", PCH_HEADER_REL)
    else {
        let _ = std::fs::remove_file(&stub_cpp);
        return false;
    };
    let lease = match acquire_sharded_launcher() {
        Ok(l) => l,
        Err(_) => {
            let _ = std::fs::remove_file(&stub_cpp);
            return false;
        }
    };
    let mut args = vec!["/nologo".to_string(), "/c".to_string()];
    args.extend(kept_flags);
    if !has_debug_info_flag(flags) {
        args.push("/Z7".to_string());
    }
    if lease.launcher().wine {
        args.push("/cgthreads1".to_string());
    }
    let engine_inc = paths::engine_include_dir(root);
    args.push(format!("/I{}", native_with(&engine_inc, windows)));
    for dir in includes.iter().chain(flag_includes.iter()) {
        if dir != &engine_inc {
            args.push(format!("/I{}", native_with(dir, windows)));
        }
    }
    args.push(format!("/Yc{PCH_HEADER_REL}"));
    args.push(format!("/Fp{}", native_with(&tmp_pch, windows)));
    args.push(format!("/Fo{}", native_with(&stub_obj, windows)));
    args.push(native_with(&stub_cpp, windows));

    let ok = run_tool_with(lease.launcher(), "cl.exe", &args, pch_dir)
        .is_ok_and(|out| out.status.success() && tmp_pch.is_file());
    let _ = std::fs::remove_file(&stub_cpp);
    let _ = std::fs::remove_file(&stub_obj);
    if ok {
        if std::fs::rename(&tmp_pch, pch_path).is_err() {
            let _ = std::fs::copy(&tmp_pch, pch_path);
            let _ = std::fs::remove_file(&tmp_pch);
        }
        pch_path.is_file()
    } else {
        let _ = std::fs::remove_file(&tmp_pch);
        false
    }
}
