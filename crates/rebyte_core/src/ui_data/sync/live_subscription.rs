//! Live `rebyte daemon` `subscribe` stream driving `rebyte ui` and `rebyte watch` updates
//! without filesystem watching while preserving warm [`IndexSync`] caches across errors.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::checkout_paths;
use super::index_sync::{IndexSync, SyncReport};
use crate::Error;
use crate::daemon_ipc::{ServerMsg, client};
use crate::ui_data::index::UiIndex;
use crate::ui_data::snapshot::LiveStatus;

/// Event delivered to `rebyte ui` and `rebyte watch` from the daemon `subscribe` stream.
#[derive(Clone, Debug)]
pub enum WatchUpdate {
    Index(SyncReport, UiIndex),
    Live(LiveStatus),
}

async fn run_sync(
    store: IndexSync,
    repo: &Path,
    worktree: Option<String>,
    scan_units: bool,
) -> (IndexSync, Result<(SyncReport, UiIndex), Error>) {
    let repo = repo.to_path_buf();
    match tokio::task::spawn_blocking(move || {
        let mut store = store;
        let synced = store.sync_with_worktree(&repo, worktree.as_deref(), scan_units);
        (store, synced)
    })
    .await
    {
        Ok(result) => result,
        Err(err) => (IndexSync::new(), Err(Error::TaskJoin(err.to_string()))),
    }
}

/// Connects to headless `rebyte daemon` (auto-starting it if absent), sends `subscribe`, delivers
/// live `StatusEvent` payloads immediately, and refreshes the read-only `rebyte.db` detail index
/// when jobs or calls advance. Dropping `tx` disconnects cleanly without stopping jobs.
pub async fn subscribe_watch(
    repo: PathBuf,
    worktree: Option<String>,
    tx: tokio::sync::mpsc::UnboundedSender<WatchUpdate>,
) -> Result<(), Error> {
    let layout = checkout_paths::resolve_for_worktree(&repo, worktree.as_deref());
    let (mut store, initial) = run_sync(IndexSync::new(), &repo, worktree.clone(), true).await;
    let (report, index) = initial?;
    if tx.send(WatchUpdate::Index(report, index)).is_err() {
        return Ok(());
    }

    let mut last_db_refresh = Instant::now();
    let min_refresh_gap = Duration::from_secs(2);

    loop {
        if tx.is_closed() {
            return Ok(());
        }
        let (_welcome, mut rx) =
            match client::subscribe(&repo, &layout.checkout_name, worktree.clone()).await {
                Ok(ok) => ok,
                Err(_) => {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    continue;
                }
            };

        while let Some(msg) = rx.recv().await {
            if let ServerMsg::StatusEvent {
                scheduler,
                jobs,
                compiles,
                emulations,
                agents,
                paused_pools,
            } = msg
            {
                let live = LiveStatus::from_event(
                    scheduler,
                    jobs,
                    compiles,
                    emulations,
                    agents,
                    paused_pools,
                );
                if tx.send(WatchUpdate::Live(live)).is_err() {
                    return Ok(());
                }
                if last_db_refresh.elapsed() >= min_refresh_gap {
                    last_db_refresh = Instant::now();
                    let (next_store, synced) =
                        run_sync(store, &repo, worktree.clone(), false).await;
                    store = next_store;
                    match synced {
                        Ok((report, index)) => {
                            if (report.changed_units > 0 || report.new_calls > 0)
                                && tx.send(WatchUpdate::Index(report, index)).is_err()
                            {
                                return Ok(());
                            }
                        }
                        Err(e) => {
                            eprintln!("read-only telemetry refresh failed: {e}");
                        }
                    }
                }
            }
        }
        // `rebyte daemon` exited or restarted; reconnect after a short backoff if UI is still open.
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}
