//! Dependency firewalls and workspace-wide banned-crate checks.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::crate_discovery::DiscoveredCrate;
use super::{Finding, Severity};

/// Canonical workspace crate names governed by the dependency firewalls.
pub(crate) const CRATE_STORAGE: &str = "rebyte_storage";
pub(crate) const CRATE_CORE: &str = "rebyte_core";
pub(crate) const CRATE_UI: &str = "rebyte_ui";
pub(crate) const CRATE_PEER: &str = "rebyte_peer";
pub(crate) const CRATE_APP: &str = "rebyte";
pub(crate) const TOOL_XTASK: &str = "xtask";
pub(crate) const TOOL_REPORT: &str = "rebyte_report";

/// External crates forbidden across the entire workspace (root manifest + every member).
pub(crate) const BANNED_WORKSPACE_DEPS: [&str; 6] =
    ["anyhow", "rkyv", "memmap2", "redb", "sqlite-vec", "notify"];

/// External crates forbidden specifically inside `tools/xtask`.
const BANNED_XTASK_EXT_DEPS: [&str; 9] = [
    "rusqlite",
    "iced",
    "iced-x86",
    "unicorn-engine",
    "capstone",
    "tokio",
    "rayon",
    "notify",
    "serde",
];

fn push_err(findings: &mut Vec<Finding>, law: &'static str, path: &Path, msg: String) {
    findings.push(Finding {
        law,
        severity: Severity::Error,
        path: Some(path.to_path_buf()),
        line: None,
        message: msg,
    });
}

fn flat_role_allows_internal(role: &str, dep: &str) -> bool {
    match role {
        "storage" => false,
        "core" => dep == CRATE_STORAGE,
        "ui" => matches!(dep, CRATE_STORAGE | CRATE_CORE),
        "net" => dep == CRATE_STORAGE,
        "app" => matches!(dep, CRATE_STORAGE | CRATE_CORE | CRATE_UI | CRATE_PEER),
        _ => false,
    }
}

fn transitive_workspace_deps(
    start: &str,
    by_name: &BTreeMap<String, &DiscoveredCrate>,
) -> BTreeSet<String> {
    let mut visited = BTreeSet::new();
    let mut stack = vec![start.to_string()];
    while let Some(curr) = stack.pop() {
        let Some(c) = by_name.get(&curr) else {
            continue;
        };
        for dep in c.manifest.deps.keys() {
            if by_name.contains_key(dep) && visited.insert(dep.clone()) {
                stack.push(dep.clone());
            }
        }
    }
    visited
}

pub(crate) fn check_crate_dependencies(
    law: &'static str,
    c: &DiscoveredCrate,
    by_name: &BTreeMap<String, &DiscoveredCrate>,
    findings: &mut Vec<Finding>,
) {
    let Some(pkg_name) = c.manifest.name.as_deref() else {
        return;
    };
    let in_tools = c.rel_dir.starts_with("tools/");
    let in_crates = c.rel_dir.starts_with("crates/");
    let role = c.manifest.boundary_role.as_deref().unwrap_or("");

    // Check both `[dependencies]` and `[dev-dependencies]` for banned/firewalled external crates
    // and cross-zone violations.
    for dep in c.manifest.deps.keys().chain(c.manifest.dev_deps.keys()) {
        if BANNED_WORKSPACE_DEPS.contains(&dep.as_str()) {
            push_err(
                findings,
                law,
                &c.manifest_path,
                format!("banned external crate: `{pkg_name}` cannot depend on `{dep}`"),
            );
        }

        // Direct external-crate firewalls.
        let allowed = match dep.as_str() {
            "rusqlite" => pkg_name == CRATE_STORAGE,
            "iced" => pkg_name == CRATE_UI,
            "iced-x86" => pkg_name == CRATE_APP,
            "unicorn-engine" => pkg_name == CRATE_APP,
            "capstone" => pkg_name == CRATE_APP,
            "pdb2" => pkg_name == CRATE_APP,
            "iroh" | "iroh-relay" => pkg_name == CRATE_PEER,
            "tokio" => matches!(pkg_name, CRATE_CORE | CRATE_UI | CRATE_PEER | CRATE_APP),
            _ => true,
        };
        if !allowed {
            push_err(
                findings,
                law,
                &c.manifest_path,
                format!("external firewall: `{pkg_name}` cannot depend on `{dep}`"),
            );
        }

        // `tools/xtask` strict isolation: zero `/crates/` (or workspace) deps and banned heavy deps.
        if pkg_name == TOOL_XTASK {
            if let Some(target) = by_name.get(dep) {
                push_err(
                    findings,
                    law,
                    &c.manifest_path,
                    format!(
                        "xtask isolation: `tools/{TOOL_XTASK}` must have zero dependencies on workspace crate `{}` (`{}`)",
                        dep, target.rel_dir
                    ),
                );
            }
            if BANNED_XTASK_EXT_DEPS.contains(&dep.as_str()) {
                push_err(
                    findings,
                    law,
                    &c.manifest_path,
                    format!("xtask isolation: `tools/{TOOL_XTASK}` cannot depend on `{dep}`"),
                );
            }
        }

        // No crate under `/crates/` may depend on any crate under `/tools/`.
        if in_crates
            && let Some(target) = by_name.get(dep)
            && target.rel_dir.starts_with("tools/")
        {
            push_err(
                findings,
                law,
                &c.manifest_path,
                format!(
                    "zone firewall: `/crates/` member `{pkg_name}` cannot depend on `/tools/` crate `{dep}`"
                ),
            );
        }
    }

    // Internal dependency edges declared in `[dependencies]` and `[dev-dependencies]`.
    for dep in c.manifest.deps.keys().chain(c.manifest.dev_deps.keys()) {
        if matches!(dep.as_str(), TOOL_XTASK | TOOL_REPORT) {
            push_err(
                findings,
                law,
                &c.manifest_path,
                format!("member `{pkg_name}` cannot depend on tool crate `{dep}`"),
            );
        }
        if by_name.contains_key(dep) {
            if in_crates {
                if !flat_role_allows_internal(role, dep) {
                    push_err(
                        findings,
                        law,
                        &c.manifest_path,
                        format!(
                            "flat crate firewall: `{pkg_name}` (role `{role}`) cannot depend on `{dep}`"
                        ),
                    );
                }
            } else if in_tools
                && pkg_name == TOOL_REPORT
                && !matches!(dep.as_str(), CRATE_STORAGE | CRATE_CORE)
            {
                push_err(
                    findings,
                    law,
                    &c.manifest_path,
                    format!(
                        "tool firewall: `tools/{pkg_name}` may only depend internally on `{CRATE_STORAGE}` and `{CRATE_CORE}`, not `{dep}`"
                    ),
                );
            }
        }
    }

    // Transitive isolation for the standalone `rebyte_report` tool:
    // never pull `rebyte`, `rebyte_ui`, `unicorn-engine`, `capstone`, or `iced`.
    if pkg_name == TOOL_REPORT {
        let closure = transitive_workspace_deps(pkg_name, by_name);
        for dep_ws in &closure {
            if matches!(dep_ws.as_str(), CRATE_APP | CRATE_UI) {
                push_err(
                    findings,
                    law,
                    &c.manifest_path,
                    format!("tool firewall: `{pkg_name}` cannot depend transitively on `{dep_ws}`"),
                );
            }
            if let Some(target) = by_name.get(dep_ws) {
                for ext in target.manifest.deps.keys() {
                    if matches!(
                        ext.as_str(),
                        "unicorn-engine" | "capstone" | "iced" | "iced-x86"
                    ) {
                        push_err(
                            findings,
                            law,
                            &c.manifest_path,
                            format!(
                                "tool firewall: `{pkg_name}` transitively pulls forbidden crate `{ext}` via `{dep_ws}`"
                            ),
                        );
                    }
                }
            }
        }
    }

    // Transitive UI isolation: `rebyte_ui` may never depend directly or transitively on
    // `rebyte`, `unicorn-engine`, or `capstone`.
    if pkg_name == CRATE_UI {
        let closure = transitive_workspace_deps(pkg_name, by_name);
        for dep_ws in &closure {
            if dep_ws == CRATE_APP {
                push_err(
                    findings,
                    law,
                    &c.manifest_path,
                    format!(
                        "UI firewall: `{CRATE_UI}` cannot depend directly or transitively on `{CRATE_APP}`"
                    ),
                );
            }
            if let Some(target) = by_name.get(dep_ws) {
                for ext in target.manifest.deps.keys() {
                    if matches!(ext.as_str(), "unicorn-engine" | "capstone" | "iced-x86") {
                        push_err(
                            findings,
                            law,
                            &c.manifest_path,
                            format!(
                                "UI firewall: `{CRATE_UI}` transitively pulls forbidden crate `{ext}` via `{dep_ws}`"
                            ),
                        );
                    }
                }
            }
        }
    }
}
