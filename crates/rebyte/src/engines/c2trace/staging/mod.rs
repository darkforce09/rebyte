//! The traced toolchain: a private copy of the pinned `HostX64/x64` folder whose `c2.dll` is the
//! proxy and whose real back end is renamed `c2_real.dll`, plus the matching `c2.pdb`.
//!
//! Layout under `.rebyte/tools/c2trace/<first 16 hex of the c2.dll SHA-256>/`:
//! `bin/` (the copy), `c2.pdb`, `proxy/` (proxy build output) and `proxy.sha256` (hash of the
//! native sources the installed proxy was built from). The pinned toolset is never modified.

mod proxy_build;

use std::path::{Path, PathBuf};

pub use proxy_build::{NATIVE_SOURCES, build_proxy, native_dir, native_source_hash};

use crate::Error;
use crate::engines::c2trace::layout;
use crate::engines::msvc;
use rebyte_core::workspace as paths;

/// Paths of the traced toolchain for one `c2.dll` build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staging {
    /// `.rebyte/tools/c2trace/<id>/`.
    pub dir: PathBuf,
    /// Staged copy of the compiler bin folder.
    pub bin: PathBuf,
    /// Downloaded `c2.pdb`.
    pub pdb: PathBuf,
    /// Proxy build folder.
    pub proxy_build: PathBuf,
    /// Hash stamp of the native sources behind the installed proxy.
    pub proxy_stamp: PathBuf,
}

impl Staging {
    /// The staged `c2_real.dll` (Microsoft's unchanged back end).
    pub fn real_dll(&self) -> PathBuf {
        self.bin.join("c2_real.dll")
    }

    /// The installed proxy `c2.dll`.
    pub fn proxy_dll(&self) -> PathBuf {
        self.bin.join("c2.dll")
    }
}

/// Toolchain id: the first 16 hex digits of the expected `c2.dll` SHA-256.
pub fn toolchain_id() -> &'static str {
    &layout::C2_SHA256[..16]
}

/// Staging paths for the repository at `root`.
pub fn staging_for(root: &Path) -> Staging {
    let dir = paths::tools_dir_for(root)
        .join("c2trace")
        .join(toolchain_id());
    Staging {
        bin: dir.join("bin"),
        pdb: dir.join(layout::PDB_NAME),
        proxy_build: dir.join("proxy"),
        proxy_stamp: dir.join("proxy.sha256"),
        dir,
    }
}

/// The pinned compiler's own `c2.dll`.
pub fn pinned_c2(root: &Path) -> PathBuf {
    msvc::compiler_bin_for(root).join("c2.dll")
}

fn io<'a>(op: &'static str, path: &'a Path) -> impl FnOnce(std::io::Error) -> Error + 'a {
    move |source| Error::Io {
        op,
        path: path.to_path_buf(),
        source,
    }
}

/// Copies `from` into `to` recursively, following symbolic links so the copy holds real files.
pub fn copy_dereferenced(from: &Path, to: &Path) -> Result<u64, Error> {
    std::fs::create_dir_all(to).map_err(io("creating", to))?;
    let mut copied = 0;
    for entry in std::fs::read_dir(from).map_err(io("reading", from))? {
        let entry = entry.map_err(io("reading", from))?;
        let source = entry.path();
        let target = to.join(entry.file_name());
        let meta = std::fs::metadata(&source).map_err(io("reading", &source))?;
        if meta.is_dir() {
            copied += copy_dereferenced(&source, &target)?;
        } else {
            copied += std::fs::copy(&source, &target).map_err(io("copying", &source))?;
        }
    }
    Ok(copied)
}

/// Whether the staged `bin/` holds the expected `c2_real.dll`.
pub fn bin_is_staged(staging: &Staging) -> bool {
    staging.real_dll().is_file()
        && paths::sha256_file(&staging.real_dll()).ok().as_deref() == Some(layout::C2_SHA256)
}

/// Stages `bin/` from the pinned toolset. Returns `false` when it was already staged.
pub fn stage_bin(root: &Path, staging: &Staging) -> Result<bool, Error> {
    let pinned = pinned_c2(root);
    let pinned_sha = paths::sha256_file(&pinned)?;
    if pinned_sha != layout::C2_SHA256 {
        return Err(Error::Service(format!(
            "{} has SHA-256 {pinned_sha}; the tracer's addresses are only valid for {}",
            pinned.display(),
            layout::C2_SHA256
        )));
    }
    if bin_is_staged(staging) {
        return Ok(false);
    }
    if staging.bin.exists() {
        std::fs::remove_dir_all(&staging.bin).map_err(io("removing", &staging.bin))?;
    }
    let source = msvc::compiler_bin_for(root);
    copy_dereferenced(&source, &staging.bin)?;
    let staged_c2 = staging.bin.join("c2.dll");
    if paths::sha256_file(&staged_c2)? != layout::C2_SHA256 {
        return Err(Error::Service(format!(
            "copied {} does not match the pinned hash",
            staged_c2.display()
        )));
    }
    std::fs::rename(&staged_c2, staging.real_dll()).map_err(io("renaming", &staged_c2))?;
    let _ = std::fs::remove_file(&staging.proxy_stamp);
    Ok(true)
}

/// Whether the installed proxy was built from the current native sources.
pub fn proxy_is_current(root: &Path, staging: &Staging) -> Result<bool, Error> {
    if !staging.proxy_dll().is_file() {
        return Ok(false);
    }
    let stamp = std::fs::read_to_string(&staging.proxy_stamp).unwrap_or_default();
    Ok(stamp.trim() == native_source_hash(root)?)
}
