//! NDJSON wire protocol between thin clients / `rebyte ui` and headless `rebyte daemon`.
//!
//! One UTF-8 JSON object per newline, tagged by `"type"`. Clients send ONLY the canonical
//! `worktree` name—never absolute checkout paths; `rebyte daemon` resolves checkout paths strictly
//! from its own main checkout.

use rebyte_storage::JobState;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Current wire protocol version validated during the `hello` / `welcome` handshake.
pub const PROTOCOL_VERSION: u32 = 1;

/// Stop / pause / resume action sent via `control`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ControlAction {
    Cancel,
    Pause,
    Resume,
}

/// Target scope for `control` (`job`, `worktree`, or `all`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ControlScope {
    Job { id: i64 },
    Worktree { worktree: String },
    All,
}

/// Cancellation / pause speed (`graceful` finishes current unit/step; `now` kills child groups).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ControlSpeed {
    Graceful,
    Now,
}

/// Global scheduler resource usage and Linux memory/PSI telemetry snapshot.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SchedulerSnapshot {
    pub compile_used: usize,
    pub compile_max: usize,
    pub emu_used: usize,
    pub emu_max: usize,
    pub mem_available_mb: u64,
    pub psi_mem_some10: f64,
    pub psi_mem_full10: f64,
    pub backed_off: bool,
}

/// Compact summary of an active or recent job broadcast in `status_event`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobSummary {
    pub id: i64,
    pub worktree: String,
    pub kind: String,
    pub state: JobState,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub summary: String,
    pub error_text: String,
}

/// Live compile slot entry broadcast in `status_event` (replaces `compile-status/*.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveCompile {
    pub id: u64,
    pub worktree: String,
    pub job_id: Option<i64>,
    pub name: String,
    pub source: String,
    pub slots: usize,
    pub start_unix: i64,
    pub header_probe: bool,
}

/// Live emulator slot entry broadcast in `status_event` (replaces `emu-status/*.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveEmu {
    pub id: u64,
    pub worktree: String,
    pub job_id: Option<i64>,
    pub address: u64,
    pub run: u64,
    pub of: u64,
    pub start_unix: i64,
}

/// Live ladder / L3 agent activity entry broadcast in `status_event`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveAgent {
    pub worktree: String,
    pub job_id: Option<i64>,
    pub area: String,
    pub stem: String,
    pub addr: u64,
    pub stage: String,
    pub try_no: usize,
    pub since_unix: i64,
}

/// Caller quota pool paused in daemon memory after repeated model-call failures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PausedPool {
    pub pool: String,
    pub reason: String,
}

/// Messages sent from a client (`rebyte` CLI or `rebyte ui`) to headless `rebyte daemon`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    Hello {
        protocol: u32,
        build_id: String,
        version: String,
        worktree: String,
    },
    SubmitJob {
        worktree: String,
        kind: String,
        params: Value,
        #[serde(default)]
        detach: bool,
    },
    Subscribe {
        #[serde(default)]
        worktree: Option<String>,
    },
    Control {
        action: ControlAction,
        scope: ControlScope,
        speed: ControlSpeed,
    },
    /// Resumes one paused job, first changing its worker count and ladder where given.
    ResumeJob {
        job_id: i64,
        #[serde(default)]
        jobs: Option<usize>,
        #[serde(default)]
        ladder: Option<String>,
    },
    /// Lists the paused quota groups, first clearing `clear` (its pause and failure count).
    Pools {
        #[serde(default)]
        clear: Option<String>,
    },
    Ping,
    Shutdown {
        speed: ControlSpeed,
    },
    SetConfig {
        #[serde(default)]
        idle_timeout_secs: Option<u64>,
    },
}

/// Messages sent from headless `rebyte daemon` back to connected clients.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Welcome {
        protocol: u32,
        build_id: String,
        app_pid: u32,
        sessions: Vec<String>,
    },
    Restarting {
        reason: String,
    },
    Error {
        code: String,
        message: String,
    },
    JobAccepted {
        job_id: i64,
        state: JobState,
    },
    JobState {
        job_id: i64,
        state: JobState,
    },
    Log {
        job_id: i64,
        stream: String,
        line: String,
    },
    Progress {
        job_id: i64,
        done: u64,
        total: u64,
        detail: String,
    },
    JobFinished {
        job_id: i64,
        state: JobState,
        exit_code: i32,
        summary: String,
        #[serde(default)]
        error_text: String,
    },
    StatusEvent {
        scheduler: SchedulerSnapshot,
        jobs: Vec<JobSummary>,
        compiles: Vec<LiveCompile>,
        emulations: Vec<LiveEmu>,
        agents: Vec<LiveAgent>,
        #[serde(default)]
        paused_pools: Vec<PausedPool>,
    },
    ControlAck {
        affected_job_ids: Vec<i64>,
    },
    PoolList {
        paused: Vec<PausedPool>,
        /// Whether the group named in `clear` was paused or had failures.
        cleared: bool,
    },
    Pong {
        app_pid: u32,
        running: usize,
        queued: usize,
        #[serde(default)]
        paused: usize,
        subscribers: usize,
        #[serde(default)]
        idle_timeout_secs: u64,
    },
    Ack,
}
