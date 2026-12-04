//! Daemon startup, exclusive locking, accept loop, signal/idle watchers, and status broadcasting.

mod client_session;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rebyte_core::daemon_ipc::daemon_files as lock;
use rebyte_core::daemon_ipc::daemon_lock::AppLockGuard;
use rebyte_core::daemon_ipc::transport::{IpcEndpoint, IpcListener};
use rebyte_core::daemon_ipc::{ControlSpeed, ServerMsg};
use rebyte_core::{db_access as store, workspace as paths};
use rebyte_storage::WriterHandle;
use tokio::sync::{Notify, broadcast, watch};

use super::jobs::JobManager;
use crate::Error;
use crate::runtime::slot_scheduler::{self, Scheduler};
use client_session::handle_client;

/// Configuration for running the headless background daemon.
#[derive(Debug, Clone, Default)]
pub struct DaemonOptions {
    /// Explicit idle timeout override in seconds (`Some(0)` disables idle exit).
    pub idle_timeout_override: Option<u64>,
    /// `true` when spawned automatically by a client (enables `rebyte.db` `app_idle_timeout_secs` exit).
    pub auto_started: bool,
    /// Optional explicit `--compile-jobs` cap override (defaults to `MAX_COMPILE_SLOTS`).
    pub compile_jobs: Option<usize>,
}

/// Shared state passed to background server tasks and per-client session handlers.
pub(super) struct ServerState {
    pub(super) build_id: String,
    pub(super) jobs: Arc<JobManager>,
    pub(super) status_gen: Arc<AtomicU64>,
    pub(super) status_notify: Arc<Notify>,
    pub(super) status_tx: broadcast::Sender<()>,
    pub(super) subscribers: AtomicUsize,
    pub(super) active_clients: AtomicUsize,
    pub(super) idle_exit_enabled: bool,
    pub(super) idle_timeout_secs: AtomicU64,
    pub(super) shutdown_tx: watch::Sender<bool>,
    pub(super) restarting: AtomicBool,
}

impl ServerState {
    pub(super) async fn build_status_event(
        self: &Arc<Self>,
        filter_worktree: Option<String>,
    ) -> ServerMsg {
        let st = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            let wt = filter_worktree.as_deref();
            let (sched, compiles, emulations, agents, paused_pools) =
                st.jobs.scheduler().snapshot(wt);
            let jobs = st.jobs.job_summaries(wt);
            ServerMsg::StatusEvent {
                scheduler: sched,
                jobs,
                compiles,
                emulations,
                agents,
                paused_pools,
            }
        })
        .await
        .unwrap_or_else(|_| ServerMsg::StatusEvent {
            scheduler: Default::default(),
            jobs: Vec::new(),
            compiles: Vec::new(),
            emulations: Vec::new(),
            agents: Vec::new(),
            paused_pools: Vec::new(),
        })
    }

    pub(super) async fn is_idle_async(self: &Arc<Self>) -> bool {
        let jobs = Arc::clone(&self.jobs);
        tokio::task::spawn_blocking(move || jobs.is_idle())
            .await
            .unwrap_or(false)
    }

    pub(super) fn effective_idle_timeout_secs(&self) -> u64 {
        if !self.idle_exit_enabled {
            0
        } else {
            self.idle_timeout_secs.load(Ordering::Acquire)
        }
    }

    pub(super) async fn trigger_shutdown(self: &Arc<Self>, speed: ControlSpeed) {
        let jobs = Arc::clone(&self.jobs);
        let _ = tokio::task::spawn_blocking(move || jobs.begin_shutdown(speed)).await;
        let _ = self.shutdown_tx.send(true);
    }
}

pub(super) async fn wait_for_shutdown(rx: &mut watch::Receiver<bool>) {
    while !*rx.borrow_and_update() {
        if rx.changed().await.is_err() {
            break;
        }
    }
}

/// Runs the long-lived headless daemon until explicit shutdown, signal, or auto-started idle exit.
pub fn run_daemon(opts: DaemonOptions) -> Result<i32, Error> {
    let root = paths::root()?;
    let main_checkout = paths::resolve_path(&paths::main_checkout(&root));
    let build_id = lock::current_exe_build_id()?;

    let Some(app_lock) = AppLockGuard::try_acquire(&main_checkout, &build_id)? else {
        eprintln!(
            "rebyte daemon: another instance already holds {}",
            lock::app_lock_path_for(&main_checkout).display()
        );
        return Ok(0);
    };

    store::ensure_rebyte_db_migrated(&main_checkout)?;
    store::ensure_export_db_migrated(&main_checkout)?;
    let db_path = paths::rebyte_db_path_for(&main_checkout);
    let export_path = paths::export_db_path_for(&main_checkout);
    let export_opt = export_path.is_file().then_some(export_path);
    let trace_path = paths::trace_db_path_for(&main_checkout);
    let writer = WriterHandle::spawn(db_path.clone(), export_opt, Some(trace_path))?;
    store::install_writer(db_path.clone(), writer.clone());

    let configured_idle = writer.write(|db| db.meta().app_idle_timeout_secs())?;
    let env_idle = rebyte_core::config::env().daemon_idle_timeout;
    let idle_exit_enabled = opts.auto_started || opts.idle_timeout_override.is_some();
    let initial_idle_secs = opts
        .idle_timeout_override
        .or(env_idle)
        .unwrap_or(configured_idle);

    let status_gen = Arc::new(AtomicU64::new(0));
    let status_notify = Arc::new(Notify::new());
    let sched = Arc::new(Scheduler::with_compile_slots(opts.compile_jobs));
    {
        let sgen = Arc::clone(&status_gen);
        let notify = Arc::clone(&status_notify);
        sched.set_change_hook(Arc::new(move || {
            sgen.fetch_add(1, Ordering::Release);
            notify.notify_one();
        }));
    }
    slot_scheduler::install_global(Arc::clone(&sched));

    let job_manager = Arc::new(JobManager::new(
        main_checkout.clone(),
        db_path,
        writer.clone(),
        Arc::clone(&sched),
        Arc::clone(&status_gen),
        Arc::clone(&status_notify),
    ));

    // Crash reconciliation runs before binding the IPC endpoint so no client sees stale state.
    let (crashed, flushed) = job_manager.reconcile_on_startup()?;
    if !crashed.is_empty() || flushed > 0 {
        eprintln!(
            "rebyte daemon: startup reconciliation paused {} interrupted job(s), flushed {} dirty unit(s)",
            crashed.len(),
            flushed
        );
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .map_err(|e| Error::Service(format!("starting `rebyte daemon` runtime: {e}")))?;

    let result = rt.block_on(serve_loop(
        main_checkout,
        build_id,
        Arc::clone(&job_manager),
        status_gen,
        status_notify,
        idle_exit_enabled,
        initial_idle_secs,
    ));

    // Graceful teardown: close RO SQLite handle and drop Tokio runtime BEFORE `writer.shutdown()`
    // so `PRAGMA wal_checkpoint(TRUNCATE)` always completes with `busy == 0`.
    job_manager.close_ro_db();
    drop(rt);
    job_manager.close_ro_db();
    store::clear_writer();
    let _ = writer.shutdown();
    drop(app_lock);
    result
}

async fn serve_loop(
    main_checkout: PathBuf,
    build_id: String,
    jobs: Arc<JobManager>,
    status_gen: Arc<AtomicU64>,
    status_notify: Arc<Notify>,
    idle_exit_enabled: bool,
    initial_idle_secs: u64,
) -> Result<i32, Error> {
    let endpoint = IpcEndpoint::for_main_checkout(&main_checkout);
    #[cfg(unix)]
    {
        let sock = lock::app_sock_path_for(&main_checkout);
        if sock.exists() {
            let _ = std::fs::remove_file(&sock);
        }
    }
    let mut listener = IpcListener::bind(&endpoint)?;
    // The peer node listens beside the IPC socket and pushes new operations to other members.
    let peer_node = crate::systems::peer_sync::start_node(&main_checkout).await;

    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
    let (status_tx, _) = broadcast::channel::<()>(64);
    let state = Arc::new(ServerState {
        build_id,
        jobs: Arc::clone(&jobs),
        status_gen,
        status_notify,
        status_tx,
        subscribers: AtomicUsize::new(0),
        active_clients: AtomicUsize::new(0),
        idle_exit_enabled,
        idle_timeout_secs: AtomicU64::new(initial_idle_secs),
        shutdown_tx,
        restarting: AtomicBool::new(false),
    });

    // Spawn fair job dispatcher loop.
    tokio::spawn(Arc::clone(&jobs).run_dispatcher());

    // Spawn generation-tracked debounced status-event broadcaster for `subscribe` clients.
    {
        let st = Arc::clone(&state);
        let mut srx = st.shutdown_tx.subscribe();
        tokio::spawn(async move {
            let mut last_sent_gen = st.status_gen.load(Ordering::Acquire);
            loop {
                let pending = st.status_gen.load(Ordering::Acquire) != last_sent_gen;
                if !pending {
                    tokio::select! {
                        _ = wait_for_shutdown(&mut srx) => break,
                        _ = st.status_notify.notified() => {
                            if st.status_gen.load(Ordering::Acquire) == last_sent_gen {
                                continue;
                            }
                        }
                        _ = tokio::time::sleep(Duration::from_secs(1)) => {
                            if st.subscribers.load(Ordering::Acquire) > 0
                                && !st.is_idle_async().await
                            {
                                let _ = st.status_tx.send(());
                            }
                            continue;
                        }
                    }
                }

                tokio::select! {
                    _ = wait_for_shutdown(&mut srx) => break,
                    _ = tokio::time::sleep(Duration::from_millis(150)) => {}
                }

                // Snapshot `seen` BEFORE emitting so any mutation concurrent with or after send
                // loops immediately for one trailing debounced emit (final idle transitions never lost).
                let seen = st.status_gen.load(Ordering::Acquire);
                last_sent_gen = seen;
                if st.subscribers.load(Ordering::Acquire) > 0 {
                    let _ = st.status_tx.send(());
                }
            }
        });
    }

    // Spawn idle-exit watcher (only active when auto-started or `--idle-timeout` passed).
    {
        let st = Arc::clone(&state);
        let mut srx = st.shutdown_tx.subscribe();
        tokio::spawn(async move {
            let mut idle_since: Option<Instant> = None;
            loop {
                tokio::select! {
                    _ = wait_for_shutdown(&mut srx) => break,
                    _ = tokio::time::sleep(Duration::from_millis(250)) => {
                        let timeout = st.effective_idle_timeout_secs();
                        if timeout == 0 {
                            idle_since = None;
                            continue;
                        }
                        let busy = st.subscribers.load(Ordering::Acquire) > 0
                            || st.active_clients.load(Ordering::Acquire) > 0
                            || !st.is_idle_async().await;
                        if busy {
                            idle_since = None;
                        } else {
                            let since = *idle_since.get_or_insert_with(Instant::now);
                            if since.elapsed() >= Duration::from_secs(timeout) {
                                st.trigger_shutdown(ControlSpeed::Graceful).await;
                                break;
                            }
                        }
                    }
                }
            }
        });
    }

    // Spawn OS signal handler (`SIGINT` + `SIGTERM` on Unix), exiting cleanly on daemon shutdown.
    {
        let st = Arc::clone(&state);
        let mut srx = st.shutdown_tx.subscribe();
        tokio::spawn(async move {
            tokio::select! {
                _ = wait_for_shutdown(&mut srx) => {}
                _ = wait_shutdown_signal() => {
                    st.trigger_shutdown(ControlSpeed::Graceful).await;
                }
            }
        });
    }

    loop {
        tokio::select! {
            _ = wait_for_shutdown(&mut shutdown_rx) => break,
            accepted = listener.accept() => {
                match accepted {
                    Ok(stream) => {
                        let st = Arc::clone(&state);
                        tokio::spawn(async move {
                            handle_client(st, stream).await;
                        });
                    }
                    Err(err) => {
                        eprintln!("rebyte daemon: accept error: {err}");
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            }
        }
    }

    listener.cleanup();
    if let Some(node) = peer_node {
        node.shutdown().await;
    }
    // Wait briefly for in-flight launching/running worker threads to observe stop/pause and flush
    // dirty units; queued jobs were already transitioned in `begin_shutdown` so they never hang drain.
    let drain_deadline = Instant::now() + Duration::from_secs(5);
    while state.jobs.has_running_workers() && Instant::now() < drain_deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Ok(0)
}

async fn wait_shutdown_signal() {
    #[cfg(unix)]
    {
        let mut sigterm =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = async {
                if let Some(ref mut s) = sigterm {
                    let _ = s.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// Decrements the active-client counter when a client session exits.
pub(super) struct ActiveClientGuard(pub(super) Arc<ServerState>);
impl Drop for ActiveClientGuard {
    fn drop(&mut self) {
        self.0.active_clients.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Decrements the live-subscriber counter when a `subscribe` stream closes.
pub(super) struct SubscriberGuard(pub(super) Arc<ServerState>);
impl Drop for SubscriberGuard {
    fn drop(&mut self) {
        self.0.subscribers.fetch_sub(1, Ordering::AcqRel);
    }
}
