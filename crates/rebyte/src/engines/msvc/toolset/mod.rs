//! Pinned MSVC compiler toolset lookup, `cl.exe` argument formatting, version banners,
//! `undname.exe` demangling, and compiler diagnostic hints.

pub(in crate::engines::msvc) mod compile_arguments;
mod demangle;
pub mod error_hints;
mod version;

use std::path::{Path, PathBuf};

use rebyte_core::project;
use rebyte_core::workspace as paths;

use crate::Error;

pub use compile_arguments::{
    compile_arguments, msvc_system_include_dirs, native, native_with, split_flag_includes,
};
pub use demangle::{
    demangle, demangle_at, flush_undnames_db, load_undnames_db, parse_undname_output,
    reset_undname_cache_for_test,
};
pub use error_hints::{compiler_error_hints, compiler_error_hints_with_source};
pub use version::{parse_version, version, version_at};

/// Default compiler flags for engine translation units.
pub const FLAGS: &str = "/O2 /GS- /fp:fast";

/// Returns the configured MSVC toolset version folder name for `root`.
pub fn toolset_for(root: &Path) -> String {
    project::load_for_or_default(root).compiler.toolset.clone()
}

/// Returns the configured default compiler flags for `root`.
pub fn default_flags_for(root: &Path) -> String {
    project::load_for_or_default(root).compiler.flags.clone()
}

/// Returns the MSVC host-x64 compiler binary folder for the active repository root.
pub fn compiler_bin() -> Result<PathBuf, Error> {
    Ok(compiler_bin_for(&paths::root()?))
}

/// Returns the MSVC host-x64 compiler binary folder for `root`.
pub fn compiler_bin_for(root: &Path) -> PathBuf {
    let toolset = toolset_for(root);
    paths::msvc_dir_for(root)
        .join("VC")
        .join("Tools")
        .join("MSVC")
        .join(toolset)
        .join("bin")
        .join("HostX64")
        .join("x64")
}
