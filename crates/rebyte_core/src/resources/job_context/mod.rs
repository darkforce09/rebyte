//! Scoped per-job execution context for multi-worktree execution inside headless `rebyte daemon`.
//!
//! Each running job installs a [`JobContext`] on its worker thread (and propagates
//! it into spawned thread scopes via [`capture`] + [`with_context`]). This gives concurrent
//! worktrees isolated `workspace::root()` / `db_access::worktree_for()` resolution, per-job IPC log
//! streaming plus the per-job log file, 2-speed cancellation (`Graceful` vs `Now`), and tracked
//! child process-group killing.

mod job_log;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use tokio::sync::mpsc;

use crate::config::{ChecksSpec, PatternStageSpec};
use crate::daemon_ipc::{ControlAction, ControlSpeed};
use crate::process_group;

pub use job_log::{JobLog, LogLevel};

/// Fine-grained stop/pause mode recorded atomically on a running [`JobHandle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StopMode {
    Running = 0,
    GracefulCancel = 1,
    ImmediateCancel = 2,
    GracefulPause = 3,
    ImmediatePause = 4,
}

impl StopMode {
    fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::GracefulCancel,
            2 => Self::ImmediateCancel,
            3 => Self::GracefulPause,
            4 => Self::ImmediatePause,
            _ => Self::Running,
        }
    }

    /// Returns `true` if either cancel or pause has been requested.
    pub fn is_stopping(self) -> bool {
        self != Self::Running
    }

    /// Returns `true` if immediate (`--now`) stop or pause was requested.
    pub fn is_immediate(self) -> bool {
        matches!(self, Self::ImmediateCancel | Self::ImmediatePause)
    }

    /// Returns `true` if a pause (graceful or immediate) was requested.
    pub fn is_pause(self) -> bool {
        matches!(self, Self::GracefulPause | Self::ImmediatePause)
    }
}

/// Live events emitted from a running job to its attached IPC client(s).
#[derive(Debug, Clone)]
pub enum JobEvent {
    Log {
        stream: &'static str,
        line: String,
    },
    Progress {
        done: u64,
        total: u64,
        detail: String,
    },
}

struct JobInner {
    job_id: i64,
    worktree: String,
    checkout_root: PathBuf,
    stop_mode: AtomicU8,
    stop_reason: Mutex<Option<String>>,
    children: Mutex<Vec<u32>>,
    events: Option<mpsc::UnboundedSender<JobEvent>>,
    log: Option<JobLog>,
}

/// Shared handle controlling one in-flight job inside `rebyte daemon`.
#[derive(Clone)]
pub struct JobHandle {
    inner: Arc<JobInner>,
}

impl JobHandle {
    /// Creates a new [`JobHandle`] for an executing job and optional IPC event sender.
    pub fn new(
        job_id: i64,
        worktree: String,
        checkout_root: PathBuf,
        events: Option<mpsc::UnboundedSender<JobEvent>>,
    ) -> Self {
        Self {
            inner: Arc::new(JobInner {
                job_id,
                worktree,
                checkout_root,
                stop_mode: AtomicU8::new(StopMode::Running as u8),
                stop_reason: Mutex::new(None),
                children: Mutex::new(Vec::new()),
                events,
                log: None,
            }),
        }
    }

    /// Opens the job's log file at `path`; every line the job emits is also appended there.
    /// Takes effect only before the handle is first cloned.
    pub fn set_log_file(&mut self, path: &Path) -> std::io::Result<()> {
        let log = JobLog::open(path)?;
        if let Some(inner) = Arc::get_mut(&mut self.inner) {
            inner.log = Some(log);
        }
        Ok(())
    }

    /// Appends `line` to the job's log file at `level` (no-op without a log file).
    pub fn write_log(&self, level: LogLevel, line: &str) {
        if let Some(log) = &self.inner.log {
            log.write(level, line);
        }
    }

    /// Returns the persistent database ID for this job.
    pub fn job_id(&self) -> i64 {
        self.inner.job_id
    }

    /// Returns the canonical worktree session name for this job.
    pub fn worktree(&self) -> &str {
        &self.inner.worktree
    }

    /// Returns the checkout root directory bound to this job.
    pub fn checkout_root(&self) -> &Path {
        &self.inner.checkout_root
    }

    /// Reads the current atomic [`StopMode`].
    pub fn stop_mode(&self) -> StopMode {
        StopMode::from_u8(self.inner.stop_mode.load(Ordering::Acquire))
    }

    /// Returns `true` if stop or pause was requested on this job.
    pub fn is_stop_requested(&self) -> bool {
        self.stop_mode().is_stopping()
    }

    /// Returns `true` if immediate (`--now`) stop or pause was requested on this job.
    pub fn is_immediate_stop(&self) -> bool {
        self.stop_mode().is_immediate()
    }

    /// Returns the recorded reason string for a stop or pause request, if any.
    pub fn stop_reason(&self) -> Option<String> {
        self.inner
            .stop_reason
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clone()
    }

    /// Requests graceful or immediate cancel/pause. Immediate (`Now`) escalates even if a
    /// graceful request was already pending and kills every tracked child process group.
    pub fn request_stop(&self, action: ControlAction, speed: ControlSpeed, reason: String) {
        let target = match (action, speed) {
            (ControlAction::Cancel, ControlSpeed::Graceful) => StopMode::GracefulCancel,
            (ControlAction::Cancel, ControlSpeed::Now) => StopMode::ImmediateCancel,
            (ControlAction::Pause, ControlSpeed::Graceful) => StopMode::GracefulPause,
            (ControlAction::Pause, ControlSpeed::Now) => StopMode::ImmediatePause,
            (ControlAction::Resume, _) => return,
        };
        // Write stop_reason before publishing the atomic stop_mode transition so any
        // Acquire reader seeing a stopping mode is guaranteed to observe the reason.
        {
            let mut guard = self
                .inner
                .stop_reason
                .lock()
                .unwrap_or_else(|err| err.into_inner());
            if guard.is_none() || speed == ControlSpeed::Now {
                *guard = Some(reason);
            }
        }
        let mut current = self.stop_mode();
        loop {
            let next = match (current, target) {
                (StopMode::ImmediateCancel, _) => StopMode::ImmediateCancel,
                (_, StopMode::ImmediateCancel) => StopMode::ImmediateCancel,
                (StopMode::ImmediatePause, StopMode::GracefulPause) => StopMode::ImmediatePause,
                (StopMode::GracefulCancel, StopMode::GracefulPause) => StopMode::GracefulCancel,
                _ => target,
            };
            match self.inner.stop_mode.compare_exchange(
                current as u8,
                next as u8,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => break,
                Err(actual) => current = StopMode::from_u8(actual),
            }
        }
        if speed == ControlSpeed::Now {
            self.kill_all_children();
        }
    }

    /// Registers a child process group leader PID and kills it immediately if `--now` is active.
    pub fn register_child(&self, pid: u32) {
        if pid == 0 {
            return;
        }
        let mut guard = self
            .inner
            .children
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        if !guard.contains(&pid) {
            guard.push(pid);
        }
        let immediate = self.is_immediate_stop();
        drop(guard);
        if immediate {
            process_group::kill_pgid(pid);
        }
    }

    /// Removes a child process group leader PID once it has exited.
    pub fn unregister_child(&self, pid: u32) {
        let mut guard = self
            .inner
            .children
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        guard.retain(|&p| p != pid);
    }

    /// Terminates every currently tracked child process group in a single batch.
    pub fn kill_all_children(&self) {
        let pids: Vec<u32> = self
            .inner
            .children
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clone();
        process_group::kill_pgids(&pids);
    }

    /// Emits a line of log output (`"stdout"` or `"stderr"`) to attached IPC clients and the
    /// job's log file (`INFO` for stdout, `WARN` for stderr).
    pub fn send_log(&self, stream: &'static str, line: String) {
        let level = if stream == "stderr" {
            LogLevel::Warn
        } else {
            LogLevel::Info
        };
        self.write_log(level, &line);
        if let Some(tx) = &self.inner.events {
            let _ = tx.send(JobEvent::Log { stream, line });
        }
    }

    /// Emits a structured progress update to attached IPC clients.
    pub fn send_progress(&self, done: u64, total: u64, detail: String) {
        if let Some(tx) = &self.inner.events {
            let _ = tx.send(JobEvent::Progress {
                done,
                total,
                detail,
            });
        }
    }
}

/// Inheritable per-thread execution context installed on job worker threads.
#[derive(Clone, Default)]
pub struct JobContext {
    pub job: Option<JobHandle>,
    /// Pattern and check switches of the ladder the work runs under.
    pub stages: Option<StageSwitches>,
}

/// Pattern-stage and candidate-check switches of a ladder; a switch that is off disables its
/// stage even when the environment leaves it on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageSwitches {
    pub pattern: PatternStageSpec,
    pub checks: ChecksSpec,
}

impl StageSwitches {
    /// Every stage and check on.
    pub const ALL_ON: Self = Self {
        pattern: PatternStageSpec {
            enabled: true,
            clones: true,
        },
        checks: ChecksSpec {
            auto_repair: true,
            shadow_tu: true,
            synth_header: true,
            nmrewrite: false,
        },
    };
}

thread_local! {
    static CURRENT: RefCell<Option<JobContext>> = const { RefCell::new(None) };
}

/// Captures the calling thread's active execution context so spawned threads can inherit it.
pub fn capture() -> Option<JobContext> {
    CURRENT.with(|cell| cell.borrow().clone())
}

/// Runs `f` with `ctx` installed as the thread-local execution context (restoring the previous
/// context on return or unwind).
pub fn with_context<R>(ctx: Option<JobContext>, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<JobContext>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let prev = self.0.take();
            CURRENT.with(|cell| *cell.borrow_mut() = prev);
        }
    }
    let prev = CURRENT.with(|cell| cell.replace(ctx));
    let _guard = Restore(prev);
    f()
}

/// Convenience wrapper installing a single [`JobHandle`] for the duration of `f`.
pub fn with_job<R>(handle: JobHandle, f: impl FnOnce() -> R) -> R {
    with_context(
        Some(JobContext {
            job: Some(handle),
            stages: None,
        }),
        f,
    )
}

/// Runs `f` with `stages` installed on top of the calling thread's context; threads that
/// inherit the context inherit the switches.
pub fn with_stage_switches<R>(stages: StageSwitches, f: impl FnOnce() -> R) -> R {
    let mut ctx = capture().unwrap_or_default();
    ctx.stages = Some(stages);
    with_context(Some(ctx), f)
}

/// Stage switches of the active thread; every stage is on outside a ladder run.
pub fn stage_switches() -> StageSwitches {
    CURRENT.with(|cell| {
        cell.borrow()
            .as_ref()
            .and_then(|ctx| ctx.stages)
            .unwrap_or(StageSwitches::ALL_ON)
    })
}

/// Borrows the active thread's [`JobHandle`] directly without cloning it.
pub fn with_current_job<R>(f: impl FnOnce(&JobHandle) -> R) -> Option<R> {
    CURRENT.with(|cell| {
        let borrow = cell.borrow();
        let job = borrow.as_ref().and_then(|c| c.job.as_ref())?;
        Some(f(job))
    })
}

/// Returns the active thread's [`JobHandle`], if running inside a daemon job.
pub fn current_job() -> Option<JobHandle> {
    with_current_job(Clone::clone)
}

/// Returns the active job's checkout root directory, if inside a daemon job.
pub fn current_root() -> Option<PathBuf> {
    with_current_job(|j| j.checkout_root().to_path_buf())
}

/// Returns the active job's canonical worktree name, if inside a daemon job.
pub fn current_worktree() -> Option<String> {
    with_current_job(|j| j.worktree().to_string())
}

/// Returns the active job's database ID, if inside a daemon job.
pub fn current_job_id() -> Option<i64> {
    with_current_job(JobHandle::job_id)
}

/// Returns `true` if the active job has a pending stop or pause request.
pub fn is_stop_requested() -> bool {
    with_current_job(JobHandle::is_stop_requested).unwrap_or(false)
}

/// Returns `true` if the active job has an immediate (`--now`) stop or pause request.
pub fn is_immediate_stop() -> bool {
    with_current_job(JobHandle::is_immediate_stop).unwrap_or(false)
}

/// Returns the active job's stop reason if stopping, else `None`.
pub fn stop_reason() -> Option<String> {
    with_current_job(|j| {
        if j.is_stop_requested() {
            Some(j.stop_reason().unwrap_or_else(|| "stopped".to_string()))
        } else {
            None
        }
    })
    .flatten()
}

/// RAII guard registering a child process group leader PID with the active [`JobHandle`]
/// so `--now` cancellation kills it immediately.
pub struct TrackedChildGuard {
    job: Option<JobHandle>,
    pid: u32,
}

impl TrackedChildGuard {
    /// Registers `pid` with the active job context until this guard is dropped.
    pub fn new(pid: u32) -> Self {
        let job = current_job();
        if let Some(ref handle) = job {
            handle.register_child(pid);
        }
        Self { job, pid }
    }
}

impl Drop for TrackedChildGuard {
    fn drop(&mut self) {
        if let Some(ref handle) = self.job {
            handle.unregister_child(self.pid);
        }
    }
}

/// Emits one stdout line to the active job's IPC stream, or prints to process stdout when standalone.
pub fn emit_stdout(line: impl Into<String>) {
    let mut pending = Some(line.into());
    let sent = with_current_job(|job| {
        if let Some(text) = pending.take() {
            job.send_log("stdout", text);
        }
    })
    .is_some();
    if !sent && let Some(text) = pending {
        println!("{text}");
    }
}

/// Emits one stderr line to the active job's IPC stream, or prints to process stderr when standalone.
pub fn emit_stderr(line: impl Into<String>) {
    let mut pending = Some(line.into());
    let sent = with_current_job(|job| {
        if let Some(text) = pending.take() {
            job.send_log("stderr", text);
        }
    })
    .is_some();
    if !sent && let Some(text) = pending {
        eprintln!("{text}");
    }
}

/// Writes one debug line (provider internals) to the active job's log file only; outside a
/// job it goes nowhere.
pub fn emit_debug(line: impl Into<String>) {
    let line = line.into();
    with_current_job(|job| job.write_log(LogLevel::Debug, &line));
}

/// Emits structured progress for the active job (no-op when standalone).
pub fn emit_progress(done: u64, total: u64, detail: impl Into<String>) {
    with_current_job(|job| {
        job.send_progress(done, total, detail.into());
    });
}
