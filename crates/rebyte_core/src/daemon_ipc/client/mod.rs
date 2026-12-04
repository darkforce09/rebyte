//! Thin IPC client for headless `rebyte daemon`: auto-start, handshake, streaming jobs,
//! `subscribe` updates, and synchronous client helpers.

mod blocking;
mod connect;
mod requests;
mod spawn_daemon;

use std::time::Duration;

use rebyte_storage::JobState;

use super::wire::transport::{FrameReader, FrameWriter};

pub use blocking::{block_on_client, cache_refresh_blocking};
pub use connect::{connect_existing, connect_or_start};
pub use requests::{pools, resume_job, send_control, submit_job_streaming, subscribe};
#[cfg(test)]
pub(crate) use spawn_daemon::{
    SHELL_LAUNCH_EXE_VAR, SHELL_LAUNCH_LOG_VAR, agent_autostart_warning, shell_launch_script,
};

/// Confirmed Phase 0 Linux systemd cgroup soft memory throttle (`12,288 MiB`).
pub const SYSTEMD_MEMORY_HIGH: &str = "12G";
/// Confirmed Phase 0 Linux systemd cgroup hard OOM ceiling (`16,384 MiB`).
pub const SYSTEMD_MEMORY_MAX: &str = "16G";

pub(super) const STARTUP_WAIT_BUDGET: Duration = Duration::from_secs(10);
pub(super) const RESTART_LOCK_WAIT_BUDGET: Duration = Duration::from_secs(10);

/// Metadata returned in `welcome` after a successful `hello` handshake.
#[derive(Debug, Clone)]
pub struct WelcomeInfo {
    pub protocol: u32,
    pub build_id: String,
    pub app_pid: u32,
    pub sessions: Vec<String>,
}

/// Active authenticated connection to headless `rebyte daemon`.
pub struct AppConnection {
    pub reader: FrameReader,
    pub writer: FrameWriter,
    pub welcome: WelcomeInfo,
}

/// Final outcome returned from [`submit_job_streaming`].
#[derive(Debug, Clone)]
pub struct JobOutcome {
    pub job_id: i64,
    pub state: JobState,
    pub exit_code: i32,
    pub summary: String,
    pub error_text: String,
    pub connection_lost: bool,
}
