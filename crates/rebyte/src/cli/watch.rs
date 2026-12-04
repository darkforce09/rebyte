//! CLI `rebyte watch` runner printing JSON status snapshots.

use std::path::{Path, PathBuf};
use std::time::Instant;

use rebyte_core::job_context::{emit_stderr, emit_stdout};
use rebyte_core::ui_data::{
    IndexSync, LiveStatus, UiIndex, WatchUpdate,
    snapshot::progress_snapshot,
    sync::{checkout_paths, subscribe_watch},
};

use crate::Error;

/// Resolves the repository root (or uses `repo`) and runs `rebyte watch`.
pub(super) fn run(
    repo: Option<PathBuf>,
    once: bool,
    worktree: Option<String>,
) -> Result<i32, Error> {
    let root = match repo {
        Some(path) => path,
        None => rebyte_core::workspace::root()?,
    };
    run_watch_blocking(&root, once, worktree)
}

pub(super) fn run_watch_blocking(
    root: &Path,
    once: bool,
    worktree: Option<String>,
) -> Result<i32, Error> {
    if once {
        return run_watch_once(root, worktree.as_deref());
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| Error::Service(format!("starting watch runtime: {error}")))?;
    runtime.block_on(run_watch_stream(root, worktree))
}

fn run_watch_once(repo: &Path, worktree: Option<&str>) -> Result<i32, Error> {
    let layout = checkout_paths::resolve_for_worktree(repo, worktree);
    let started = Instant::now();
    let mut store = IndexSync::new();
    let (report, index) = store.sync_with_worktree(repo, worktree, true)?;
    emit_stderr(format!(
        "synced {} unit files ({} changed), {} new calls in {:?}",
        report.total_unit_files,
        report.changed_units,
        report.new_calls,
        started.elapsed()
    ));
    let snap = progress_snapshot::collect(&index, &layout);
    emit_stdout(serde_json::to_string_pretty(&snap)?);
    Ok(0)
}

/// Streams JSON progress snapshots from `rebyte daemon` `subscribe`.
async fn run_watch_stream(repo: &Path, worktree: Option<String>) -> Result<i32, Error> {
    let layout = checkout_paths::resolve_for_worktree(repo, worktree.as_deref());
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let sub = subscribe_watch(repo.to_path_buf(), worktree, tx);
    tokio::pin!(sub);
    let mut latest_index: Option<UiIndex> = None;
    let mut latest_snap: Option<progress_snapshot::Snapshot> = None;
    let mut latest_live = LiveStatus::default();
    loop {
        tokio::select! {
            done = &mut sub => {
                done?;
                break;
            }
            Some(update) = rx.recv() => {
                match update {
                    WatchUpdate::Index(report, index) => {
                        emit_stderr(format!(
                            "sync: {} files ({} changed), {} new calls",
                            report.total_unit_files, report.changed_units, report.new_calls
                        ));
                        let snap = progress_snapshot::collect_with_live(
                            &index,
                            &layout,
                            Some(&latest_live),
                        );
                        emit_stdout(serde_json::to_string_pretty(&snap)?);
                        latest_snap = Some(snap);
                        latest_index = Some(index);
                    }
                    WatchUpdate::Live(live) => {
                        latest_live = live;
                        if let (Some(snap), Some(index)) = (&mut latest_snap, &latest_index) {
                            progress_snapshot::apply_live(snap, index, &layout, &latest_live);
                            emit_stdout(serde_json::to_string_pretty(snap)?);
                        }
                    }
                }
            }
        }
    }
    Ok(0)
}
