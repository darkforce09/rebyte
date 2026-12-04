//! Unit tests for shared scoped `git` status, staging, and `--only` commit helpers.

use std::path::Path;
use std::process::Command;

use super::{commit_only, has_changes, run_git, stage_paths};

fn git_stdout(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn scoped_stage_and_commit_only_preserves_unrelated_staged_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    run_git(root, &["init"]).unwrap();
    run_git(root, &["config", "user.name", "rebyte-test"]).unwrap();
    run_git(root, &["config", "user.email", "rebyte-test@example.com"]).unwrap();
    run_git(root, &["config", "commit.gpgsign", "false"]).unwrap();

    std::fs::write(root.join("README.md"), "init\n").unwrap();
    stage_paths(root, &["README.md"]).unwrap();
    commit_only(root, &["README.md"], "initial", true).unwrap();
    assert!(!has_changes(root, &["README.md"]).unwrap());
    assert!(!has_changes(root, &[]).unwrap());

    std::fs::write(root.join("other.txt"), "staged elsewhere\n").unwrap();
    stage_paths(root, &["other.txt"]).unwrap();

    std::fs::write(root.join("target.txt"), "v1\n").unwrap();
    assert!(has_changes(root, &["target.txt"]).unwrap());
    stage_paths(root, &["target.txt"]).unwrap();
    commit_only(root, &["target.txt"], "update target", true).unwrap();

    assert_eq!(git_stdout(root, &["rev-list", "--count", "HEAD"]), "2");
    assert_eq!(
        git_stdout(root, &["show", "--name-only", "--pretty=", "HEAD"]),
        "target.txt"
    );
    assert_eq!(
        git_stdout(root, &["diff", "--cached", "--name-only"]),
        "other.txt"
    );
    assert!(!has_changes(root, &["target.txt"]).unwrap());
}
