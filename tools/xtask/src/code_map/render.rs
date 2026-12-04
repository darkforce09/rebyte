//! Renders deterministic `/documentation/architecture/code_map.md` and `/documentation/architecture/symbols/*.md` files.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::scan::{CrateScan, ModuleInfo, SymbolInfo};

/// Deterministic markdown output for `code_map.md` and every `symbols/<group>.md` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RenderedFiles {
    /// Rendered contents of `documentation/architecture/code_map.md`.
    pub(super) code_map: String,
    /// Map from symbol filename (`<group>.md`) to its rendered markdown contents.
    pub(super) symbols: BTreeMap<String, String>,
}

/// Renders `code_map.md` and all grouped symbol index files with LF line endings.
pub(super) fn render_all(crates: &[CrateScan]) -> RenderedFiles {
    let mut groups: BTreeMap<String, Vec<&SymbolInfo>> = BTreeMap::new();

    for crate_scan in crates {
        for module in &crate_scan.modules {
            let group = symbol_group_name(crate_scan, module);
            groups
                .entry(group)
                .or_default()
                .extend(module.symbols.iter());
        }
    }

    let mut symbols = BTreeMap::new();
    for (group, syms) in &mut groups {
        syms.sort_by(|a, b| {
            a.rel_path
                .cmp(&b.rel_path)
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| a.name.cmp(&b.name))
        });
        let filename = format!("{group}.md");
        symbols.insert(filename, render_symbol_file(group, syms));
    }

    let code_map = render_code_map(crates, &groups);
    RenderedFiles { code_map, symbols }
}

fn symbol_group_name(crate_scan: &CrateScan, module: &ModuleInfo) -> String {
    if crate_scan.name == "rebyte" {
        if let Some(after_src) = module.crate_rel_path.strip_prefix("src/")
            && let Some((folder, rest)) = after_src.split_once('/')
        {
            if matches!(folder, "engines" | "systems")
                && let Some((subsys, _)) = rest.split_once('/')
            {
                return format!(
                    "rebyte_{}_{}",
                    folder.replace('-', "_"),
                    subsys.replace('-', "_")
                );
            }
            return format!("rebyte_{}", folder.replace('-', "_"));
        }
        return "rebyte_root".to_string();
    }
    crate_scan.name.replace('-', "_")
}

fn render_code_map(crates: &[CrateScan], groups: &BTreeMap<String, Vec<&SymbolInfo>>) -> String {
    let mut out = String::new();
    out.push_str("# Code Map\n\n");
    out.push_str("**Status:** live\n\n");
    out.push_str(
        "Generated from the `//!` purpose line of every non-test module by `cargo xtask code-map`. \
         Do not edit by hand; verify with `cargo xtask check code-map`.\n",
    );

    for crate_scan in crates {
        let _ = writeln!(out, "\n## {}\n", crate_scan.rel_dir);
        out.push_str("| Path | Purpose |\n");
        out.push_str("| --- | --- |\n");

        let mut modules: Vec<&ModuleInfo> = crate_scan.modules.iter().collect();
        modules.sort_by(|a, b| {
            module_sort_key(&a.crate_rel_path).cmp(&module_sort_key(&b.crate_rel_path))
        });

        for module in modules {
            let display_path = match module.crate_rel_path.strip_suffix("mod.rs") {
                Some(prefix) if !prefix.is_empty() => prefix,
                _ => module.crate_rel_path.as_str(),
            };
            let _ = writeln!(
                out,
                "| `{display_path}` | {} |",
                escape_cell(&module.purpose)
            );
        }
    }

    out.push_str("\n## Symbol Files\n\n");
    for (group, syms) in groups {
        let noun = if syms.len() == 1 {
            "declaration"
        } else {
            "declarations"
        };
        let _ = writeln!(
            out,
            "- [`{group}.md`](/documentation/architecture/symbols/{group}.md) ({} {noun})",
            syms.len()
        );
    }

    out
}

fn render_symbol_file(group: &str, symbols: &[&SymbolInfo]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Symbols — `{group}`\n");
    out.push_str("**Status:** live\n\n");
    out.push_str(
        "Generated from non-test Rust declarations and their `///` doc lines by \
         `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.\n\n",
    );
    out.push_str("| File | Line | Kind | Name | Visibility | Doc |\n");
    out.push_str("| --- | ---: | --- | --- | --- | --- |\n");

    for sym in symbols {
        let _ = writeln!(
            out,
            "| `{}` | {} | `{}` | `{}` | `{}` | {} |",
            sym.rel_path,
            sym.line,
            sym.kind,
            sym.name,
            sym.visibility,
            escape_cell(&sym.doc)
        );
    }

    out
}

fn module_sort_key(crate_rel_path: &str) -> Vec<String> {
    let parts: Vec<&str> = crate_rel_path.split('/').collect();
    let last_idx = parts.len().saturating_sub(1);
    parts
        .into_iter()
        .enumerate()
        .map(|(i, part)| {
            if i == last_idx {
                match part {
                    "build.rs" => "\u{0000}build.rs".to_string(),
                    "mod.rs" => "\u{0000}mod.rs".to_string(),
                    "lib.rs" => "\u{0000}lib.rs".to_string(),
                    "main.rs" => "\u{0001}main.rs".to_string(),
                    other => format!("\u{0002}{other}"),
                }
            } else {
                format!("\u{0002}{part}")
            }
        })
        .collect()
}

fn escape_cell(raw: &str) -> String {
    raw.replace('|', "\\|").replace(['\r', '\n'], " ")
}
