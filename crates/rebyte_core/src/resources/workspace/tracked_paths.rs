//! Git-tracked `/engine/` and `/documentation/` path helpers.

use std::path::{Path, PathBuf};

/// Returns `<root>/engine`.
pub fn engine_dir(root: &Path) -> PathBuf {
    root.join("engine")
}

/// Returns `<root>/engine/src`.
pub fn engine_src_dir(root: &Path) -> PathBuf {
    engine_dir(root).join("src")
}

/// Returns `<root>/engine/include`.
pub fn engine_include_dir(root: &Path) -> PathBuf {
    engine_dir(root).join("include")
}

/// Returns `<root>/engine/include/engine/engine.h`.
pub fn engine_shared_header(root: &Path) -> PathBuf {
    engine_include_dir(root).join("engine").join("engine.h")
}

/// Resolves a relative path stored in a unit row (`src/<area>/<Class>.cpp` or `engine/src/...`)
/// against `root`.
pub fn resolve_engine_path(root: &Path, relative: &str) -> PathBuf {
    let trimmed = relative.trim_start_matches("./");
    if trimmed.starts_with("engine/") || trimmed.starts_with("engine\\") {
        root.join(trimmed)
    } else {
        engine_dir(root).join(trimmed)
    }
}

/// Returns `<root>/documentation`.
pub fn documentation_dir(root: &Path) -> PathBuf {
    root.join("documentation")
}
