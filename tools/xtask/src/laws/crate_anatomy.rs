//! `crate-anatomy` law: workspace inheritance, feature gates, and crate README enforcement.

use std::path::Path;

use super::crate_discovery::discover_crates;
use super::dependency_firewalls::{BANNED_WORKSPACE_DEPS, CRATE_APP};
use super::{Finding, LawOutcome, Severity, Verdict};

fn feature_allowed(pkg_name: &str, feat: &str) -> bool {
    if feat == "test_fixtures" {
        return true;
    }
    pkg_name == CRATE_APP && matches!(feat, "default" | "ui")
}

pub(crate) fn check_crate_anatomy(root: &Path) -> LawOutcome {
    const LAW: &str = "crate-anatomy";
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

    for banned in BANNED_WORKSPACE_DEPS {
        if ws.ext_deps.contains(banned) {
            push_err(
                &mut findings,
                &root.join("Cargo.toml"),
                format!("`{banned}` is forbidden in workspace dependencies"),
            );
        }
    }

    for c in &crates {
        let name = c.manifest.name.as_deref().unwrap_or(&c.rel_dir);
        let m = &c.manifest;
        for (flag, field) in [
            (m.version_ws, "version.workspace = true"),
            (m.edition_ws, "edition.workspace = true"),
            (m.rust_version_ws, "rust-version.workspace = true"),
            (m.license_ws, "license.workspace = true"),
            (m.publish_ws, "publish.workspace = true"),
            (m.lints_ws, "[lints] workspace = true"),
        ] {
            if !flag {
                push_err(
                    &mut findings,
                    &c.manifest_path,
                    format!("crate `{name}` must inherit `{field}`"),
                );
            }
        }
        for (dep, spec) in m.deps.iter().chain(m.dev_deps.iter()) {
            if BANNED_WORKSPACE_DEPS.contains(&dep.as_str()) {
                push_err(
                    &mut findings,
                    &c.manifest_path,
                    format!("crate `{name}` must not depend on `{dep}`"),
                );
            }
            if !spec.workspace {
                push_err(
                    &mut findings,
                    &c.manifest_path,
                    format!("crate `{name}` dependency `{dep}` must use `workspace = true`"),
                );
            }
        }
        for feat in &m.features {
            if !feature_allowed(name, feat) {
                push_err(
                    &mut findings,
                    &c.manifest_path,
                    format!("crate `{name}` declares disallowed feature `{feat}`"),
                );
            }
        }
        if !c.dir.join("README.md").is_file() {
            push_err(
                &mut findings,
                &c.dir,
                format!("crate `{name}` is missing a README.md"),
            );
        }
    }

    let verdict = if findings.is_empty() {
        Verdict::Held
    } else {
        Verdict::Failed
    };
    let summary = if findings.is_empty() {
        format!(
            "all {} crates follow standard manifest anatomy",
            crates.len()
        )
    } else {
        format!("{} crate anatomy issue(s)", findings.len())
    };
    LawOutcome {
        law: LAW,
        verdict,
        summary,
        findings,
    }
}
