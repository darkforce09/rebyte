//! Unit tests for repository governance laws.

use std::path::Path;

use tempfile::TempDir;

use super::*;

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, text).unwrap();
}

fn write_manifest(dir: &Path, rel: &str, name: &str, role: &str, deps: &str) {
    write(
        dir,
        rel,
        &format!(
            "[package]\nname = \"{name}\"\nversion.workspace = true\nedition.workspace = true\nrust-version.workspace = true\nlicense.workspace = true\npublish.workspace = true\n\n[package.metadata.boundary]\nrole = \"{role}\"\n\n[dependencies]\n{deps}\n[lints]\nworkspace = true\n"
        ),
    );
}

fn minimal_repo() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, ".repository_root", "a3-cpp repository root marker.\n");
    write(
        root,
        "Cargo.toml",
        r#"[workspace]
resolver = "3"
members = ["crates/*", "tools/*"]

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.100"
license = "UNLICENSED"
publish = false

[workspace.dependencies]
capstone = "0.14"
iced = "0.14.0"
rebyte_core = { path = "crates/rebyte_core" }
rebyte_storage = { path = "crates/rebyte_storage" }
rebyte_ui = { path = "crates/rebyte_ui" }
regex = "1"
rusqlite = { version = "0.43.0", features = ["bundled"] }
unicorn-engine = { version = "2.1.5" }
walkdir = "2"

[workspace.lints.rust]
unsafe_code = "forbid"
"#,
    );
    write_manifest(
        root,
        "crates/rebyte_storage/Cargo.toml",
        "rebyte_storage",
        "storage",
        "rusqlite = { workspace = true }\n",
    );
    write(
        root,
        "crates/rebyte_storage/src/lib.rs",
        "#![forbid(unsafe_code)]\n",
    );
    write(
        root,
        "crates/rebyte_storage/README.md",
        "# rebyte_storage\n",
    );

    write_manifest(
        root,
        "crates/rebyte_core/Cargo.toml",
        "rebyte_core",
        "core",
        "",
    );
    write(
        root,
        "crates/rebyte_core/src/lib.rs",
        "#![forbid(unsafe_code)]\n#[cfg(test)]\nmod tests;\n",
    );
    write(root, "crates/rebyte_core/src/tests/mod.rs", "");
    write(root, "crates/rebyte_core/README.md", "# rebyte_core\n");

    write_manifest(
        root,
        "crates/rebyte_ui/Cargo.toml",
        "rebyte_ui",
        "ui",
        "iced = { workspace = true }\nrebyte_core = { workspace = true }\n",
    );
    write(
        root,
        "crates/rebyte_ui/src/lib.rs",
        "#![forbid(unsafe_code)]\n",
    );
    write(root, "crates/rebyte_ui/README.md", "# rebyte_ui\n");

    write(
        root,
        "crates/rebyte/Cargo.toml",
        r#"[package]
name = "rebyte"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[package.metadata.boundary]
role = "app"

[features]
default = ["ui"]
ui = ["dep:rebyte_ui"]

[[bin]]
name = "rebyte"
path = "src/main.rs"

[dependencies]
capstone = { workspace = true }
rebyte_core = { workspace = true }
rebyte_ui = { workspace = true, optional = true }
unicorn-engine = { workspace = true }

[lints]
workspace = true
"#,
    );
    write(
        root,
        "crates/rebyte/src/lib.rs",
        "#![forbid(unsafe_code)]\n",
    );
    write(
        root,
        "crates/rebyte/src/main.rs",
        "#![forbid(unsafe_code)]\nfn main() {}\n",
    );
    write(root, "crates/rebyte/README.md", "# rebyte\n");

    write_manifest(
        root,
        "tools/xtask/Cargo.toml",
        "xtask",
        "repo-tool",
        "regex = { workspace = true }\nwalkdir = { workspace = true }\n",
    );
    write(
        root,
        "tools/xtask/src/main.rs",
        "#![forbid(unsafe_code)]\nfn main() {}\n",
    );
    write(root, "tools/xtask/README.md", "# xtask\n");

    write(
        root,
        "README.md",
        "# Title\n\nSee [Guide](/documentation/guide_doc.md#overview) and `rebyte status` and `cargo xtask check all`.\n",
    );
    write(
        root,
        "documentation/guide_doc.md",
        "# Guide\n\n**Status:** live\n\n## Overview\n\nBody.\n",
    );
    let init = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(root)
        .status()
        .unwrap();
    assert!(init.success());
    dir
}

#[test]
fn minimal_valid_repo_passes_every_law() {
    let repo = minimal_repo();
    let report = run_all(repo.path(), None);
    assert_eq!(report.verdict, Verdict::Held, "{:?}", report.outcomes);
}

#[test]
fn missing_root_fails_closed_as_not_run() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = run_law(dir.path(), "crate-tiers");
    assert_eq!(outcome.verdict, Verdict::NotRun);
    assert_eq!(outcome.verdict.exit_code(), 2);

    let unknown = run_law(dir.path(), "not-a-real-law");
    assert_eq!(unknown.verdict, Verdict::NotRun);
}

#[test]
fn firewalls_reject_misplaced_externals_and_ui_coupling_to_rebyte() {
    let repo = minimal_repo();
    write(
        repo.path(),
        "crates/rebyte_ui/Cargo.toml",
        r#"[package]
name = "rebyte_ui"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[package.metadata.boundary]
role = "ui"

[dependencies]
notify = { workspace = true }
rebyte = { workspace = true }
rusqlite = { workspace = true }
unicorn-engine = { workspace = true }

[lints]
workspace = true
"#,
    );
    let outcome = run_law(repo.path(), "crate-tiers");
    assert_eq!(outcome.verdict, Verdict::Failed);
    let msgs: Vec<&str> = outcome
        .findings
        .iter()
        .map(|f| f.message.as_str())
        .collect();
    assert!(
        msgs.iter()
            .any(|m| m.contains("UI firewall") && m.contains("rebyte")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m.contains("banned external crate") && m.contains("notify")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m.contains("external firewall") && m.contains("rusqlite")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m.contains("external firewall") && m.contains("unicorn-engine")),
        "{msgs:?}"
    );
}

#[test]
fn iroh_stays_inside_the_peer_crate_and_the_peer_crate_sees_only_storage() {
    let repo = minimal_repo();
    write_manifest(
        repo.path(),
        "crates/rebyte_peer/Cargo.toml",
        "rebyte_peer",
        "net",
        "iroh = { workspace = true }\nrebyte_core = { workspace = true }\n",
    );
    write(
        repo.path(),
        "crates/rebyte_peer/src/lib.rs",
        "#![forbid(unsafe_code)]\n",
    );
    write(
        repo.path(),
        "crates/rebyte_peer/README.md",
        "# rebyte_peer\n",
    );
    write_manifest(
        repo.path(),
        "crates/rebyte_core/Cargo.toml",
        "rebyte_core",
        "core",
        "iroh-relay = { workspace = true }\nrebyte_storage = { workspace = true }\n",
    );
    let outcome = run_law(repo.path(), "crate-tiers");
    let msgs: Vec<&str> = outcome
        .findings
        .iter()
        .map(|f| f.message.as_str())
        .collect();
    assert!(
        msgs.contains(&"external firewall: `rebyte_core` cannot depend on `iroh-relay`"),
        "{msgs:?}"
    );
    assert!(
        msgs.contains(
            &"flat crate firewall: `rebyte_peer` (role `net`) cannot depend on `rebyte_core`"
        ),
        "{msgs:?}"
    );
    assert!(
        !msgs
            .iter()
            .any(|m| m.contains("`rebyte_peer` cannot depend on `iroh`")),
        "{msgs:?}"
    );
}

#[test]
fn nested_legacy_crate_dir_and_missing_forbid_unsafe_are_rejected() {
    let repo = minimal_repo();
    write(
        repo.path(),
        "Cargo.toml",
        r#"[workspace]
resolver = "3"
members = ["crates/*", "tools/*"]

[workspace.dependencies]
rebyte_core = { path = "crates/rebyte_core" }
rebyte_storage = { path = "crates/rebyte_storage" }
rebyte_ui = { path = "crates/rebyte_ui" }

[workspace.lints.rust]
unsafe_code = "deny"
"#,
    );
    write(
        repo.path(),
        "crates/foundation/legacy/Cargo.toml",
        r#"[package]
name = "legacy"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[package.metadata.boundary]
role = "core"

[lints]
workspace = true
"#,
    );
    write(
        repo.path(),
        "crates/foundation/legacy/src/lib.rs",
        "#![forbid(unsafe_code)]\n",
    );
    let outcome = run_law(repo.path(), "crate-tiers");
    assert_eq!(outcome.verdict, Verdict::Failed);
    let msgs: Vec<&str> = outcome
        .findings
        .iter()
        .map(|f| f.message.as_str())
        .collect();
    assert!(
        msgs.iter()
            .any(|m| m.contains("nested category directories are retired")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("unsafe_code = \"forbid\"")),
        "{msgs:?}"
    );
}

#[test]
fn xtask_isolation_rejects_crates_dep_and_forbidden_externals() {
    let repo = minimal_repo();
    write(
        repo.path(),
        "tools/xtask/Cargo.toml",
        r#"[package]
name = "xtask"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[package.metadata.boundary]
role = "repo-tool"

[dependencies]
rebyte_storage = { workspace = true }
serde = { workspace = true }

[lints]
workspace = true
"#,
    );
    let outcome = run_law(repo.path(), "crate-tiers");
    assert_eq!(outcome.verdict, Verdict::Failed);
    let msgs: Vec<&str> = outcome
        .findings
        .iter()
        .map(|f| f.message.as_str())
        .collect();
    assert!(
        msgs.iter()
            .any(|m| m.contains("xtask isolation") && m.contains("rebyte_storage")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m.contains("xtask isolation") && m.contains("serde")),
        "{msgs:?}"
    );
}

#[test]
fn banned_workspace_deps_are_rejected_in_root_and_members() {
    for banned in ["anyhow", "rkyv", "memmap2", "redb", "sqlite-vec", "notify"] {
        let repo = minimal_repo();
        write(
            repo.path(),
            "Cargo.toml",
            &format!(
                r#"[workspace]
resolver = "3"
members = ["crates/*", "tools/*"]

[workspace.dependencies]
rebyte_core = {{ path = "crates/rebyte_core" }}
rebyte_storage = {{ path = "crates/rebyte_storage" }}
rebyte_ui = {{ path = "crates/rebyte_ui" }}
{banned} = "1"

[workspace.lints.rust]
unsafe_code = "forbid"
"#
            ),
        );
        let outcome = run_law(repo.path(), "crate-anatomy");
        assert_eq!(
            outcome.verdict,
            Verdict::Failed,
            "expected {banned} to be rejected"
        );
        assert!(
            outcome.findings.iter().any(|f| f.message.contains(banned)),
            "{:?}",
            outcome.findings
        );
    }
}

#[test]
fn storage_crate_cannot_depend_on_internal_crates_or_omit_forbid_unsafe() {
    let repo = minimal_repo();
    write(
        repo.path(),
        "crates/rebyte_storage/Cargo.toml",
        r#"[package]
name = "rebyte_storage"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[package.metadata.boundary]
role = "storage"

[dependencies]
rebyte_core = { workspace = true }
rusqlite = { workspace = true }

[lints]
workspace = true
"#,
    );
    write(
        repo.path(),
        "crates/rebyte_storage/src/lib.rs",
        "// no forbid\n",
    );
    let outcome = run_law(repo.path(), "crate-tiers");
    assert_eq!(outcome.verdict, Verdict::Failed);
    let msgs: Vec<&str> = outcome
        .findings
        .iter()
        .map(|f| f.message.as_str())
        .collect();
    assert!(
        msgs.iter().any(|m| m.contains("flat crate firewall")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("#![forbid(unsafe_code)]")),
        "{msgs:?}"
    );
}

#[test]
fn crate_anatomy_requires_readme_and_workspace_inheritance() {
    let repo = minimal_repo();
    std::fs::remove_file(repo.path().join("crates/rebyte_core/README.md")).unwrap();
    let outcome = run_law(repo.path(), "crate-anatomy");
    assert_eq!(outcome.verdict, Verdict::Failed);
    assert!(
        outcome
            .findings
            .iter()
            .any(|f| f.message.contains("missing a README.md"))
    );
}

#[test]
fn test_file_reachability_flags_orphaned_tests_rs() {
    let repo = minimal_repo();
    write(repo.path(), "crates/rebyte_ui/src/tests.rs", "");
    let outcome = run_law(repo.path(), "test-file-reachability");
    assert_eq!(outcome.verdict, Verdict::Failed);
}

#[test]
fn test_file_reachability_checks_mirrored_tests_folders_and_submodules() {
    let repo = minimal_repo();
    write(
        repo.path(),
        "crates/rebyte_ui/src/lib.rs",
        "#![forbid(unsafe_code)]\n#[cfg(test)]\nmod tests;\n",
    );
    write(
        repo.path(),
        "crates/rebyte_ui/src/tests/mod.rs",
        "mod fixtures;\nmod theme;\n",
    );
    write(repo.path(), "crates/rebyte_ui/src/tests/fixtures.rs", "");
    write(repo.path(), "crates/rebyte_ui/src/tests/theme.rs", "");
    assert_eq!(
        run_law(repo.path(), "test-file-reachability").verdict,
        Verdict::Held
    );

    // An undeclared submodule inside `src/tests/` must fail.
    write(repo.path(), "crates/rebyte_ui/src/tests/orphan.rs", "");
    let orphaned = run_law(repo.path(), "test-file-reachability");
    assert_eq!(orphaned.verdict, Verdict::Failed);
    assert!(
        orphaned
            .findings
            .iter()
            .any(|f| f.message.contains("orphan.rs")),
        "{:?}",
        orphaned.findings
    );

    // An undeclared `tests/mod.rs` inside a nested module must also fail.
    std::fs::remove_file(repo.path().join("crates/rebyte_ui/src/tests/orphan.rs")).unwrap();
    write(repo.path(), "crates/rebyte_ui/src/panels/mod.rs", "");
    write(repo.path(), "crates/rebyte_ui/src/panels/tests/mod.rs", "");
    let unwired_dir = run_law(repo.path(), "test-file-reachability");
    assert_eq!(unwired_dir.verdict, Verdict::Failed);
    assert!(
        unwired_dir
            .findings
            .iter()
            .any(|f| f.message.contains("tests/mod.rs")),
        "{:?}",
        unwired_dir.findings
    );
}

#[test]
fn module_layout_flags_file_beside_folder_and_folder_without_mod_rs() {
    let repo = minimal_repo();
    // Valid folder module with nested `tests/mod.rs` and crate-level `tests/` without `mod.rs`.
    write(
        repo.path(),
        "crates/rebyte_core/src/good/mod.rs",
        "#[cfg(test)]\nmod tests;\n",
    );
    write(
        repo.path(),
        "crates/rebyte_core/src/good/tests/mod.rs",
        "mod case;\n",
    );
    write(repo.path(), "crates/rebyte_core/src/good/tests/case.rs", "");
    write(
        repo.path(),
        "crates/rebyte_core/tests/integration.rs",
        "#[test]\nfn ok() {}\n",
    );
    assert_eq!(
        run_law(repo.path(), "module-layout").verdict,
        Verdict::Held,
        "valid module folders and crate-level tests/ should pass"
    );

    // Rule 1 + Rule 2 + removed test-file-reachability allowance: `foo.rs` beside `foo/tests.rs`.
    write(
        repo.path(),
        "crates/rebyte_core/src/split_mod.rs",
        "#[cfg(test)]\nmod tests;\n",
    );
    write(repo.path(), "crates/rebyte_core/src/split_mod/tests.rs", "");
    // Rule 2 on a `tests/` folder under `src/` without `mod.rs`.
    write(repo.path(), "crates/rebyte_core/src/bare_tests/mod.rs", "");
    write(
        repo.path(),
        "crates/rebyte_core/src/bare_tests/tests/case.rs",
        "",
    );

    let layout = run_law(repo.path(), "module-layout");
    assert_eq!(layout.verdict, Verdict::Failed);
    assert!(
        layout
            .findings
            .iter()
            .all(|f| f.severity == Severity::Error),
        "{:?}",
        layout.findings
    );
    let msgs: Vec<&str> = layout.findings.iter().map(|f| f.message.as_str()).collect();
    assert!(
        msgs.iter()
            .any(|m| m.contains("sits beside sibling folder")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter()
            .filter(|m| m.contains("must contain `mod.rs`"))
            .count()
            >= 2,
        "{msgs:?}"
    );

    // `test-file-reachability` must no longer accept `split_mod.rs` declaring `mod tests;`.
    let reach = run_law(repo.path(), "test-file-reachability");
    assert_eq!(reach.verdict, Verdict::Failed);
}

#[test]
fn module_layout_enforces_branch_vs_leaf_rule() {
    let repo = minimal_repo();
    // Valid branch/leaf structure under `rebyte_storage` (`lib.rs` + `error.rs` at crate root,
    // branch folder `core/` with only `mod.rs` + leaf subfolder `database/`).
    write(repo.path(), "crates/rebyte_storage/src/error.rs", "");
    write(repo.path(), "crates/rebyte_storage/src/core/mod.rs", "");
    write(
        repo.path(),
        "crates/rebyte_storage/src/core/database/mod.rs",
        "",
    );
    write(
        repo.path(),
        "crates/rebyte_storage/src/core/database/db.rs",
        "",
    );
    assert_eq!(
        run_law(repo.path(), "module-layout").verdict,
        Verdict::Held,
        "strict branch-vs-leaf tree should hold"
    );

    // Loose `.rs` files beside subdirectories in crate root `src/` (including `rebyte` and `xtask`)
    // and inside nested branch folders must fail.
    write(repo.path(), "crates/rebyte_storage/src/loose_root.rs", "");
    write(
        repo.path(),
        "crates/rebyte_storage/src/core/loose_branch.rs",
        "",
    );
    write(repo.path(), "crates/rebyte/src/engines/mod.rs", "");
    write(repo.path(), "crates/rebyte/src/loose_rebyte.rs", "");
    write(repo.path(), "tools/xtask/src/commands/mod.rs", "");
    write(repo.path(), "tools/xtask/src/loose_xtask.rs", "");
    let failed = run_law(repo.path(), "module-layout");
    assert_eq!(failed.verdict, Verdict::Failed);
    let msgs: Vec<&str> = failed.findings.iter().map(|f| f.message.as_str()).collect();
    assert!(msgs.iter().any(|m| m.contains("loose_root.rs")), "{msgs:?}");
    assert!(
        msgs.iter().any(|m| m.contains("loose_branch.rs")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("loose_rebyte.rs")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("loose_xtask.rs")),
        "{msgs:?}"
    );
}

#[test]
fn history_residue_flags_retired_tokens_in_rs_and_skips_frozen_docs() {
    let repo = minimal_repo();
    let token = format!("{} 4 port", "Stage");
    write(
        repo.path(),
        "crates/rebyte_core/src/lib.rs",
        &format!("#![forbid(unsafe_code)]\n// {token}\n#[cfg(test)]\nmod tests;\n"),
    );
    write(
        repo.path(),
        "documentation/old_notes.md",
        &format!("# Old Notes\n\n**Status:** frozen record\n\n{token}\n"),
    );
    let outcome = run_law(repo.path(), "history-residue");
    assert_eq!(outcome.verdict, Verdict::Failed);
    assert_eq!(outcome.findings.len(), 1);
}

#[test]
fn no_duplicate_tooling_flags_scripts_in_crates_tools_or_root() {
    let repo = minimal_repo();
    write(repo.path(), ".rebyte/tools/ok.py", "pass\n");
    write(repo.path(), "helper.py", "print('hi')\n");
    write(repo.path(), "tools/xtask/leak.sh", "echo hi\n");
    let outcome = run_law(repo.path(), "no-duplicate-tooling");
    assert_eq!(outcome.verdict, Verdict::Failed);
    assert_eq!(outcome.findings.len(), 2);
}

#[test]
fn doc_links_flags_relative_links_bad_anchors_and_stale_subcommands() {
    let repo = minimal_repo();
    write(
        repo.path(),
        "README.md",
        "# Title\n\n[Bad](relative.md) and [Missing](/documentation/guide_doc.md#missing) and `rebyte serve` and `rebyte dashboard`.\n",
    );
    let outcome = run_law(repo.path(), "doc-links");
    assert_eq!(outcome.verdict, Verdict::Failed);
    assert!(outcome.findings.len() >= 4, "{:?}", outcome.findings);
}

#[test]
fn file_length_enforces_prod_and_test_line_limits() {
    let repo = minimal_repo();
    write(
        repo.path(),
        "crates/rebyte_ui/src/lib.rs",
        &format!("#![forbid(unsafe_code)]\n{}", "// line\n".repeat(499)),
    );
    write(
        repo.path(),
        "crates/rebyte_core/src/tests.rs",
        &"// line\n".repeat(1000),
    );
    let held = run_law(repo.path(), "file-length");
    assert_eq!(held.verdict, Verdict::Held, "{:?}", held.findings);
    assert!(held.findings.is_empty());

    write(
        repo.path(),
        "crates/rebyte_ui/src/lib.rs",
        &format!("#![forbid(unsafe_code)]\n{}", "// line\n".repeat(500)),
    );
    write(
        repo.path(),
        "crates/rebyte_core/src/tests.rs",
        &"// line\n".repeat(1001),
    );
    let failed = run_law(repo.path(), "file-length");
    assert_eq!(failed.verdict, Verdict::Failed);
    assert_eq!(failed.findings.len(), 2, "{:?}", failed.findings);
    assert!(
        failed
            .findings
            .iter()
            .all(|f| f.severity == Severity::Error)
    );
}

#[test]
fn folder_readme_requires_crate_and_nested_src_area_readmes() {
    let repo = minimal_repo();
    write(repo.path(), "crates/rebyte_core/src/leaf/mod.rs", "");
    write(repo.path(), "crates/rebyte_core/src/leaf/tests/mod.rs", "");
    write(
        repo.path(),
        "crates/rebyte_core/src/tests/nested/mod.rs",
        "",
    );
    assert_eq!(
        run_law(repo.path(), "folder-readme").verdict,
        Verdict::Held,
        "leaf src/ folder with only tests/ and src/tests/ should not require README.md"
    );

    // Depth-2 ECS subsystem folders under `engines/` and `systems/` with non-test subdirs need README.md.
    write(
        repo.path(),
        "crates/rebyte/src/engines/README.md",
        "# eng\n",
    );
    write(repo.path(), "crates/rebyte/src/engines/mod.rs", "");
    write(repo.path(), "crates/rebyte/src/engines/emulator/mod.rs", "");
    write(
        repo.path(),
        "crates/rebyte/src/engines/emulator/hooks/mod.rs",
        "",
    );
    let missing_subsys = run_law(repo.path(), "folder-readme");
    assert_eq!(missing_subsys.verdict, Verdict::Failed);
    assert!(
        missing_subsys
            .findings
            .iter()
            .any(|f| f.message.contains("engines/emulator")),
        "{:?}",
        missing_subsys.findings
    );
    write(
        repo.path(),
        "crates/rebyte/src/engines/emulator/README.md",
        "# emu\n",
    );
    assert_eq!(run_law(repo.path(), "folder-readme").verdict, Verdict::Held);

    write(repo.path(), "crates/rebyte_core/src/area/mod.rs", "");
    write(repo.path(), "crates/rebyte_core/src/area/sub/mod.rs", "");
    let missing_area = run_law(repo.path(), "folder-readme");
    assert_eq!(missing_area.verdict, Verdict::Failed);
    assert_eq!(missing_area.findings.len(), 1);
    assert_eq!(missing_area.findings[0].severity, Severity::Error);

    write(
        repo.path(),
        "crates/rebyte_core/src/area/README.md",
        "# area\n",
    );
    assert_eq!(run_law(repo.path(), "folder-readme").verdict, Verdict::Held);

    std::fs::remove_file(repo.path().join("crates/rebyte_ui/README.md")).unwrap();
    let missing_crate = run_law(repo.path(), "folder-readme");
    assert_eq!(missing_crate.verdict, Verdict::Failed);
    assert_eq!(missing_crate.findings.len(), 1);
    assert_eq!(missing_crate.findings[0].severity, Severity::Error);
}

#[test]
fn boundary_metadata_rejects_legacy_layout_and_extra_keys() {
    let repo = minimal_repo();
    write(
        repo.path(),
        "crates/rebyte_ui/Cargo.toml",
        r#"[package]
name = "rebyte_ui"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[package.metadata.layout]
zone = "crates"
role = "ui"
targets = "any"

[package.metadata.boundary]
role = "ui"
zone = "crates"

[dependencies]
iced = { workspace = true }
rebyte_core = { workspace = true }

[lints]
workspace = true
"#,
    );
    let outcome = run_law(repo.path(), "crate-tiers");
    assert_eq!(outcome.verdict, Verdict::Failed);
    let msgs: Vec<&str> = outcome
        .findings
        .iter()
        .map(|f| f.message.as_str())
        .collect();
    assert!(
        msgs.iter()
            .any(|m| m.contains("[package.metadata.layout]") && m.contains("retired")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m.contains("may only contain `role`") && m.contains("zone")),
        "{msgs:?}"
    );
}

#[test]
fn rebyte_report_firewall_allows_storage_and_core_only_and_forbids_linking_into_crates() {
    let repo = minimal_repo();
    write_manifest(
        repo.path(),
        "tools/rebyte_report/Cargo.toml",
        "rebyte_report",
        "repo-tool",
        "rebyte_core = { workspace = true }\nrebyte_storage = { workspace = true }\n",
    );
    write(
        repo.path(),
        "tools/rebyte_report/src/main.rs",
        "#![forbid(unsafe_code)]\nfn main() {}\n",
    );
    write(
        repo.path(),
        "tools/rebyte_report/README.md",
        "# rebyte_report\n",
    );
    assert_eq!(
        run_law(repo.path(), "crate-tiers").verdict,
        Verdict::Held,
        "valid tools/rebyte_report should pass crate-tiers"
    );

    // Depending on `rebyte` or `iced` in `rebyte_report` must fail.
    write_manifest(
        repo.path(),
        "tools/rebyte_report/Cargo.toml",
        "rebyte_report",
        "repo-tool",
        "rebyte = { workspace = true }\niced = { workspace = true }\n",
    );
    let outcome = run_law(repo.path(), "crate-tiers");
    assert_eq!(outcome.verdict, Verdict::Failed);
    assert!(outcome.findings.len() >= 2, "{:?}", outcome.findings);
}

#[test]
fn central_env_config_forbids_scattered_env_reads_and_respects_allowlist() {
    let repo = minimal_repo();
    write(
        repo.path(),
        "crates/rebyte_core/src/resources/config/env.rs",
        "pub fn load() { let _ = std::env::var(\"REBYTE_OWNER\"); }\n",
    );
    write(
        repo.path(),
        "crates/rebyte/build.rs",
        "fn main() { let _ = std::env::var(\"CARGO_CFG_TARGET_OS\"); }\n",
    );
    write(
        repo.path(),
        "crates/rebyte_core/src/resources/workspace/files.rs",
        "pub fn which() { let _ = std::env::var_os(\"PATH\"); }\n",
    );
    write(
        repo.path(),
        "crates/rebyte/src/lib.rs",
        "#![forbid(unsafe_code)]\n// std::env::var in comment is ignored\n#[cfg(test)]\nmod t { fn f() { let _ = std::env::var(\"OK_IN_TEST\"); } }\n",
    );
    assert_eq!(
        run_law(repo.path(), "central-env-config").verdict,
        Verdict::Held
    );

    write(
        repo.path(),
        "crates/rebyte/src/lib.rs",
        "#![forbid(unsafe_code)]\npub fn bad() { let _ = std::env::var(\"SECRET\"); }\n",
    );
    let outcome = run_law(repo.path(), "central-env-config");
    assert_eq!(outcome.verdict, Verdict::Failed);
    assert_eq!(outcome.findings.len(), 1, "{:?}", outcome.findings);
}

#[test]
fn no_loose_state_files_forbids_roadmap_scraping_and_legacy_files_outside_legacy_reader() {
    let repo = minimal_repo();
    let legacy_path = ["paths", ".json"].concat();
    let roadmap_table = ["roadmap", "_claims"].concat();
    write(
        repo.path(),
        "crates/rebyte_core/src/resources/config/legacy.rs",
        &format!("const P: &str = \"{legacy_path}\";\n"),
    );
    write(
        repo.path(),
        "crates/rebyte_storage/src/core/schema/tables.rs",
        &format!("const DROP: &str = \"DROP TABLE IF EXISTS {roadmap_table};\";\n"),
    );
    assert_eq!(
        run_law(repo.path(), "no-loose-state-files").verdict,
        Verdict::Held
    );

    let bad_quota = ["gemini-quota", ".json"].concat();
    write(
        repo.path(),
        "crates/rebyte/src/lib.rs",
        &format!("#![forbid(unsafe_code)]\nconst Q: &str = \"{bad_quota}\";\n"),
    );
    write(
        repo.path(),
        "crates/rebyte_storage/src/core/schema/tables.rs",
        &format!("const CREATE: &str = \"CREATE TABLE {roadmap_table} (a TEXT);\";\n"),
    );
    let outcome = run_law(repo.path(), "no-loose-state-files");
    assert_eq!(outcome.verdict, Verdict::Failed);
    assert_eq!(outcome.findings.len(), 2, "{:?}", outcome.findings);
}
