//! Shared scoped `git` command, status, staging, commit, and push helpers.

use std::path::Path;
use std::process::Command;

#[cfg(test)]
mod tests;

/// Runs `git <args>` in `root`, failing with a service error on non-zero exit.
pub fn run_git(root: &Path, args: &[&str]) -> Result<(), crate::Error> {
    let status = Command::new("git")
        .args(args)
        .current_dir(root)
        .status()
        .map_err(|error| crate::Error::Service(format!("running git: {error}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(crate::Error::Service(format!(
            "git {} failed (exit {})",
            args.join(" "),
            status.code().unwrap_or(1)
        )))
    }
}

/// Returns `true` when `git status --porcelain -- <paths>` reports any staged, modified, or untracked change.
pub fn has_changes(root: &Path, paths: &[&str]) -> Result<bool, crate::Error> {
    if paths.is_empty() {
        return Ok(false);
    }
    let output = Command::new("git")
        .args(["status", "--porcelain", "--"])
        .args(paths)
        .current_dir(root)
        .output()
        .map_err(|error| crate::Error::Service(format!("running git: {error}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim();
        return Err(crate::Error::Service(if detail.is_empty() {
            format!(
                "git status --porcelain -- {} failed (exit {})",
                paths.join(" "),
                output.status.code().unwrap_or(1)
            )
        } else {
            format!("git status failed: {detail}")
        }));
    }
    Ok(!String::from_utf8_lossy(&output.stdout).trim().is_empty())
}

/// Stages `paths` with `git add -- <paths>`.
pub fn stage_paths(root: &Path, paths: &[&str]) -> Result<(), crate::Error> {
    if paths.is_empty() {
        return Ok(());
    }
    let status = Command::new("git")
        .args(["add", "--"])
        .args(paths)
        .current_dir(root)
        .status()
        .map_err(|error| crate::Error::Service(format!("git add failed: {error}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(crate::Error::Service(format!(
            "git add -- {} failed (exit {})",
            paths.join(" "),
            status.code().unwrap_or(1)
        )))
    }
}

/// Commits strictly `paths` via `git commit --only [-q] -m <message> -- <paths>`, leaving other staged files untouched.
pub fn commit_only(
    root: &Path,
    paths: &[&str],
    message: &str,
    quiet: bool,
) -> Result<(), crate::Error> {
    let mut cmd = Command::new("git");
    cmd.args(["commit", "--only"]);
    if quiet {
        cmd.arg("--quiet");
    }
    let status = cmd
        .args(["-m", message, "--"])
        .args(paths)
        .current_dir(root)
        .status()
        .map_err(|error| crate::Error::Service(format!("git commit failed: {error}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(crate::Error::Service(format!(
            "git commit failed (exit {})",
            status.code().unwrap_or(1)
        )))
    }
}

/// Pushes `HEAD` to `origin`, returning the raw `git push` process exit code.
pub fn push_head(root: &Path) -> Result<i32, crate::Error> {
    let status = Command::new("git")
        .args(["push", "origin", "HEAD"])
        .current_dir(root)
        .status()
        .map_err(|error| crate::Error::Service(format!("running git: {error}")))?;
    Ok(status.code().unwrap_or(1))
}
