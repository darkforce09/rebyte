//! Per-function trial workspace paths (`.rebyte/trials/`), clean per-attempt trial folders, text file I/O, and accepted-function persistence.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rebyte_core::workspace as paths;

/// Returns `.rebyte/trials/` for the active checkout, isolated under `_wt/<worktree>` when
/// running in a linked worktree so concurrent multi-worktree daemon jobs never clobber trials.
pub(crate) fn work_dir() -> Result<PathBuf, crate::Error> {
    let base = paths::trials()?;
    let wt = rebyte_core::job_context::current_worktree().or_else(|| {
        paths::root()
            .ok()
            .map(|r| rebyte_core::db_access::worktree_for(&r))
    });
    match wt.as_deref() {
        None | Some("") | Some("main") => Ok(base),
        Some(name) => {
            let safe: String = name
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            Ok(base.join("_wt").join(safe))
        }
    }
}

/// Reads a UTF-8 file from disk, mapping I/O failures into [`crate::Error`].
pub(crate) fn read_text(path: &Path) -> Result<String, crate::Error> {
    Ok(paths::read_text(path)?)
}

/// Creates a clean `try<NN>` trial directory and its `include/<area>` folder, removing any prior attempt.
pub(crate) fn fresh_trial(
    folder: &Path,
    attempt: u64,
    area: &str,
) -> Result<PathBuf, crate::Error> {
    let trial = folder.join(format!("try{attempt:02}"));
    if trial.exists() {
        std::fs::remove_dir_all(&trial).map_err(|source| crate::Error::Io {
            op: "removing",
            path: trial.clone(),
            source,
        })?;
    }
    let include_dir = trial.join("include").join(area);
    std::fs::create_dir_all(&include_dir).map_err(|source| crate::Error::Io {
        op: "creating",
        path: include_dir,
        source,
    })?;
    Ok(trial)
}

/// Writes UTF-8 `text` to `path`, creating parent directories as needed.
pub(crate) fn write_text(path: &Path, text: &str) -> Result<(), crate::Error> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| crate::Error::Io {
            op: "creating",
            path: parent.to_path_buf(),
            source,
        })?;
    }
    std::fs::write(path, text).map_err(|source| crate::Error::Io {
        op: "writing",
        path: path.to_path_buf(),
        source,
    })
}

/// Inputs for persisting an accepted candidate function to disk, unit DB, and optional embedding index.
pub(crate) struct AcceptedCommit<'a> {
    pub(crate) ctx: &'a rebyte_core::CoreContext,
    pub(crate) address: u64,
    pub(crate) size: u64,
    pub(crate) new_state: rebyte_core::units::FunctionState,
    pub(crate) relative_source: &'a str,
    pub(crate) source_text: &'a str,
    pub(crate) header_text: Option<&'a str>,
    pub(crate) code: &'a str,
    pub(crate) trial_settled_ids: HashMap<u64, String>,
    pub(crate) own_identity: Option<String>,
    pub(crate) record_embedding: bool,
}

/// Writes optional updated header and unit source, updates `unit`'s row state and source path,
/// saves `unit`, updates `baseline_identities`, and optionally records the function in `example_retrieval`.
pub(crate) fn commit_accepted_function(
    unit: &mut rebyte_core::units::UnitFile,
    commit: AcceptedCommit<'_>,
    baseline_identities: &mut HashMap<u64, String>,
) -> Result<(), crate::Error> {
    if let Some(hdr) = commit.header_text {
        write_text(&unit.header_path(commit.ctx.root()), hdr)?;
    }
    write_text(&unit.source_path(commit.ctx.root()), commit.source_text)?;
    if let Some(row) = unit.row_mut(commit.address) {
        row.state = commit.new_state;
        row.source = commit.relative_source.to_string();
    }
    rebyte_core::units::save_unit(unit, commit.ctx)?;
    baseline_identities.extend(commit.trial_settled_ids);
    if let Some(id) = commit.own_identity {
        baseline_identities.insert(commit.address, id);
    }
    if commit.record_embedding {
        crate::engines::ghidra_data::record_verified_callee(
            commit.address,
            &unit.area,
            &unit.name,
            commit.size,
            commit.code,
        );
        super::example_retrieval::record_accepted_function(
            commit.address,
            &unit.area,
            &unit.name,
            commit.size,
            commit.code,
        );
    }
    Ok(())
}
