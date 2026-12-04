//! Minimal focused Cargo.toml parser for workspace and crate manifests.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub(crate) struct CrateManifest {
    pub(crate) name: Option<String>,
    pub(crate) version_ws: bool,
    pub(crate) edition_ws: bool,
    pub(crate) rust_version_ws: bool,
    pub(crate) license_ws: bool,
    pub(crate) publish_ws: bool,
    pub(crate) lints_ws: bool,
    pub(crate) has_lib: bool,
    pub(crate) has_bin: bool,
    /// Boundary metadata (`[package.metadata.boundary].role`).
    pub(crate) boundary_role: Option<String>,
    /// Unexpected keys inside `[package.metadata.boundary]` (only `role` is permitted).
    pub(crate) boundary_extra_keys: Vec<String>,
    /// True when the retired `[package.metadata.layout]` section appears in the manifest.
    pub(crate) has_legacy_layout_metadata: bool,
    pub(crate) deps: BTreeMap<String, DepSpec>,
    pub(crate) dev_deps: BTreeMap<String, DepSpec>,
    pub(crate) features: BTreeSet<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct DepSpec {
    pub(crate) workspace: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct WorkspaceManifest {
    pub(crate) members: Vec<String>,
    pub(crate) member_paths: BTreeMap<String, String>,
    pub(crate) ext_deps: BTreeSet<String>,
    pub(crate) unsafe_code_forbid: bool,
}

/// Strips TOML comments outside double/single quoted strings.
fn strip_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    let mut escape = false;
    for (idx, ch) in line.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        match ch {
            '\\' if in_double => escape = true,
            '"' if !in_single => in_double = !in_double,
            '\'' if !in_double => in_single = !in_single,
            '#' if !in_double && !in_single => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn unquote(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return Some(inner.to_string());
    }
    if let Some(inner) = trimmed
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
    {
        return Some(inner.to_string());
    }
    None
}

fn split_kv(line: &str) -> Option<(&str, &str)> {
    let mut in_double = false;
    let mut in_single = false;
    let mut escape = false;
    for (idx, ch) in line.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        match ch {
            '\\' if in_double => escape = true,
            '"' if !in_single => in_double = !in_double,
            '\'' if !in_double => in_single = !in_single,
            '=' if !in_double && !in_single => {
                return Some((line[..idx].trim(), line[idx + 1..].trim()));
            }
            _ => {}
        }
    }
    None
}

fn is_workspace_true(val: &str) -> bool {
    let v = val.trim();
    if v == "true" {
        return true;
    }
    if v.starts_with('{') {
        return v.contains("workspace") && v.contains("true");
    }
    false
}

/// Counts unmatched `[` and `]` outside quotes to read multi-line arrays.
fn array_balance(s: &str) -> i32 {
    let mut in_double = false;
    let mut in_single = false;
    let mut escape = false;
    let mut bal = 0i32;
    for ch in s.chars() {
        if escape {
            escape = false;
            continue;
        }
        match ch {
            '\\' if in_double => escape = true,
            '"' if !in_single => in_double = !in_double,
            '\'' if !in_double => in_single = !in_single,
            '[' if !in_double && !in_single => bal += 1,
            ']' if !in_double && !in_single => bal -= 1,
            _ => {}
        }
    }
    bal
}

fn parse_string_array(raw: &str) -> Vec<String> {
    let inner = raw
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(raw);
    let mut out = Vec::new();
    let mut in_double = false;
    let mut escape = false;
    let mut start = None;
    for (idx, ch) in inner.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        match ch {
            '\\' if in_double => escape = true,
            '"' => {
                if in_double {
                    if let Some(s) = start.take() {
                        out.push(inner[s..idx].to_string());
                    }
                    in_double = false;
                } else {
                    in_double = true;
                    start = Some(idx + 1);
                }
            }
            _ => {}
        }
    }
    out
}

pub(crate) fn parse_workspace(path: &Path) -> Result<WorkspaceManifest, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    let mut out = WorkspaceManifest::default();
    let mut section = String::new();
    let mut pending_key: Option<String> = None;
    let mut pending_buf = String::new();
    let mut bal = 0i32;

    for raw in text.lines() {
        let cleaned = strip_comment(raw).trim();
        if cleaned.is_empty() {
            continue;
        }
        if let Some(ref key) = pending_key {
            pending_buf.push(' ');
            pending_buf.push_str(cleaned);
            bal += array_balance(cleaned);
            if bal <= 0 {
                if section == "workspace" && key == "members" {
                    out.members = parse_string_array(&pending_buf);
                }
                pending_key = None;
                pending_buf.clear();
            }
            continue;
        }
        if let Some(sec) = cleaned.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = sec.trim().to_string();
            continue;
        }
        let Some((key, val)) = split_kv(cleaned) else {
            continue;
        };
        if section == "workspace" && key == "members" {
            let b = array_balance(val);
            if b > 0 {
                pending_key = Some(key.to_string());
                pending_buf = val.to_string();
                bal = b;
            } else {
                out.members = parse_string_array(val);
            }
        } else if section == "workspace.dependencies" {
            if let Some(path_val) = extract_inline_string(val, "path") {
                out.member_paths.insert(key.to_string(), path_val);
            } else {
                out.ext_deps.insert(key.to_string());
            }
        } else if section == "workspace.lints.rust"
            && key == "unsafe_code"
            && unquote(val).as_deref() == Some("forbid")
        {
            out.unsafe_code_forbid = true;
        }
    }
    Ok(out)
}

fn extract_inline_string(table: &str, field: &str) -> Option<String> {
    let inner = table
        .trim()
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))?;
    for part in inner.split(',') {
        if let Some((k, v)) = split_kv(part)
            && k.trim() == field
        {
            return unquote(v);
        }
    }
    None
}

pub(crate) fn parse_crate(path: &Path) -> Result<CrateManifest, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    let mut out = CrateManifest::default();
    let mut section = String::new();
    for raw in text.lines() {
        let cleaned = strip_comment(raw).trim();
        if cleaned.is_empty() {
            continue;
        }
        if let Some(sec) = cleaned
            .strip_prefix("[[")
            .and_then(|s| s.strip_suffix("]]"))
        {
            section = format!("[[{}]]", sec.trim());
            if section == "[[bin]]" {
                out.has_bin = true;
            }
            continue;
        }
        if let Some(sec) = cleaned.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = sec.trim().to_string();
            if section == "lib" {
                out.has_lib = true;
            } else if section == "package.metadata.layout" {
                out.has_legacy_layout_metadata = true;
            }
            continue;
        }
        let Some((key, val)) = split_kv(cleaned) else {
            continue;
        };
        match section.as_str() {
            "package" => match key {
                "name" => out.name = unquote(val),
                "version.workspace" if val == "true" => out.version_ws = true,
                "edition.workspace" if val == "true" => out.edition_ws = true,
                "rust-version.workspace" if val == "true" => out.rust_version_ws = true,
                "license.workspace" if val == "true" => out.license_ws = true,
                "publish.workspace" if val == "true" => out.publish_ws = true,
                _ => {}
            },
            "package.metadata.boundary" => match key {
                "role" => out.boundary_role = unquote(val),
                other => out.boundary_extra_keys.push(other.to_string()),
            },
            "lints" => {
                if key == "workspace" && val == "true" {
                    out.lints_ws = true;
                }
            }
            "dependencies" => {
                out.deps.insert(
                    key.to_string(),
                    DepSpec {
                        workspace: is_workspace_true(val),
                    },
                );
            }
            "dev-dependencies" => {
                out.dev_deps.insert(
                    key.to_string(),
                    DepSpec {
                        workspace: is_workspace_true(val),
                    },
                );
            }
            "features" => {
                out.features.insert(key.to_string());
            }
            _ => {}
        }
    }
    if let Some(dir) = path.parent() {
        if dir.join("src/lib.rs").is_file() {
            out.has_lib = true;
        }
        if dir.join("src/main.rs").is_file() {
            out.has_bin = true;
        }
    }
    Ok(out)
}
