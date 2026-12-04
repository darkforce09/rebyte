//! Unit tests for the code-map and symbol-file generator and validator.

use std::path::Path;

use tempfile::TempDir;

use super::render::render_all;
use super::scan::scan_workspace;
use super::{check_code_map, write_code_map};

fn write_file(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent dirs");
    }
    std::fs::write(path, text).expect("write test file");
}

fn temp_repo() -> TempDir {
    tempfile::tempdir().expect("create temporary workspace")
}

fn add_crate(root: &Path, rel_dir: &str, name: &str) {
    write_file(
        root,
        &format!("{rel_dir}/Cargo.toml"),
        &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
    );
}

#[test]
fn missing_module_purpose_line_fails_validation() {
    let repo = temp_repo();
    add_crate(repo.path(), "crates/rebyte_core", "rebyte_core");
    write_file(
        repo.path(),
        "crates/rebyte_core/src/lib.rs",
        "#![forbid(unsafe_code)]\n\n/// Helper function.\npub fn ok() {}\n",
    );

    let report = scan_workspace(repo.path()).expect("scan workspace");
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(
        report.errors[0].contains("crates/rebyte_core/src/lib.rs: missing `//!` purpose line"),
        "{:?}",
        report.errors
    );
    assert_eq!(write_code_map(repo.path()).expect("write code map"), 1);
    assert_eq!(check_code_map(repo.path()).expect("check code map"), 1);
}

#[test]
fn inner_attributes_before_purpose_line_succeed() {
    let repo = temp_repo();
    add_crate(repo.path(), "crates/rebyte_core", "rebyte_core");
    write_file(
        repo.path(),
        "crates/rebyte_core/src/lib.rs",
        "#![forbid(unsafe_code)]\n//! Core shared foundation.\n\nmod multi;\n",
    );
    write_file(
        repo.path(),
        "crates/rebyte_core/src/multi.rs",
        "#![allow(\n    dead_code,\n    unused_variables,\n)]\n//! Multi-line inner attr module.\n",
    );

    let report = scan_workspace(repo.path()).expect("scan workspace");
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(report.crates.len(), 1);
    let purposes: Vec<(&str, &str)> = report.crates[0]
        .modules
        .iter()
        .map(|m| (m.crate_rel_path.as_str(), m.purpose.as_str()))
        .collect();
    assert_eq!(
        purposes,
        vec![
            ("src/lib.rs", "Core shared foundation."),
            ("src/multi.rs", "Multi-line inner attr module."),
        ]
    );
}

#[test]
fn missing_doc_on_unrestricted_pub_items_fails_validation() {
    let repo = temp_repo();
    add_crate(repo.path(), "crates/rebyte_core", "rebyte_core");
    write_file(
        repo.path(),
        "crates/rebyte_core/src/lib.rs",
        r#"#![forbid(unsafe_code)]
//! Module purpose.

pub fn undocumented_fn() {}
pub struct UndocumentedStruct;
pub enum UndocumentedEnum { A }
pub trait UndocumentedTrait {}
"#,
    );

    let report = scan_workspace(repo.path()).expect("scan workspace");
    assert_eq!(report.errors.len(), 4, "{:?}", report.errors);
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("missing `///` doc comment on `pub fn undocumented_fn`"))
    );
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("missing `///` doc comment on `pub struct UndocumentedStruct`"))
    );
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("missing `///` doc comment on `pub enum UndocumentedEnum`"))
    );
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("missing `///` doc comment on `pub trait UndocumentedTrait`"))
    );
}

#[test]
fn restricted_and_private_items_without_docs_are_allowed_and_listed() {
    let repo = temp_repo();
    add_crate(repo.path(), "crates/rebyte_core", "rebyte_core");
    write_file(
        repo.path(),
        "crates/rebyte_core/src/lib.rs",
        r#"#![forbid(unsafe_code)]
//! Restricted visibility test module.

pub(crate) fn crate_fn() {}

/// Documented super helper.
pub(super) struct SuperStruct;

pub(in crate::sub) enum InEnum {
    One,
}

fn private_fn() {}
"#,
    );

    let report = scan_workspace(repo.path()).expect("scan workspace");
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let syms = &report.crates[0].modules[0].symbols;
    let summary: Vec<(&str, &str, &str, &str)> = syms
        .iter()
        .map(|s| {
            (
                s.kind.as_str(),
                s.name.as_str(),
                s.visibility.as_str(),
                s.doc.as_str(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            ("fn", "crate_fn", "pub(crate)", ""),
            (
                "struct",
                "SuperStruct",
                "pub(super)",
                "Documented super helper."
            ),
            ("enum", "InEnum", "pub(in crate::sub)", ""),
            ("fn", "private_fn", "private", ""),
        ]
    );
}

#[test]
fn multiline_attributes_attach_first_doc_line() {
    let repo = temp_repo();
    add_crate(repo.path(), "crates/rebyte_core", "rebyte_core");
    write_file(
        repo.path(),
        "crates/rebyte_core/src/lib.rs",
        r#"#![forbid(unsafe_code)]
//! Attribute handling module.

/// First summary line of Demo.
/// Second detail line should not replace the first.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
)]
#[cfg(all(
    any(unix, windows),
    not(target_arch = "wasm32"),
))]
pub struct Demo {
    pub field: u32,
}
"#,
    );

    let report = scan_workspace(repo.path()).expect("scan workspace");
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let syms = &report.crates[0].modules[0].symbols;
    assert_eq!(syms.len(), 1);
    assert_eq!(syms[0].name, "Demo");
    assert_eq!(syms[0].visibility, "pub");
    assert_eq!(syms[0].doc, "First summary line of Demo.");
}

#[test]
fn cfg_test_items_and_inline_mod_tests_are_skipped() {
    let repo = temp_repo();
    add_crate(repo.path(), "crates/rebyte_ui", "rebyte_ui");
    write_file(
        repo.path(),
        "crates/rebyte_ui/src/lib.rs",
        r#"#![forbid(unsafe_code)]
//! UI formatting helpers.

/// Formats a value.
pub fn format_val() -> String {
    String::new()
}

/// Test-only helper that must be ignored.
#[cfg(test)]
pub fn test_only_helper(
    x: usize,
) -> usize {
    x + 1
}

#[cfg(test)]
mod tests {
    pub fn inline_test_fn() {}
    pub struct InlineTestStruct;
}
"#,
    );
    // Dedicated tests.rs and tests/ folder files must also be excluded from scanning.
    write_file(
        repo.path(),
        "crates/rebyte_ui/src/tests.rs",
        "pub fn ignored() {}\n",
    );
    write_file(
        repo.path(),
        "crates/rebyte_ui/src/sub/tests/case.rs",
        "pub fn ignored_nested() {}\n",
    );

    let report = scan_workspace(repo.path()).expect("scan workspace");
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(report.crates[0].modules.len(), 1);
    let names: Vec<&str> = report.crates[0].modules[0]
        .symbols
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(names, vec!["format_val"]);
}

#[test]
fn nested_fn_inside_body_is_skipped_while_impl_methods_are_captured() {
    let repo = temp_repo();
    add_crate(repo.path(), "crates/rebyte_core", "rebyte_core");
    write_file(
        repo.path(),
        "crates/rebyte_core/src/lib.rs",
        r##"#![forbid(unsafe_code)]
//! Scope tracking tests.

/// Outer struct.
pub struct Worker<T> {
    inner: T,
}

/// Top-level function containing nested declarations.
pub fn outer() {
    struct LocalOnly;
    enum LocalEnum { A }
    fn nested_helper() {}
    let _brace_str = "pub fn fake_in_string() {}";
    let _raw = r#"
pub fn fake_in_raw_string() {}
"#;
    let _ = (LocalOnly, LocalEnum::A, nested_helper());
}

impl<T> Worker<T>
where
    T: Clone,
{
    /// Returns a cloned value.
    pub fn value(&self) -> T {
        fn inner_method_helper() {}
        inner_method_helper();
        self.inner.clone()
    }

    fn internal_reset(&mut self) {}
}
"##,
    );

    let report = scan_workspace(repo.path()).expect("scan workspace");
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let captured: Vec<(&str, &str, &str)> = report.crates[0].modules[0]
        .symbols
        .iter()
        .map(|s| (s.kind.as_str(), s.name.as_str(), s.visibility.as_str()))
        .collect();
    assert_eq!(
        captured,
        vec![
            ("struct", "Worker", "pub"),
            ("fn", "outer", "pub"),
            ("fn", "value", "pub"),
            ("fn", "internal_reset", "private"),
        ]
    );
}

#[test]
fn write_then_check_is_idempotent_and_groups_rebyte_folders() {
    let repo = temp_repo();
    add_crate(repo.path(), "crates/rebyte", "rebyte");
    add_crate(repo.path(), "tools/xtask", "xtask");

    write_file(
        repo.path(),
        "crates/rebyte/build.rs",
        "//! Build script | embeds metadata.\n\nfn main() {}\n",
    );
    write_file(
        repo.path(),
        "crates/rebyte/src/lib.rs",
        "#![forbid(unsafe_code)]\n//! Rebyte library root.\n\n/// Runs library entry.\npub fn entry() {}\n",
    );
    write_file(
        repo.path(),
        "crates/rebyte/src/checker/mod.rs",
        "//! Equivalence checker subsystem.\n\n/// Checks a unit.\npub fn check_unit() {}\n",
    );
    write_file(
        repo.path(),
        "crates/rebyte/src/engines/emulator/mod.rs",
        "//! Emulator engine.\n\n/// Runs emulator.\npub fn run_vm() {}\n",
    );
    write_file(
        repo.path(),
        "crates/rebyte/src/systems/model_loop/mod.rs",
        "//! Model loop system.\n\n/// Runs loop.\npub fn run_loop() {}\n",
    );
    write_file(
        repo.path(),
        "tools/xtask/src/main.rs",
        "#![forbid(unsafe_code)]\n//! Repository task runner.\n\nfn main() {}\n",
    );

    assert_eq!(write_code_map(repo.path()).expect("first write"), 0);
    let first_map = std::fs::read(repo.path().join("documentation/architecture/code_map.md"))
        .expect("read code_map.md");
    let first_root_syms = std::fs::read(
        repo.path()
            .join("documentation/architecture/symbols/rebyte_root.md"),
    )
    .expect("read rebyte_root.md");
    let first_checker_syms = std::fs::read(
        repo.path()
            .join("documentation/architecture/symbols/rebyte_checker.md"),
    )
    .expect("read rebyte_checker.md");
    let first_xtask_syms = std::fs::read(
        repo.path()
            .join("documentation/architecture/symbols/xtask.md"),
    )
    .expect("read xtask.md");

    // Pipe in purpose line is escaped in the markdown table.
    let map_str = String::from_utf8(first_map.clone()).expect("utf8 code_map.md");
    assert!(
        map_str.contains("Build script \\| embeds metadata."),
        "{map_str}"
    );
    assert!(
        map_str.contains("/documentation/architecture/symbols/rebyte_checker.md"),
        "{map_str}"
    );
    assert!(
        map_str.contains("/documentation/architecture/symbols/rebyte_engines_emulator.md"),
        "{map_str}"
    );
    assert!(
        map_str.contains("/documentation/architecture/symbols/rebyte_systems_model_loop.md"),
        "{map_str}"
    );
    assert!(
        map_str.contains("/documentation/architecture/symbols/rebyte_root.md"),
        "{map_str}"
    );
    assert!(
        map_str.contains("/documentation/architecture/symbols/xtask.md"),
        "{map_str}"
    );

    // Second write is byte-identical and check_code_map passes.
    assert_eq!(write_code_map(repo.path()).expect("second write"), 0);
    assert_eq!(
        std::fs::read(repo.path().join("documentation/architecture/code_map.md"))
            .expect("re-read code_map.md"),
        first_map
    );
    assert_eq!(
        std::fs::read(
            repo.path()
                .join("documentation/architecture/symbols/rebyte_root.md")
        )
        .expect("re-read rebyte_root.md"),
        first_root_syms
    );
    assert_eq!(
        std::fs::read(
            repo.path()
                .join("documentation/architecture/symbols/rebyte_checker.md")
        )
        .expect("re-read rebyte_checker.md"),
        first_checker_syms
    );
    assert_eq!(
        std::fs::read(
            repo.path()
                .join("documentation/architecture/symbols/xtask.md")
        )
        .expect("re-read xtask.md"),
        first_xtask_syms
    );
    assert_eq!(check_code_map(repo.path()).expect("check up to date"), 0);

    // Stale extra symbol file causes check_code_map to fail, and write_code_map removes it.
    let stale_path = repo
        .path()
        .join("documentation/architecture/symbols/stale_group.md");
    write_file(
        repo.path(),
        "documentation/architecture/symbols/stale_group.md",
        "# stale\n",
    );
    assert_eq!(check_code_map(repo.path()).expect("check catches stale"), 1);
    assert_eq!(
        write_code_map(repo.path()).expect("rewrite cleans stale"),
        0
    );
    assert!(!stale_path.exists());
    assert_eq!(check_code_map(repo.path()).expect("check passes again"), 0);

    // Direct render_all check confirms LF-only output.
    let report = scan_workspace(repo.path()).expect("scan");
    let rendered = render_all(&report.crates);
    assert!(!rendered.code_map.contains('\r'));
    assert!(rendered.symbols.values().all(|s| !s.contains('\r')));
}
