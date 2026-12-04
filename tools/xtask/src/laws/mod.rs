//! Static architectural, hygiene, dependency-firewall, and documentation
//! link verification for `a3-cpp`.

mod cargo_manifest;
mod central_env_config;
mod crate_anatomy;
mod crate_discovery;
mod crate_tiers;
mod dependency_firewalls;
mod doc_links;
mod file_length;
mod folder_readme;
mod history_residue;
mod module_layout;
mod no_duplicate_tooling;
mod no_loose_state_files;
mod no_tracked_data_files;
mod test_file_reachability;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use crate::commands::repo_paths;

/// Returns `true` when `name` is a non-empty ASCII `snake_case` identifier.
pub(super) fn is_snake_case(name: &str) -> bool {
    !name.is_empty()
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

pub(crate) const LAWS: [&str; 12] = [
    "crate-tiers",
    "crate-anatomy",
    "module-layout",
    "test-file-reachability",
    "history-residue",
    "no-duplicate-tooling",
    "central-env-config",
    "no-loose-state-files",
    "no-tracked-data-files",
    "file-length",
    "folder-readme",
    "doc-links",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    Held,
    Failed,
    NotRun,
}

impl Verdict {
    pub(crate) fn exit_code(self) -> i32 {
        match self {
            Self::Held => 0,
            Self::Failed => 1,
            Self::NotRun => 2,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Held => "held",
            Self::Failed => "failed",
            Self::NotRun => "not-run",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Severity {
    Error,
    #[allow(dead_code)]
    Warn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Finding {
    pub(crate) law: &'static str,
    pub(crate) severity: Severity,
    pub(crate) path: Option<PathBuf>,
    pub(crate) line: Option<usize>,
    pub(crate) message: String,
}

#[derive(Debug, Clone)]
pub(crate) struct LawOutcome {
    pub(crate) law: &'static str,
    pub(crate) verdict: Verdict,
    pub(crate) summary: String,
    pub(crate) findings: Vec<Finding>,
}

#[derive(Debug, Clone)]
pub(crate) struct RunReport {
    pub(crate) verdict: Verdict,
    pub(crate) outcomes: Vec<LawOutcome>,
}

/// Evaluates one named repository law, failing closed with [`Verdict::NotRun`]
/// when the checkout root or law name is invalid.
pub(crate) fn run_law(root: &Path, law: &str) -> LawOutcome {
    let Some(canonical_law) = LAWS.iter().copied().find(|candidate| *candidate == law) else {
        return LawOutcome {
            law: "unknown",
            verdict: Verdict::NotRun,
            summary: format!("unknown law `{law}`"),
            findings: vec![Finding {
                law: "unknown",
                severity: Severity::Error,
                path: None,
                line: None,
                message: format!("unknown law `{law}`; expected one of {}", LAWS.join(", ")),
            }],
        };
    };
    if !root.join(repo_paths::ROOT_MARKER).is_file() || !root.join("Cargo.toml").is_file() {
        return LawOutcome {
            law: canonical_law,
            verdict: Verdict::NotRun,
            summary: format!(
                "missing repository marker or Cargo.toml in {}",
                root.display()
            ),
            findings: vec![Finding {
                law: canonical_law,
                severity: Severity::Error,
                path: Some(root.to_path_buf()),
                line: None,
                message: "not a valid a3-cpp repository root".to_string(),
            }],
        };
    }

    match canonical_law {
        "crate-tiers" => crate_tiers::check_crate_tiers(root),
        "crate-anatomy" => crate_anatomy::check_crate_anatomy(root),
        "module-layout" => module_layout::check_module_layout(root),
        "test-file-reachability" => test_file_reachability::check_test_file_reachability(root),
        "history-residue" => history_residue::check_history_residue(root),
        "no-duplicate-tooling" => no_duplicate_tooling::check_no_duplicate_tooling(root),
        "central-env-config" => central_env_config::check_central_env_config(root),
        "no-loose-state-files" => no_loose_state_files::check_no_loose_state_files(root),
        "no-tracked-data-files" => no_tracked_data_files::check_no_tracked_data_files(root),
        "file-length" => file_length::check_file_length(root),
        "folder-readme" => folder_readme::check_folder_readme(root),
        "doc-links" => doc_links::check_doc_links(root),
        _ => unreachable!(),
    }
}

/// Evaluates all repository laws (or the requested subset), returning the worst
/// overall verdict (`NotRun` > `Failed` > `Held`).
pub(crate) fn run_all(root: &Path, only: Option<&[String]>) -> RunReport {
    let selected: Vec<String> = match only {
        Some(list) if !list.is_empty() => list.to_vec(),
        _ => LAWS.iter().map(|l| (*l).to_string()).collect(),
    };
    let mut outcomes = Vec::with_capacity(selected.len());
    let mut worst = Verdict::Held;
    for law in &selected {
        let outcome = run_law(root, law);
        worst = match (worst, outcome.verdict) {
            (Verdict::NotRun, _) | (_, Verdict::NotRun) => Verdict::NotRun,
            (Verdict::Failed, _) | (_, Verdict::Failed) => Verdict::Failed,
            (Verdict::Held, Verdict::Held) => Verdict::Held,
        };
        outcomes.push(outcome);
    }
    RunReport {
        verdict: worst,
        outcomes,
    }
}
