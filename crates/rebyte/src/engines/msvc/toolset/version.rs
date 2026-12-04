//! Queries and parses the compiler version banner reported by `cl.exe`.

use std::path::Path;

use super::super::wine::run_tool::{run_tool, run_tool_for_root};
use rebyte_core::workspace as paths;

/// Invokes `cl.exe` and extracts its three-part version string, or empty if unparseable.
pub fn version() -> Result<String, crate::Error> {
    let cwd = paths::rebyte_dir()?;
    let output = run_tool("cl.exe", &[], &cwd)?;
    Ok(parse_version(&String::from_utf8_lossy(&output.stderr)))
}

/// Invokes `cl.exe` against an explicit repository `root` and extracts its three-part version string.
pub fn version_at(root: &Path) -> Result<String, crate::Error> {
    let cwd = paths::rebyte_dir_for(root);
    let output = run_tool_for_root(root, "cl.exe", &[], &cwd)?;
    Ok(parse_version(&String::from_utf8_lossy(&output.stderr)))
}

/// Extracts `Version <major>.<minor>.<build>` from `cl.exe` stderr output, or empty if absent.
pub fn parse_version(stderr: &str) -> String {
    let Some(start) = stderr.find("Version ") else {
        return String::new();
    };
    let rest = &stderr[start + "Version ".len()..];
    let candidate: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let parts: Vec<&str> = candidate.split('.').collect();
    if parts.len() == 3 && parts.iter().all(|part| !part.is_empty()) {
        candidate
    } else {
        String::new()
    }
}
