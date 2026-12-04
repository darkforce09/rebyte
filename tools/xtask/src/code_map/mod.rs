//! Generates and verifies `/documentation/architecture/code_map.md` and `/documentation/architecture/symbols/*.md`.

mod render;
mod scan;

#[cfg(test)]
mod tests;

use std::path::Path;

const CODE_MAP_REL: &str = "documentation/architecture/code_map.md";
const SYMBOLS_DIR_REL: &str = "documentation/architecture/symbols";

/// Scans workspace crates, validates `//!` and unrestricted `pub` `///` docs, and writes
/// `documentation/architecture/code_map.md` plus `documentation/architecture/symbols/*.md`.
pub(crate) fn write_code_map(root: &Path) -> Result<i32, String> {
    let report = scan::scan_workspace(root)?;
    if !report.errors.is_empty() {
        report_validation_errors(&report.errors);
        return Ok(1);
    }

    let rendered = render::render_all(&report.crates);

    let code_map_path = root.join(CODE_MAP_REL);
    if let Some(parent) = code_map_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("creating {}: {e}", parent.display()))?;
    }
    std::fs::write(&code_map_path, rendered.code_map.as_bytes())
        .map_err(|e| format!("writing {}: {e}", code_map_path.display()))?;

    let symbols_dir = root.join(SYMBOLS_DIR_REL);
    std::fs::create_dir_all(&symbols_dir)
        .map_err(|e| format!("creating {}: {e}", symbols_dir.display()))?;

    for stale in list_existing_symbol_mds(&symbols_dir)? {
        if !rendered.symbols.contains_key(&stale) {
            let stale_path = symbols_dir.join(&stale);
            std::fs::remove_file(&stale_path)
                .map_err(|e| format!("removing stale {}: {e}", stale_path.display()))?;
        }
    }

    for (filename, content) in &rendered.symbols {
        let target = symbols_dir.join(filename);
        std::fs::write(&target, content.as_bytes())
            .map_err(|e| format!("writing {}: {e}", target.display()))?;
    }

    println!(
        "wrote {CODE_MAP_REL} and {} symbol files",
        rendered.symbols.len()
    );
    Ok(0)
}

/// Validates `//!` and unrestricted `pub` `///` docs and verifies every generated
/// code-map and symbol file matches disk byte-for-byte with no stale extras.
pub(crate) fn check_code_map(root: &Path) -> Result<i32, String> {
    let report = scan::scan_workspace(root)?;
    if !report.errors.is_empty() {
        report_validation_errors(&report.errors);
        return Ok(1);
    }

    let rendered = render::render_all(&report.crates);
    let mut diffs = Vec::new();

    compare_file(root, CODE_MAP_REL, rendered.code_map.as_bytes(), &mut diffs)?;

    for (filename, content) in &rendered.symbols {
        let rel = format!("{SYMBOLS_DIR_REL}/{filename}");
        compare_file(root, &rel, content.as_bytes(), &mut diffs)?;
    }

    let symbols_dir = root.join(SYMBOLS_DIR_REL);
    if symbols_dir.is_dir() {
        for existing in list_existing_symbol_mds(&symbols_dir)? {
            if !rendered.symbols.contains_key(&existing) {
                diffs.push(format!(
                    "unexpected extra file: {SYMBOLS_DIR_REL}/{existing}"
                ));
            }
        }
    }

    if diffs.is_empty() {
        println!(
            "{CODE_MAP_REL} and {} symbol file(s) up to date",
            rendered.symbols.len()
        );
        Ok(0)
    } else {
        for diff in &diffs {
            eprintln!("  {diff}");
        }
        eprintln!(
            "code-map check failed ({} difference(s)). Regenerate with: cargo xtask code-map",
            diffs.len()
        );
        Ok(1)
    }
}

fn report_validation_errors(errors: &[String]) {
    for err in errors {
        eprintln!("code-map: {err}");
    }
    eprintln!("code-map validation failed with {} error(s)", errors.len());
}

fn compare_file(
    root: &Path,
    rel: &str,
    expected: &[u8],
    diffs: &mut Vec<String>,
) -> Result<(), String> {
    let path = root.join(rel);
    match std::fs::read(&path) {
        Ok(actual) => {
            if actual != expected {
                diffs.push(format!("out of date: {rel}"));
            }
            Ok(())
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            diffs.push(format!("missing: {rel}"));
            Ok(())
        }
        Err(err) => Err(format!("reading {}: {err}", path.display())),
    }
}

fn list_existing_symbol_mds(symbols_dir: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    let entries = std::fs::read_dir(symbols_dir)
        .map_err(|e| format!("reading {}: {e}", symbols_dir.display()))?;
    for entry in entries {
        let entry =
            entry.map_err(|e| format!("reading entry in {}: {e}", symbols_dir.display()))?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("md") {
            files.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    files.sort();
    Ok(files)
}
