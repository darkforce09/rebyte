//! Workspace crate discovery under `crates/` and `tools/`.

use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use super::cargo_manifest::{self, CrateManifest, WorkspaceManifest};
use super::{Finding, LawOutcome, Severity, Verdict};

#[derive(Debug, Clone)]
pub(crate) struct DiscoveredCrate {
    pub(crate) rel_dir: String,
    pub(crate) dir: PathBuf,
    pub(crate) manifest_path: PathBuf,
    pub(crate) folder_name: String,
    pub(crate) manifest: CrateManifest,
}

fn walk_zone(
    root: &Path,
    zone_dir: &Path,
    max_depth: usize,
    law: &'static str,
    out: &mut Vec<DiscoveredCrate>,
) -> Result<(), LawOutcome> {
    for entry in WalkDir::new(zone_dir)
        .min_depth(2)
        .max_depth(max_depth)
        .sort_by_file_name()
        .into_iter()
        .filter_map(Result::ok)
    {
        if entry.file_name() == "Cargo.toml" && entry.file_type().is_file() {
            let manifest_path = entry.path().to_path_buf();
            let dir = manifest_path
                .parent()
                .expect("Cargo.toml has parent")
                .to_path_buf();
            let rel_dir = dir
                .strip_prefix(root)
                .expect("under root")
                .to_string_lossy()
                .replace('\\', "/");
            let folder_name = dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let parsed = cargo_manifest::parse_crate(&manifest_path).map_err(|msg| LawOutcome {
                law,
                verdict: Verdict::NotRun,
                summary: msg.clone(),
                findings: vec![Finding {
                    law,
                    severity: Severity::Error,
                    path: Some(manifest_path.clone()),
                    line: None,
                    message: msg,
                }],
            })?;
            out.push(DiscoveredCrate {
                rel_dir,
                dir,
                manifest_path,
                folder_name,
                manifest: parsed,
            });
        }
    }
    Ok(())
}

pub(crate) fn discover_crates(
    root: &Path,
    law: &'static str,
) -> Result<(WorkspaceManifest, Vec<DiscoveredCrate>), LawOutcome> {
    let ws_path = root.join("Cargo.toml");
    let ws = cargo_manifest::parse_workspace(&ws_path).map_err(|msg| LawOutcome {
        law,
        verdict: Verdict::NotRun,
        summary: msg.clone(),
        findings: vec![Finding {
            law,
            severity: Severity::Error,
            path: Some(ws_path),
            line: None,
            message: msg,
        }],
    })?;
    let crates_root = root.join("crates");
    if !crates_root.is_dir() {
        let msg = format!("missing crates directory: {}", crates_root.display());
        return Err(LawOutcome {
            law,
            verdict: Verdict::NotRun,
            summary: msg.clone(),
            findings: vec![Finding {
                law,
                severity: Severity::Error,
                path: Some(crates_root),
                line: None,
                message: msg,
            }],
        });
    }

    let mut crates = Vec::new();
    // Depth 4 intentionally catches any forbidden nested `crates/<category>/<name>` layout.
    walk_zone(root, &crates_root, 4, law, &mut crates)?;
    let tools_root = root.join("tools");
    if tools_root.is_dir() {
        walk_zone(root, &tools_root, 3, law, &mut crates)?;
    }
    crates.sort_by(|a, b| a.rel_dir.cmp(&b.rel_dir));
    Ok((ws, crates))
}

pub(super) fn member_matches(pattern: &str, rel_dir: &str) -> bool {
    let norm = pattern.trim_end_matches('/');
    if let Some(prefix) = norm.strip_suffix("/*") {
        if let Some(rest) = rel_dir.strip_prefix(prefix)
            && let Some(child) = rest.strip_prefix('/')
        {
            return !child.is_empty() && !child.contains('/');
        }
        false
    } else {
        norm == rel_dir
    }
}
