//! Builds the proxy `c2.dll` from `/native/c2trace/` with the pinned MSVC tools.
//!
//! No C runtime is linked (`/NODEFAULTLIB /ENTRY:DllMain`): the pinned Windows SDK ships no
//! `kernel32.lib`, so `lib.exe /def:` generates import libraries for `c2_real.dll`, `kernel32.dll`
//! and `vcruntime140.dll` (which supplies `__C_specific_handler` for the SEH-guarded reads).

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::Staging;
use crate::Error;
use crate::engines::msvc;

/// Native source files, in hashing order.
pub const NATIVE_SOURCES: [&str; 7] = [
    "c2_proxy.c",
    "c2_proxy.h",
    "c2_proxy.asm",
    "c2.def",
    "c2_real.def",
    "kernel32.def",
    "vcruntime140.def",
];

const IMPORT_LIBRARIES: [&str; 3] = ["c2_real", "kernel32", "vcruntime140"];

/// `/native/c2trace/` of the checkout at `root`.
pub fn native_dir(root: &Path) -> PathBuf {
    root.join("native").join("c2trace")
}

/// SHA-256 over the native sources (name, length and bytes of each, in [`NATIVE_SOURCES`] order).
pub fn native_source_hash(root: &Path) -> Result<String, Error> {
    let dir = native_dir(root);
    let mut hasher = Sha256::new();
    for name in NATIVE_SOURCES {
        let path = dir.join(name);
        let bytes = std::fs::read(&path).map_err(|source| Error::Read { path, source })?;
        hasher.update(name.as_bytes());
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
    }
    Ok(rebyte_core::workspace::hex_bytes(&hasher.finalize()))
}

fn run(
    launcher: &msvc::Launcher,
    bin: &Path,
    program: &str,
    arguments: Vec<String>,
    cwd: &Path,
) -> Result<(), Error> {
    let output = msvc::run_tool_in(
        launcher,
        bin,
        program,
        &arguments,
        cwd,
        std::time::Duration::from_secs(300),
    )?;
    if output.status.success() {
        Ok(())
    } else {
        Err(Error::Service(format!(
            "{program} failed building the c2 proxy:\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )))
    }
}

/// Builds the proxy into `staging.proxy_build` and installs it as the staged `c2.dll`.
pub fn build_proxy(root: &Path, staging: &Staging) -> Result<PathBuf, Error> {
    let launcher = msvc::launcher()?;
    let windows = !launcher.wine;
    let native = |path: &Path| msvc::native_with(path, windows);
    let tools = msvc::compiler_bin_for(root);
    let source = native_dir(root);
    let out = &staging.proxy_build;
    if out.exists() {
        std::fs::remove_dir_all(out).map_err(|source| Error::Io {
            op: "removing",
            path: out.clone(),
            source,
        })?;
    }
    std::fs::create_dir_all(out).map_err(|source| Error::Io {
        op: "creating",
        path: out.clone(),
        source,
    })?;

    for name in IMPORT_LIBRARIES {
        run(
            &launcher,
            &tools,
            "lib.exe",
            vec![
                "/nologo".into(),
                "/machine:x64".into(),
                format!("/def:{}", native(&source.join(format!("{name}.def")))),
                format!("/out:{}", native(&out.join(format!("{name}.lib")))),
            ],
            out,
        )?;
    }
    let asm_obj = out.join("c2_proxy_asm.obj");
    run(
        &launcher,
        &tools,
        "ml64.exe",
        vec![
            "/nologo".into(),
            "/c".into(),
            format!("/Fo{}", native(&asm_obj)),
            native(&source.join("c2_proxy.asm")),
        ],
        out,
    )?;
    let c_obj = out.join("c2_proxy.obj");
    run(
        &launcher,
        &tools,
        "cl.exe",
        vec![
            "/nologo".into(),
            "/c".into(),
            "/O2".into(),
            "/GS-".into(),
            "/Gs65536".into(),
            "/W3".into(),
            "/WX".into(),
            format!("/Fo{}", native(&c_obj)),
            native(&source.join("c2_proxy.c")),
        ],
        out,
    )?;
    let dll = out.join("c2.dll");
    let mut link = vec![
        "/nologo".to_string(),
        "/DLL".into(),
        "/MACHINE:X64".into(),
        "/NODEFAULTLIB".into(),
        "/ENTRY:DllMain".into(),
        "/OPT:REF".into(),
        "/OPT:ICF".into(),
        format!("/DEF:{}", native(&source.join("c2.def"))),
        format!("/OUT:{}", native(&dll)),
        native(&c_obj),
        native(&asm_obj),
    ];
    link.extend(
        IMPORT_LIBRARIES
            .iter()
            .map(|name| native(&out.join(format!("{name}.lib")))),
    );
    run(&launcher, &tools, "link.exe", link, out)?;

    let installed = staging.proxy_dll();
    let partial = staging.bin.join("c2.dll.new");
    std::fs::copy(&dll, &partial).map_err(|source| Error::Io {
        op: "copying",
        path: dll.clone(),
        source,
    })?;
    std::fs::rename(&partial, &installed).map_err(|source| Error::Io {
        op: "installing",
        path: installed.clone(),
        source,
    })?;
    std::fs::write(&staging.proxy_stamp, native_source_hash(root)?).map_err(|source| {
        Error::Io {
            op: "writing",
            path: staging.proxy_stamp.clone(),
            source,
        }
    })?;
    Ok(installed)
}
