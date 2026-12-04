//! Mandatory Kuna decompiler provisioning for `rebyte setup`.
//!
//! Builds Kuna at [`KUNA_COMMIT`] (the packages `kuna-slacomp` and `kuna-cli`, whose binaries are
//! `slacomp` and `kuna`), compiles ONLY the x86 SLEIGH specs
//! (`specs/Ghidra/Processors/x86`), and stages `<main>/.rebyte/tools/kuna/{kuna[.exe],specs/,.commit}`
//! plus `<main>/.rebyte/cache/kuna/` (strictly satisfying Law 4).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use rebyte_core::job_context::emit_stdout;
use rebyte_core::workspace as paths;

use crate::engines::kuna::{KUNA_COMMIT, KUNA_URL, require_kuna_for};

#[cfg(windows)]
const KUNA_BIN_NAME: &str = "kuna.exe";
#[cfg(not(windows))]
const KUNA_BIN_NAME: &str = "kuna";

#[cfg(windows)]
const SLACOMP_BIN_NAME: &str = "slacomp.exe";
#[cfg(not(windows))]
const SLACOMP_BIN_NAME: &str = "slacomp";

fn run_checked(
    program: impl AsRef<OsStr>,
    args: &[&OsStr],
    cwd: Option<&Path>,
    envs: &[(&str, &OsStr)],
) -> Result<(), crate::Error> {
    let program = program.as_ref();
    let mut cmd = Command::new(program);
    cmd.args(args);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let status = cmd.status().map_err(|error| {
        crate::Error::Service(format!("running {}: {error}", program.to_string_lossy()))
    })?;
    if status.success() {
        Ok(())
    } else {
        Err(crate::Error::Service(format!(
            "{} failed (exit {})",
            program.to_string_lossy(),
            status.code().unwrap_or(-1)
        )))
    }
}

fn locate_or_clone_kuna_src(
    root: &Path,
    explicit_src: Option<&Path>,
) -> Result<PathBuf, crate::Error> {
    if let Some(src) = explicit_src {
        let resolved = paths::resolve_path(src);
        if resolved.join("decompiler").join("Cargo.toml").is_file() {
            return Ok(resolved);
        }
        return Err(crate::Error::Service(format!(
            "--kuna-src {} does not contain decompiler/Cargo.toml",
            resolved.display()
        )));
    }
    // Check sibling `../decomp_compare/kuna` or `../kuna` checkouts before cloning over network.
    if let Some(parent) = root.parent() {
        for cand in [
            parent.join("kuna"),
            parent.join("decomp_compare").join("kuna"),
        ] {
            if cand.join("decompiler").join("Cargo.toml").is_file() {
                return Ok(cand);
            }
        }
    }
    let clone_dir = paths::tmp_for(root).join("kuna-src");
    if !clone_dir.join("decompiler").join("Cargo.toml").is_file() {
        emit_stdout(format!(
            "cloning Kuna ({KUNA_URL}) into {}",
            clone_dir.display()
        ));
        run_checked(
            "git",
            &[
                OsStr::new("clone"),
                OsStr::new("--quiet"),
                OsStr::new(KUNA_URL),
                clone_dir.as_os_str(),
            ],
            None,
            &[],
        )?;
    }
    run_checked(
        "git",
        &[
            OsStr::new("-C"),
            clone_dir.as_os_str(),
            OsStr::new("checkout"),
            OsStr::new("--quiet"),
            OsStr::new(KUNA_COMMIT),
        ],
        None,
        &[],
    )?;
    Ok(clone_dir)
}

fn copy_compiled_x86_specs(src_x86: &Path, dst_x86: &Path) -> Result<usize, crate::Error> {
    std::fs::create_dir_all(dst_x86).map_err(|source| crate::Error::Io {
        op: "creating kuna x86 specs dir",
        path: dst_x86.to_path_buf(),
        source,
    })?;
    let mut copied = 0usize;
    let entries = std::fs::read_dir(src_x86).map_err(|source| crate::Error::Io {
        op: "reading kuna x86 specs dir",
        path: src_x86.to_path_buf(),
        source,
    })?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name() else {
            continue;
        };
        let dst = dst_x86.join(name);
        if path.is_dir() {
            copied += copy_compiled_x86_specs(&path, &dst)?;
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if matches!(ext, "slaspec" | "sinc" | "lock") {
            continue;
        }
        std::fs::copy(&path, &dst).map_err(|source| crate::Error::Io {
            op: "staging kuna spec file",
            path: dst,
            source,
        })?;
        copied += 1;
    }
    Ok(copied)
}

/// Ensures the mandatory pinned Kuna binary and pre-compiled x86 `.sla` specs exist under
/// `<main>/.rebyte/tools/kuna/` (no-op when already staged at [`KUNA_COMMIT`]).
pub(super) fn ensure_kuna(root: &Path, kuna_src: Option<&Path>) -> Result<(), crate::Error> {
    let cache_dir = paths::kuna_cache_dir_for(root);
    std::fs::create_dir_all(&cache_dir).map_err(|source| crate::Error::Io {
        op: "creating kuna cache dir",
        path: cache_dir.clone(),
        source,
    })?;
    if require_kuna_for(root).is_ok() {
        emit_stdout(format!("ok    kuna ({KUNA_COMMIT})"));
        return Ok(());
    }
    let src_root = locate_or_clone_kuna_src(root, kuna_src)?;
    let decompiler_dir = src_root.join("decompiler");
    emit_stdout(format!(
        "building mandatory Kuna ({KUNA_COMMIT}) from {} (CARGO_BUILD_JOBS=4)...",
        src_root.display()
    ));
    run_checked(
        "cargo",
        &[
            OsStr::new("build"),
            OsStr::new("--release"),
            OsStr::new("-p"),
            OsStr::new("kuna-slacomp"),
            OsStr::new("-p"),
            OsStr::new("kuna-cli"),
        ],
        Some(&decompiler_dir),
        &[("CARGO_BUILD_JOBS", OsStr::new("4"))],
    )?;

    let release_dir = decompiler_dir.join("target").join("release");
    let slacomp_bin = release_dir.join(SLACOMP_BIN_NAME);
    let kuna_built = release_dir.join(KUNA_BIN_NAME);
    let src_x86 = src_root
        .join("specs")
        .join("Ghidra")
        .join("Processors")
        .join("x86");
    if !slacomp_bin.is_file() || !kuna_built.is_file() {
        return Err(crate::Error::Service(format!(
            "Kuna release build did not produce {} and {}",
            slacomp_bin.display(),
            kuna_built.display()
        )));
    }
    emit_stdout("compiling Kuna x86 SLEIGH specs...");
    run_checked(
        &slacomp_bin,
        &[OsStr::new("-a"), src_x86.as_os_str()],
        Some(&src_root),
        &[],
    )?;

    let kuna_dir = paths::kuna_dir_for(root);
    let dst_bin = paths::kuna_bin_for(root);
    let dst_x86 = paths::kuna_specs_dir_for(root)
        .join("Ghidra")
        .join("Processors")
        .join("x86");
    std::fs::create_dir_all(&kuna_dir).map_err(|source| crate::Error::Io {
        op: "creating kuna tools dir",
        path: kuna_dir.clone(),
        source,
    })?;
    std::fs::copy(&kuna_built, &dst_bin).map_err(|source| crate::Error::Io {
        op: "staging kuna binary",
        path: dst_bin.clone(),
        source,
    })?;
    let staged_files = copy_compiled_x86_specs(&src_x86, &dst_x86)?;
    let commit_path = paths::kuna_commit_path_for(root);
    std::fs::write(&commit_path, format!("{KUNA_COMMIT}\n")).map_err(|source| {
        crate::Error::Io {
            op: "writing kuna commit stamp",
            path: commit_path,
            source,
        }
    })?;
    require_kuna_for(root)?;
    emit_stdout(format!(
        "ok    kuna staged ({KUNA_COMMIT}, {staged_files} x86 spec files)"
    ));
    Ok(())
}
