//! `crate-tiers` law: flat boundary metadata, `#![forbid(unsafe_code)]`, and dependency firewalls.

use std::collections::BTreeMap;
use std::path::Path;

use super::crate_discovery::{DiscoveredCrate, discover_crates, member_matches};
use super::dependency_firewalls;
use super::{Finding, LawOutcome, Severity, Verdict, is_snake_case};

const VALID_CRATE_ROLES: [&str; 5] = ["storage", "core", "ui", "net", "app"];

fn validate_boundary_metadata(law: &'static str, c: &DiscoveredCrate, findings: &mut Vec<Finding>) {
    let mut push = |path: &Path, msg: String| {
        findings.push(Finding {
            law,
            severity: Severity::Error,
            path: Some(path.to_path_buf()),
            line: None,
            message: msg,
        });
    };

    if c.manifest.has_legacy_layout_metadata {
        push(
            &c.manifest_path,
            "`[package.metadata.layout]` is retired; use `[package.metadata.boundary]` with only `role`"
                .to_string(),
        );
    }

    if !c.manifest.boundary_extra_keys.is_empty() {
        push(
            &c.manifest_path,
            format!(
                "`[package.metadata.boundary]` may only contain `role`; unexpected key(s): {}",
                c.manifest.boundary_extra_keys.join(", ")
            ),
        );
    }

    if c.rel_dir.starts_with("tools/") {
        if c.rel_dir != format!("tools/{}", c.folder_name) {
            push(
                &c.manifest_path,
                format!(
                    "tool crate `{}` must sit flat directly under `tools/`",
                    c.rel_dir
                ),
            );
        }
        if c.manifest.boundary_role.as_deref() != Some("repo-tool") {
            push(
                &c.manifest_path,
                format!(
                    "`[package.metadata.boundary].role` must be \"repo-tool\" for `{}`",
                    c.rel_dir
                ),
            );
        }
        return;
    }

    let is_flat_crate = c.rel_dir == format!("crates/{}", c.folder_name);
    if !is_flat_crate {
        push(
            &c.manifest_path,
            format!(
                "crate `{}` must sit flat directly under `crates/` (nested category directories are retired)",
                c.rel_dir
            ),
        );
        return;
    }

    match c.manifest.boundary_role.as_deref() {
        Some(role) if VALID_CRATE_ROLES.contains(&role) => {}
        other => push(
            &c.manifest_path,
            format!("invalid or missing `[package.metadata.boundary].role`: {other:?}"),
        ),
    }
}

fn check_forbid_unsafe_in_crate(
    law: &'static str,
    c: &DiscoveredCrate,
    findings: &mut Vec<Finding>,
) {
    let Some(pkg_name) = c.manifest.name.as_deref() else {
        return;
    };
    let mut entries = Vec::new();
    let lib_rs = c.dir.join("src/lib.rs");
    let main_rs = c.dir.join("src/main.rs");
    if lib_rs.is_file() {
        entries.push(lib_rs);
    }
    if main_rs.is_file() {
        entries.push(main_rs);
    }
    if entries.is_empty() {
        findings.push(Finding {
            law,
            severity: Severity::Error,
            path: Some(c.dir.join("src")),
            line: None,
            message: format!(
                "crate `{pkg_name}` missing entry source file (`src/lib.rs` or `src/main.rs`)"
            ),
        });
        return;
    }
    for entry_path in entries {
        let Ok(text) = std::fs::read_to_string(&entry_path) else {
            findings.push(Finding {
                law,
                severity: Severity::Error,
                path: Some(entry_path),
                line: None,
                message: format!("failed to read entry source file for `{pkg_name}`"),
            });
            continue;
        };
        if !text
            .lines()
            .take(5)
            .any(|l| l.trim() == "#![forbid(unsafe_code)]")
        {
            findings.push(Finding {
                law,
                severity: Severity::Error,
                path: Some(entry_path),
                line: Some(1),
                message: format!("crate `{pkg_name}` must declare `#![forbid(unsafe_code)]`"),
            });
        }
    }
}

pub(crate) fn check_crate_tiers(root: &Path) -> LawOutcome {
    const LAW: &str = "crate-tiers";
    let (ws, crates) = match discover_crates(root, LAW) {
        Ok(ok) => ok,
        Err(not_run) => return not_run,
    };
    let mut findings = Vec::new();
    let push_err = |findings: &mut Vec<Finding>, path: &Path, msg: String| {
        findings.push(Finding {
            law: LAW,
            severity: Severity::Error,
            path: Some(path.to_path_buf()),
            line: None,
            message: msg,
        });
    };

    if !ws.unsafe_code_forbid {
        push_err(
            &mut findings,
            &root.join("Cargo.toml"),
            "`[workspace.lints.rust]` must set `unsafe_code = \"forbid\"`".to_string(),
        );
    }

    let mut by_name: BTreeMap<String, &DiscoveredCrate> = BTreeMap::new();
    for c in &crates {
        if !ws.members.iter().any(|m| member_matches(m, &c.rel_dir)) {
            push_err(
                &mut findings,
                &c.manifest_path,
                format!("crate `{}` is not listed in [workspace].members", c.rel_dir),
            );
        }
        let Some(pkg_name) = c.manifest.name.as_deref() else {
            push_err(
                &mut findings,
                &c.manifest_path,
                "missing `[package].name`".to_string(),
            );
            continue;
        };
        if !is_snake_case(pkg_name) {
            push_err(
                &mut findings,
                &c.manifest_path,
                format!("package name `{pkg_name}` must be snake_case"),
            );
        }
        if pkg_name != c.folder_name {
            push_err(
                &mut findings,
                &c.manifest_path,
                format!(
                    "package name `{pkg_name}` does not match folder `{}`",
                    c.folder_name
                ),
            );
        }
        validate_boundary_metadata(LAW, c, &mut findings);
        check_forbid_unsafe_in_crate(LAW, c, &mut findings);

        let is_reusable_lib =
            c.manifest.has_lib && c.manifest.boundary_role.as_deref() != Some("app");
        if is_reusable_lib && ws.member_paths.get(pkg_name).map(String::as_str) != Some(&c.rel_dir)
        {
            push_err(
                &mut findings,
                &root.join("Cargo.toml"),
                format!(
                    "`[workspace.dependencies]` must map `{pkg_name}` to path `{}`",
                    c.rel_dir
                ),
            );
        }
        by_name.insert(pkg_name.to_string(), c);
    }

    for c in &crates {
        dependency_firewalls::check_crate_dependencies(LAW, c, &by_name, &mut findings);
    }

    let verdict = if findings.is_empty() {
        Verdict::Held
    } else {
        Verdict::Failed
    };
    let summary = if findings.is_empty() {
        format!(
            "all {} workspace crates obey flat layout, unsafe_code=forbid, and firewall rules",
            crates.len()
        )
    } else {
        format!("{} layout/firewall violation(s)", findings.len())
    };
    LawOutcome {
        law: LAW,
        verdict,
        summary,
        findings,
    }
}
