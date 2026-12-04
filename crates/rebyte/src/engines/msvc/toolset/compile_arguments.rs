//! Builds `cl.exe` command-line arguments, Windows/Wine paths, and system include directories.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use rebyte_core::workspace as paths;

/// Converts `path` to the format expected by the MSVC compiler (mapping Unix root to `Z:` under Wine).
pub fn native(path: &Path) -> String {
    native_with(path, cfg!(windows))
}

/// Converts `path` for native Windows (`windows = true`) or Wine `Z:` drive paths (`windows = false`).
pub fn native_with(path: &Path, windows: bool) -> String {
    let resolved = paths::resolve_path(path);
    let text = resolved.to_string_lossy().into_owned();
    if windows {
        text
    } else {
        format!("Z:{}", text.replace('/', "\\"))
    }
}

/// System include directories from the pinned MSVC toolset and Windows SDK
/// (`.rebyte/tools/msvc/VC/Tools/MSVC/<ver>/include` plus `Windows Kits/10/Include/<ver>/{ucrt,shared,um,winrt}`).
pub fn msvc_system_include_dirs() -> Vec<PathBuf> {
    static CACHE: OnceLock<RwLock<HashMap<PathBuf, Vec<PathBuf>>>> = OnceLock::new();
    let rebyte_key = paths::rebyte_dir().ok();
    let cache = CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some(dir) = &rebyte_key
        && let Some(cached) = cache
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .get(dir)
    {
        return cached.clone();
    }

    let mut dirs = Vec::new();
    if let Ok(bin) = super::compiler_bin()
        && let Some(ver_dir) = bin.parent().and_then(Path::parent).and_then(Path::parent)
    {
        let vc_inc = ver_dir.join("include");
        if vc_inc.is_dir() {
            dirs.push(vc_inc);
        }
    }
    let kits_roots: Vec<PathBuf> = {
        let mut roots = Vec::new();
        if let Ok(msvc) = paths::msvc_dir() {
            roots.push(msvc.join("Windows Kits").join("10").join("Include"));
        }
        #[cfg(windows)]
        {
            roots.push(PathBuf::from(
                r"C:\Program Files (x86)\Windows Kits\10\Include",
            ));
        }
        roots
    };
    for kits_inc in kits_roots {
        if !kits_inc.is_dir() {
            continue;
        }
        let mut versions: Vec<PathBuf> = std::fs::read_dir(&kits_inc)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir() && path.join("ucrt").is_dir())
            .collect();
        versions.sort();
        if let Some(latest) = versions.pop() {
            for sub in ["ucrt", "shared", "um", "winrt"] {
                let candidate = latest.join(sub);
                if candidate.is_dir() {
                    dirs.push(candidate);
                }
            }
            break;
        }
    }
    // Only cache non-empty results so setup never pins an empty pre-install scan.
    if !dirs.is_empty()
        && let Some(dir) = rebyte_key
    {
        cache
            .write()
            .unwrap_or_else(|error| error.into_inner())
            .insert(dir, dirs.clone());
    }
    dirs
}

/// Splits `/I<dir>` / `-I<dir>` tokens out of `flags` into resolved include paths
/// (relative paths resolved against `root` when provided) plus the remaining flags.
pub fn split_flag_includes(flags: &str, root: Option<&Path>) -> (Vec<String>, Vec<PathBuf>) {
    let mut kept = Vec::new();
    let mut extra_includes = Vec::new();
    let mut tokens = flags.split_whitespace();
    while let Some(tok) = tokens.next() {
        let inc_arg = if let Some(rest) = tok.strip_prefix("/I").or_else(|| tok.strip_prefix("-I"))
        {
            if rest.is_empty() {
                tokens.next()
            } else {
                Some(rest)
            }
        } else {
            None
        };
        if let Some(raw) = inc_arg {
            let p = Path::new(raw);
            let resolved = if p.is_absolute() {
                p.to_path_buf()
            } else if let Some(r) = root {
                r.join(p)
            } else {
                p.to_path_buf()
            };
            extra_includes.push(resolved);
        } else {
            kept.push(tok.to_string());
        }
    }
    (kept, extra_includes)
}

/// Returns `true` when `flags` already specifies a CodeView/PDB debug-info switch.
pub(in crate::engines::msvc) fn has_debug_info_flag(flags: &str) -> bool {
    flags.split_whitespace().any(|tok| {
        matches!(
            tok,
            "/Z7" | "/Zi" | "/ZI" | "/Zd" | "-Z7" | "-Zi" | "-ZI" | "-Zd"
        )
    })
}

/// Builds the `cl.exe` argument list for compiling `source` to `obj_name`.
pub fn compile_arguments(
    source: &Path,
    includes: &[PathBuf],
    flags: &str,
    obj_name: &str,
    wine: bool,
    windows: bool,
) -> Vec<String> {
    let engine = paths::root().ok().map(|root| paths::engine_dir(&root));
    let (kept_flags, flag_includes) = split_flag_includes(flags, engine.as_deref());
    let mut arguments = vec!["/nologo".to_string(), "/c".to_string()];
    arguments.extend(kept_flags);
    // Emit embedded CodeView `.debug$S`/`.debug$T` call-site records without
    // touching codegen or creating shared `.pdb` lock contention under `/MP`.
    if !has_debug_info_flag(flags) {
        arguments.push("/Z7".to_string());
    }
    if wine {
        arguments.push("/cgthreads1".to_string());
    }
    for folder in includes.iter().chain(flag_includes.iter()) {
        arguments.push(format!("/I{}", native_with(folder, windows)));
    }
    arguments.push(format!("/Fo{obj_name}"));
    arguments.push(native_with(source, windows));
    arguments
}
