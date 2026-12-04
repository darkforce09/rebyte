//! Prepares a clone: `.rebyte/` layout, game/export discovery, pin checks, and machine config.
//!
//! MSVC rule: this crate verifies MSVC presence under `.rebyte/tools/msvc` against
//! the `pin.set` pins in the operation log. Only when the compiler is missing (and `--accept-msvc-license`
//! is given) may setup invoke the external `msvc-wine/vsdownload.py` downloader.
//!
//! Never create, delete, or overwrite anything under `.rebyte/bin/`.

mod kuna_setup;
mod migrate;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use rebyte_core::config;
use rebyte_core::job_context::emit_stdout;
use rebyte_core::project;
use rebyte_core::workspace as paths;
use sha2::{Digest as _, Sha256};

use crate::engines::msvc;

/// Upstream repository URL for `msvc-wine`'s compiler download script.
pub const MSVC_WINE_URL: &str = "https://github.com/mstorsjo/msvc-wine.git";
/// Pinned `msvc-wine` commit used when downloading MSVC 14.43.
pub const MSVC_WINE_COMMIT: &str = "5dd115047b7ddcbb53cbc8b5b14163a20f4334fe";
/// Ghidra export tables hashed into the `export` SHA-256 pin.
pub const EXPORT_TABLES: [&str; 5] = [
    "callgraph-functions.tsv",
    "data-references.tsv",
    "rtti-classes.tsv",
    "rtti-tree.txt",
    "vtables.tsv",
];
/// Pinned MSVC compiler binaries verified against the pins in the operation log.
pub const COMPILER_FILES: [&str; 4] = ["cl.exe", "c1xx.dll", "c2.dll", "undname.exe"];

/// Options for `rebyte setup`.
#[derive(Debug, Clone, Default)]
pub struct SetupOptions {
    pub accept_msvc_license: bool,
    pub engine: Option<PathBuf>,
    pub export: Option<PathBuf>,
    pub owner: Option<String>,
    pub rebuild_export_db: bool,
    pub kuna_src: Option<PathBuf>,
}

/// The SHA-256 of the export: its tables and every .c file, in sorted path order,
/// path then bytes.
pub fn export_sha256(folder: &Path) -> Result<String, crate::Error> {
    let mut files: Vec<PathBuf> = EXPORT_TABLES.iter().map(|name| folder.join(name)).collect();
    // `folder.glob("*/*.c")`: one directory level, `.c` files only.
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries.flatten() {
            let dir = entry.path();
            if dir.is_dir()
                && let Ok(inner) = std::fs::read_dir(&dir)
            {
                for file in inner.flatten() {
                    let path = file.path();
                    if path.is_file() && path.extension().is_some_and(|ext| ext == "c") {
                        files.push(path);
                    }
                }
            }
        }
    }
    let mut keyed: Vec<(String, PathBuf)> = files
        .into_iter()
        .map(|path| {
            let relative = path
                .strip_prefix(folder)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            (relative, path)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    let mut digest = Sha256::new();
    for (relative, path) in keyed {
        digest.update(relative.as_bytes());
        digest.update(b"\0");
        let bytes = std::fs::read(&path).map_err(|source| crate::Error::Read {
            path: path.clone(),
            source,
        })?;
        digest.update(&bytes);
    }
    Ok(paths::hex_bytes(&digest.finalize()))
}

fn run_checked(
    program: impl AsRef<OsStr>,
    args: &[&OsStr],
    cwd: Option<&Path>,
) -> Result<(), crate::Error> {
    let program = program.as_ref();
    let mut command = std::process::Command::new(program);
    command.args(args);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    let status = command.status().map_err(|error| {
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

fn ensure_compiler(root: &Path, accepted: bool) -> Result<(), crate::Error> {
    let compiler_bin = msvc::toolset::compiler_bin_for(root);
    if compiler_bin.join("cl.exe").exists() {
        return Ok(());
    }
    if !accepted {
        return Err(crate::Error::Service(
            "the Microsoft compiler is not installed. Downloading it means accepting Microsoft's Visual Studio licence terms (https://go.microsoft.com/fwlink/?LinkId=2179911); if you do, run setup again with --accept-msvc-license".to_string(),
        ));
    }
    // Only the existing Python download flow; no Rust reimplementation.
    let scripts = paths::msvc_wine_dir_for(root);
    if !scripts.join("vsdownload.py").exists() {
        run_checked(
            "git",
            &[
                OsStr::new("clone"),
                OsStr::new("--quiet"),
                OsStr::new(MSVC_WINE_URL),
                scripts.as_os_str(),
            ],
            None,
        )?;
    }
    run_checked(
        "git",
        &[
            OsStr::new("-C"),
            scripts.as_os_str(),
            OsStr::new("checkout"),
            OsStr::new("--quiet"),
            OsStr::new(MSVC_WINE_COMMIT),
        ],
        None,
    )?;
    emit_stdout("downloading and unpacking MSVC 14.43 (about 390 MB, 1.3 GB unpacked)");
    let python = paths::which("python3")
        .or_else(|| paths::which("python"))
        .ok_or_else(|| {
            crate::Error::Service(
                "the Microsoft compiler download needs Python (vsdownload.py), but no python was found on PATH".to_string(),
            )
        })?;
    let vsdownload = scripts.join("vsdownload.py");
    let cache = paths::msvc_download_cache_dir_for(root);
    let dest = paths::msvc_dir_for(root);
    run_checked(
        &python,
        &[
            vsdownload.as_os_str(),
            OsStr::new("--accept-license"),
            OsStr::new("--major"),
            OsStr::new("17"),
            OsStr::new("--msvc-version"),
            OsStr::new("14.43"),
            OsStr::new("--architecture"),
            OsStr::new("x64"),
            OsStr::new("--host-arch"),
            OsStr::new("x64"),
            OsStr::new("--only-host"),
            OsStr::new("yes"),
            OsStr::new("--with-sdk"),
            OsStr::new("no"),
            OsStr::new("--with-asan"),
            OsStr::new("no"),
            OsStr::new("--with-atl"),
            OsStr::new("no"),
            OsStr::new("--with-dia"),
            OsStr::new("no"),
            OsStr::new("--cache"),
            cache.as_os_str(),
            OsStr::new("--dest"),
            dest.as_os_str(),
        ],
        None,
    )
}

/// Discovers the target executable and Ghidra export folder using flag, env, saved config, or sibling checkout.
pub fn discover_game(
    root: &Path,
    engine_flag: Option<&Path>,
    export_flag: Option<&Path>,
) -> Result<(String, String), crate::Error> {
    let env_cfg = config::env();
    let engine_str = env_cfg
        .engine_dir
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned());
    let export_str = env_cfg
        .export_dir
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned());
    discover_game_with_env(
        root,
        engine_flag,
        export_flag,
        engine_str.as_deref(),
        export_str.as_deref(),
    )
}

/// Discovers the target executable and Ghidra export folder with injectable environment values.
pub fn discover_game_with_env(
    root: &Path,
    engine_flag: Option<&Path>,
    export_flag: Option<&Path>,
    engine_env: Option<&str>,
    export_env: Option<&str>,
) -> Result<(String, String), crate::Error> {
    let manifest = project::load_for_or_default(root);
    let exe_name = manifest.target.executable.as_str();
    if exe_name.is_empty() {
        return Err(crate::Error::Service(
            "the project config is missing target.executable (`rebyte config set target.executable ...`)".to_string(),
        ));
    }
    let explicit_engine = engine_flag.map(Path::to_path_buf).or_else(|| {
        engine_env
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    });
    let explicit_export = export_flag.map(Path::to_path_buf).or_else(|| {
        export_env
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    });
    let known = if explicit_engine.is_none() || explicit_export.is_none() {
        Some(config::load_workstation(root)?)
    } else {
        None
    };
    let known_executable = known
        .as_ref()
        .and_then(|value| value.executable.as_deref())
        .filter(|value| !value.is_empty());
    let known_export = known
        .as_ref()
        .and_then(|value| value.export.as_deref())
        .filter(|value| !value.is_empty());
    let local_ws = root.join(".workstation");
    let local_ref = local_ws.join("reference");
    let sibling = match manifest.target.sibling_hint.as_deref() {
        Some(hint) if !hint.is_empty() => root
            .parent()
            .map(|parent| parent.join(hint).join(".workstation"))
            .unwrap_or_else(|| PathBuf::from(hint).join(".workstation")),
        _ => local_ws.clone(),
    };

    let engine_folder: PathBuf = if let Some(explicit) = explicit_engine {
        explicit
    } else if let Some(executable) = known_executable {
        Path::new(executable)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| sibling.join("engine"))
    } else if local_ref.join("engine").join(exe_name).is_file() {
        local_ref.join("engine")
    } else if local_ws.join("engine").join(exe_name).is_file() {
        local_ws.join("engine")
    } else {
        sibling.join("engine")
    };
    let export_rel = if manifest.target.export_subdir.is_empty() {
        PathBuf::from("decompiled")
    } else {
        PathBuf::from("decompiled").join(&manifest.target.export_subdir)
    };
    let export_folder: PathBuf = if let Some(explicit) = explicit_export {
        explicit
    } else if let Some(export) = known_export {
        PathBuf::from(export)
    } else if local_ref.join(&export_rel).join("functions.tsv").is_file() {
        local_ref.join(&export_rel)
    } else if local_ws.join(&export_rel).join("functions.tsv").is_file() {
        local_ws.join(&export_rel)
    } else {
        sibling.join(&export_rel)
    };

    let executable = paths::resolve_path(&engine_folder).join(exe_name);
    let export = paths::resolve_path(&export_folder);
    if !executable.is_file() {
        return Err(crate::Error::Service(format!(
            "no {exe_name} in {}: pass --engine <folder> (documentation/runbooks/workstation_setup.md says where the file comes from)",
            executable
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        )));
    }
    if !export.join("functions.tsv").is_file() {
        return Err(crate::Error::Service(format!(
            "no Ghidra export in {}: pass --export <folder> (documentation/runbooks/workstation_setup.md)",
            export.display()
        )));
    }
    Ok((
        executable.to_string_lossy().into_owned(),
        export.to_string_lossy().into_owned(),
    ))
}

/// Runs setup; returns the process exit code (0 ok, 2 pin mismatch).
pub fn run(options: &SetupOptions) -> Result<i32, crate::Error> {
    run_at(&paths::root()?, options)
}

/// Creates the self-contained `.rebyte/` directory tree
/// (`.rebyte/{config,db,tools,logs,run,cache,trials,tmp/{compile,call-cwd,http}}`),
/// never touching `.rebyte/bin/`.
pub(crate) fn ensure_rebyte_layout(root: &Path) -> Result<(), crate::Error> {
    for folder in [
        paths::rebyte_dir_for(root),
        paths::config_dir_for(root),
        paths::db_dir_for(root),
        paths::tools_dir_for(root),
        paths::logs_dir_for(root),
        paths::run_dir_for(root),
        paths::cache_for(root),
        paths::kuna_cache_dir_for(root),
        paths::trials_for(root),
        paths::tmp_for(root),
        paths::compile_tmp_dir_for(root),
        paths::call_cwd_dir_for(root),
        paths::http_tmp_dir_for(root),
    ] {
        std::fs::create_dir_all(&folder).map_err(|source| crate::Error::Io {
            op: "creating directory",
            path: folder.clone(),
            source,
        })?;
    }
    Ok(())
}

/// Runs workstation setup for `root`; returns exit code `0` on success or `2` on pin mismatch.
pub fn run_at(root: &Path, options: &SetupOptions) -> Result<i32, crate::Error> {
    ensure_rebyte_layout(root)?;
    migrate::migrate_legacy_config_files(root)?;
    migrate::migrate_legacy_toolchains(root);
    rebyte_core::db_access::ensure_rebyte_db_migrated(root)?;
    rebyte_core::db_access::ensure_trace_db_migrated(root)?;
    rebyte_core::db_access::ensure_export_db_migrated(root)?;
    ensure_compiler(root, options.accept_msvc_license)?;
    kuna_setup::ensure_kuna(root, options.kuna_src.as_deref())?;
    let disabled_vctip = msvc::neutralize_vctip(root);
    if disabled_vctip > 0 {
        emit_stdout(format!(
            "disabled {disabled_vctip} MSVC vctip.exe telemetry daemon(s) for Wine"
        ));
    }
    let manifest = project::load_for_or_default(root);
    let (executable, export) =
        discover_game(root, options.engine.as_deref(), options.export.as_deref())?;
    let pins = paths::pins_for(root)?;
    let compiler_bin = msvc::toolset::compiler_bin_for(root);
    // Insertion order matches Python's checks dict.
    let mut checks: Vec<(String, String)> = Vec::new();
    checks.push((
        manifest.target.executable.clone(),
        paths::sha256_file(Path::new(&executable))?,
    ));
    checks.push(("export".to_string(), export_sha256(Path::new(&export))?));
    for name in COMPILER_FILES {
        checks.push((
            name.to_string(),
            paths::sha256_file(&compiler_bin.join(name))?,
        ));
    }
    let mut wrong: Vec<String> = Vec::new();
    for (name, digest) in &checks {
        let expected = pins.get(name).ok_or_else(|| {
            crate::Error::Service(format!("the operation log has no pin for {name}"))
        })?;
        let ok = digest == expected;
        emit_stdout(format!("{} {}", if ok { "ok   " } else { "WRONG" }, name));
        if !ok {
            wrong.push(format!(
                "{name}: SHA-256 {digest}, the pinned digest is {expected}"
            ));
        }
    }
    if !wrong.is_empty() {
        emit_stdout(format!(
            "\nThis clone would count different functions or compile different code:\n  {}",
            wrong.join("\n  ")
        ));
        return Ok(2);
    }
    let mut ws_cfg = config::load_workstation(root).unwrap_or_default();
    ws_cfg.executable = Some(executable.clone());
    ws_cfg.export = Some(export.clone());
    if let Some(owner) = &options.owner {
        let trimmed = owner.trim();
        ws_cfg.owner = (!trimmed.is_empty()).then(|| trimmed.to_string());
    }
    config::save_workstation(root, &ws_cfg)?;
    if config::load_pipeline(root)?.is_none() {
        let path = config::save_pipeline(root, &crate::engines::llm::catalog::default_pipeline())?;
        emit_stdout(format!("ok    {} (default ladders)", path.display()));
    }
    let export_pin = pins.get("export").map(String::as_str).unwrap_or("");
    let export_db = rebyte_core::db_access::export_db_path_for(root);
    if options.rebuild_export_db || !rebyte_storage::ghidra_db_matches_pin(&export_db, export_pin)?
    {
        emit_stdout(format!(
            "building {} from Ghidra export...",
            export_db.display()
        ));
        let stats = rebyte_storage::build_ghidra_db(
            Path::new(&export),
            &export_db,
            export_pin,
            manifest.target.image_base,
        )?;
        let size_mb = std::fs::metadata(&export_db)
            .map(|m| m.len() as f64 / (1024.0 * 1024.0))
            .unwrap_or(0.0);
        emit_stdout(format!(
            "ok    analysis.db ({} functions, {} pseudo-C, {} callees, {} vtables/{} slots, {} RTTI, {} data refs, {} strings/{} refs, {} SQF, {} lambdas, {} fields, {:.1} MB)",
            stats.functions,
            stats.pseudo_c_attached,
            stats.callees,
            stats.vtables,
            stats.vtable_slots,
            stats.rtti_classes,
            stats.data_references,
            stats.strings,
            stats.string_refs,
            stats.sqf_commands,
            stats.rtti_lambdas,
            stats.extracted_fields,
            size_mb,
        ));
    } else {
        emit_stdout("ok    analysis.db (matches pinned export)");
    }
    let version = msvc::version_at(root)?;
    if version.is_empty() {
        return Err(crate::Error::Service(
            "compiler verification failed: cl.exe did not report an MSVC version banner"
                .to_string(),
        ));
    }
    emit_stdout(format!("compiler runs: cl {version}"));
    if paths::which("claude").is_none() {
        emit_stdout(
            "note: the `claude` command is not on PATH; `run` needs it (verify and status do not)",
        );
    }
    Ok(0)
}

#[cfg(test)]
mod tests;
