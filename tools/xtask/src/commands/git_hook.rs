//! `cargo xtask install-hooks`: installs the repository `pre-commit` and `prepare-commit-msg`
//! hooks.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::process::run_cmd;

pub(crate) fn install_hooks(root: &Path) -> Result<i32, String> {
    let unset = Command::new("git")
        .args(["config", "--get", "core.hooksPath"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("running git config: {e}"))?;
    if unset.status.success() {
        let rc = run_cmd(root, "git", &["config", "--unset", "core.hooksPath"])?;
        if rc != 0 {
            return Err("failed to unset legacy `core.hooksPath`".to_string());
        }
    }

    for (name, header, body) in [
        ("pre-commit", PRE_COMMIT_HEADER, PRE_COMMIT),
        (
            "prepare-commit-msg",
            PREPARE_COMMIT_MSG_HEADER,
            PREPARE_COMMIT_MSG,
        ),
    ] {
        let hook_path = hook_path(root, name)?;
        if let Some(parent) = hook_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("creating {}: {e}", parent.display()))?;
        }
        let script = format!("#!/bin/sh\n{header}hook={name}\n{HOOK_PRELUDE}{body}");
        std::fs::write(&hook_path, script)
            .map_err(|e| format!("writing {}: {e}", hook_path.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hook_path, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("chmod {}: {e}", hook_path.display()))?;
        }
        println!("installed {}", hook_path.display());
    }
    Ok(0)
}

fn hook_path(root: &Path, name: &str) -> Result<PathBuf, String> {
    let out = Command::new("git")
        .args(["rev-parse", "--git-path", &format!("hooks/{name}")])
        .current_dir(root)
        .output()
        .map_err(|e| format!("resolving {name} hook path: {e}"))?;
    if !out.status.success() {
        return Err(format!("git rev-parse --git-path hooks/{name} failed"));
    }
    let rel = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok(if Path::new(&rel).is_absolute() {
        PathBuf::from(rel)
    } else {
        root.join(rel)
    })
}

/// Shared by both hooks: finds the checkout roots and a built `rebyte` binary.
const HOOK_PRELUDE: &str = r#"set -eu

root="$(git rev-parse --show-toplevel)"
# A branch without the engine tree (the log's export files) has nothing for these hooks to do.
[ -d "$root/engine" ] || exit 0
git_common="$(git rev-parse --git-common-dir)"
case "$git_common" in
    /*|[A-Za-z]:/*|[A-Za-z]:\\*) main_root="$(cd "$git_common/.." && pwd)" ;;
    *) main_root="$(cd "$root/$git_common/.." && pwd)" ;;
esac

# find_bin NAME: prints the path of a built NAME binary (this checkout's build first), or fails.
find_bin() {
    for dir in "$root/target/release" "$main_root/.rebyte/bin"; do
        for file in "$dir/$1" "$dir/$1.exe"; do
            if [ -x "$file" ]; then
                printf '%s\n' "$file"
                return 0
            fi
        done
    done
    command -v "$1"
}

rebyte="$(find_bin rebyte)" || {
    echo "$hook: no rebyte binary; build it with: cargo build --locked --release -p rebyte" >&2
    exit 1
}

"#;

const PRE_COMMIT_HEADER: &str = "\
# Regenerates documentation/status/*.svg when the data state (`rebyte data id`), the staged
# engine/ tree or the SVG files changed since this checkout last generated them.
";

/// The SVGs depend on the data state and on the checked-out sources (a verdict holds only for
/// the source hash it was reached on), so both are part of the stamp. Without a built
/// `rebyte-report` the hook skips the redraw instead of compiling one.
const PRE_COMMIT: &str = r#"svgs() {
    cat "$root/documentation/status"/status-*.svg 2>/dev/null | git hash-object --stdin
}
state="$("$rebyte" data id)"
tree="$(git write-tree --prefix=engine/)"
stamp="$(git rev-parse --git-path rebyte-status-svgs)"
if [ -f "$stamp" ] && [ "$(cat "$stamp")" = "$state $tree $(svgs)" ]; then
    exit 0
fi

# Uses an already built rebyte-report; the hook never compiles.
report="$(find_bin rebyte-report)" || {
    echo "$hook: no rebyte-report binary; status pictures not redrawn (cargo build --locked --release -p rebyte_report)" >&2
    exit 0
}
"$report" "$root/documentation/status"
git add "$root/documentation/status"/status-*.svg
printf '%s\n' "$state $tree $(svgs)" > "$stamp"
"#;

const PREPARE_COMMIT_MSG_HEADER: &str = "\
# Records the current data state (`rebyte data mark`) and adds it to the commit message as the
# `Rebyte-Data: <id>` trailer, replacing an older one (amend, rebase, cherry-pick).
";

const PREPARE_COMMIT_MSG: &str = r#"id="$("$rebyte" data mark)"
git interpret-trailers --in-place --if-exists replace --trailer "Rebyte-Data: $id" "$1"
"#;
