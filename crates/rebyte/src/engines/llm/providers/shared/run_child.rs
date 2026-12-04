//! Subprocess execution with process-group isolation, non-blocking pipes, and timeout/stop guards.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use rebyte_core::process_group::{configure_process_group, kill_process_group};

use super::session::stop_requested_for;

/// Captured UTF-8 output of a finished child process.
#[derive(Debug)]
pub(crate) struct RunOutput {
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

/// RAII guard ensuring a child process group is always killed and reaped on early return or panic.
pub(super) struct ChildGroupGuard {
    child: Option<Child>,
}

impl ChildGroupGuard {
    pub(super) fn new(child: Child) -> Self {
        Self { child: Some(child) }
    }

    pub(super) fn as_mut(&mut self) -> &mut Child {
        self.child.as_mut().expect("child guard active")
    }

    pub(super) fn disarm(&mut self) {
        self.child = None;
    }

    pub(super) fn kill_now(&mut self) {
        if let Some(mut child) = self.child.take() {
            kill_process_group(&mut child);
        }
    }
}

impl Drop for ChildGroupGuard {
    fn drop(&mut self) {
        self.kill_now();
    }
}

const MAX_CAPTURE_BYTES: usize = 16 * 1024 * 1024;

pub(super) fn spawn_lossy_drain<R: Read + Send + 'static>(
    pipe: Option<R>,
) -> mpsc::Receiver<String> {
    spawn_lossy_drain_capped(pipe, MAX_CAPTURE_BYTES)
}

pub(in crate::engines::llm::providers) fn spawn_lossy_drain_capped<R: Read + Send + 'static>(
    pipe: Option<R>,
    max_bytes: usize,
) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut captured = Vec::new();
        if let Some(mut pipe) = pipe {
            let mut chunk = [0u8; 8192];
            loop {
                match pipe.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        let remaining = max_bytes.saturating_sub(captured.len());
                        if remaining > 0 {
                            captured.extend_from_slice(&chunk[..n.min(remaining)]);
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        }
        let _ = tx.send(String::from_utf8_lossy(&captured).into_owned());
    });
    rx
}

/// Runs `program argv` in its own process group, aborting on `timeout`, immediate stop, or a `quota_group` outage.
pub(crate) fn run_with_timeout_for(
    program: &str,
    argv: &[String],
    input: Option<&str>,
    cwd: &Path,
    timeout: Duration,
    quota_group: Option<&str>,
) -> Result<RunOutput, String> {
    run_with_timeout_env(program, argv, input, cwd, timeout, quota_group, &[])
}

/// Runs `program argv` like [`run_with_timeout_for`], additionally applying `extra_env` variables.
pub(crate) fn run_with_timeout_env(
    program: &str,
    argv: &[String],
    input: Option<&str>,
    cwd: &Path,
    timeout: Duration,
    quota_group: Option<&str>,
    extra_env: &[(&str, &str)],
) -> Result<RunOutput, String> {
    let mut cmd = Command::new(program);
    cmd.args(argv)
        .current_dir(cwd)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in extra_env {
        cmd.env(key, value);
    }
    configure_process_group(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|error| format!("the model command did not start: {error}"))?;
    let _tracked = rebyte_core::job_context::TrackedChildGuard::new(child.id());

    // Start deadline and spawn stdout/stderr drains BEFORE writing stdin so prompts
    // larger than the OS pipe buffer (64 KiB) can never deadlock.
    let deadline = Instant::now() + timeout;
    let out_rx = spawn_lossy_drain(child.stdout.take());
    let err_rx = spawn_lossy_drain(child.stderr.take());
    if let Some(text) = input
        && let Some(mut stdin) = child.stdin.take()
    {
        let payload = text.as_bytes().to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&payload);
            let _ = stdin.flush();
            // Dropping `stdin` closes EOF cleanly so stream-json/CLI readers finish.
        });
    }

    let mut guard = ChildGroupGuard::new(child);
    loop {
        match guard.as_mut().try_wait() {
            Ok(Some(_)) => {
                guard.disarm();
                break;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    guard.kill_now();
                    return Err("call timed out".to_string());
                }
                if rebyte_core::job_context::is_immediate_stop()
                    || (quota_group.is_some() && stop_requested_for(quota_group))
                {
                    guard.kill_now();
                    return Err("stopped before model call".to_string());
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => {
                guard.kill_now();
                return Err(format!("waiting for model command failed: {error}"));
            }
        }
    }

    // Bound drain wait after exit in case a detached grandchild inherited a pipe FD.
    let stdout = out_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap_or_default();
    let stderr = err_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap_or_default();
    Ok(RunOutput { stdout, stderr })
}
