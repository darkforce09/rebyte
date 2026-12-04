//! Structural C-level diff between original PE64 Kuna pseudo-C and compiled trial COFF `.obj`
//! Kuna pseudo-C (`~0.14 s`), fed into retry prompts on `differs` / `not-covered` attempts.

use std::path::Path;

use super::KunaInstall;
use super::runner::{KunaRunner, SubprocessKunaRunner};

/// Extracts the function body lines after Kuna's leading `typedef`/`struct` preamble, stripping
/// trailing inline comments so structural differences stand out cleanly.
pub(super) fn normalized_body_lines(code: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut in_body = false;
    let mut in_struct = false;
    for raw in code.lines() {
        let t = raw.trim();
        if !in_body {
            if t.starts_with("typedef ") {
                continue;
            }
            if t.starts_with("struct ") && t.ends_with('{') {
                in_struct = true;
                continue;
            }
            if in_struct {
                if t == "};" {
                    in_struct = false;
                }
                continue;
            }
            if t.is_empty() {
                continue;
            }
            in_body = true;
        }
        let no_comment = t.split("//").next().unwrap_or(t).trim_end();
        if !no_comment.is_empty() {
            lines.push(no_comment.to_string());
        }
    }
    lines
}

/// Computes a compact unified structural diff between original PE64 Kuna pseudo-C and the
/// compiled trial `.obj` Kuna pseudo-C, returning `None` if identical or empty.
pub fn format_kuna_obj_diff(
    orig_kuna_c: &str,
    recomp_obj_c: &str,
    max_changed_lines: usize,
) -> Option<String> {
    let a = normalized_body_lines(orig_kuna_c);
    let b = normalized_body_lines(recomp_obj_c);
    if a.is_empty() || b.is_empty() || a == b {
        return None;
    }
    // Cap DP matrix at 300 lines per side to guarantee sub-millisecond diffing.
    let a_slice = &a[..a.len().min(300)];
    let b_slice = &b[..b.len().min(300)];
    let m = a_slice.len();
    let n = b_slice.len();
    let mut dp = vec![vec![0u16; n + 1]; m + 1];
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            dp[i][j] = if a_slice[i] == b_slice[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let mut diff_lines: Vec<String> = Vec::new();
    let mut i = 0;
    let mut j = 0;
    let mut changed = 0usize;
    while i < m || j < n {
        if i < m && j < n && a_slice[i] == b_slice[j] {
            i += 1;
            j += 1;
        } else if j < n && (i == m || dp[i][j + 1] >= dp[i + 1][j]) {
            if changed < max_changed_lines {
                diff_lines.push(format!("+ {}", b_slice[j]));
            }
            changed += 1;
            j += 1;
        } else {
            if changed < max_changed_lines {
                diff_lines.push(format!("- {}", a_slice[i]));
            }
            changed += 1;
            i += 1;
        }
    }
    if diff_lines.is_empty() {
        return None;
    }
    let truncated_note = if changed > max_changed_lines {
        format!(
            "\n... ({} more changed lines omitted)",
            changed - max_changed_lines
        )
    } else {
        String::new()
    };
    Some(format!(
        "### Structural Decompiler Diff (Kuna: `-` original PE64 vs `+` your compiled `.obj`)\n```diff\n{}{truncated_note}\n```",
        diff_lines.join("\n")
    ))
}

/// Decompiles `obj_path` via Kuna (`~0.14 s`), locates the target `FUN_<address:x>` function,
/// and returns a compact structural C diff against `orig_kuna_c`.
pub fn diff_trial_obj(
    install: &KunaInstall,
    tmp_dir: &Path,
    obj_path: &Path,
    target_va: u64,
    orig_kuna_c: &str,
) -> Option<String> {
    let runner = SubprocessKunaRunner::new(install.clone(), tmp_dir.to_path_buf());
    diff_trial_obj_with(&runner, obj_path, target_va, orig_kuna_c)
}

/// Testable entry point using any [`KunaRunner`].
pub fn diff_trial_obj_with(
    runner: &dyn KunaRunner,
    obj_path: &Path,
    target_va: u64,
    orig_kuna_c: &str,
) -> Option<String> {
    let batch = runner.decompile_coff_obj(obj_path).ok()?;
    let needle = format!("FUN_{target_va:x}");
    let matched = batch
        .functions
        .iter()
        .find(|f| {
            f.name.contains(&needle) || f.code.as_deref().is_some_and(|c| c.contains(&needle))
        })
        .or_else(|| (batch.functions.len() == 1).then(|| &batch.functions[0]))?;
    let recomp_c = matched.code.as_deref()?;
    format_kuna_obj_diff(orig_kuna_c, recomp_c, 36)
}
