//! Runs pinned MSVC executables with process-group timeouts, immediate-stop support, and pipe draining.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::wine_launcher::{Launcher, cached_launcher, ensure_wineserver_warm_with};
use rebyte_core::process_group::{configure_process_group, kill_process_group};

const TOOL_DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);
pub(in crate::engines::msvc) const WARMUP_TIMEOUT: Duration = Duration::from_secs(30);
const POLL_BACKOFF_MS: [u64; 5] = [1, 2, 5, 15, 25];

fn poll_sleep_duration(step: usize) -> Duration {
    let idx = step.min(POLL_BACKOFF_MS.len() - 1);
    Duration::from_millis(POLL_BACKOFF_MS[idx])
}

fn spawn_bytes_drain<R: Read + Send + 'static>(pipe: Option<R>) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        let _ = tx.send(buf);
    });
    rx
}

fn wait_output_with_timeout(
    mut command: Command,
    program: &str,
    timeout: Duration,
) -> Result<Output, crate::Error> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_process_group(&mut command);
    let mut child = command
        .spawn()
        .map_err(|error| crate::Error::Service(format!("running {program}: {error}")))?;
    let _child_guard = rebyte_core::job_context::TrackedChildGuard::new(child.id());
    let out_rx = spawn_bytes_drain(child.stdout.take());
    let err_rx = spawn_bytes_drain(child.stderr.take());
    let deadline = Instant::now() + timeout;
    let mut poll_step = 0usize;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if rebyte_core::job_context::is_immediate_stop() {
                    kill_process_group(&mut child);
                    let _ = out_rx.recv_timeout(Duration::from_secs(1));
                    let _ = err_rx.recv_timeout(Duration::from_secs(1));
                    return Err(crate::Error::Service(format!(
                        "{program} aborted by immediate stop"
                    )));
                }
                if Instant::now() >= deadline {
                    kill_process_group(&mut child);
                    let _ = out_rx.recv_timeout(Duration::from_secs(1));
                    let _ = err_rx.recv_timeout(Duration::from_secs(1));
                    return Err(crate::Error::Service(format!(
                        "{program} timed out after {}s",
                        timeout.as_secs()
                    )));
                }
                std::thread::sleep(poll_sleep_duration(poll_step));
                poll_step = poll_step.saturating_add(1);
            }
            Err(error) => {
                kill_process_group(&mut child);
                return Err(crate::Error::Service(format!(
                    "waiting on {program}: {error}"
                )));
            }
        }
    };
    let stdout = out_rx
        .recv_timeout(Duration::from_secs(3))
        .unwrap_or_default();
    let stderr = err_rx
        .recv_timeout(Duration::from_secs(3))
        .unwrap_or_default();
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

/// Spawns `command` with null stdio and waits up to `timeout` before killing its process group.
pub(in crate::engines::msvc) fn wait_status_with_timeout(mut command: Command, timeout: Duration) {
    if rebyte_core::job_context::is_immediate_stop() {
        return;
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    configure_process_group(&mut command);
    let Ok(mut child) = command.spawn() else {
        return;
    };
    let _child_guard = rebyte_core::job_context::TrackedChildGuard::new(child.id());
    let deadline = Instant::now() + timeout;
    let mut poll_step = 0usize;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) => {
                if rebyte_core::job_context::is_immediate_stop() || Instant::now() >= deadline {
                    kill_process_group(&mut child);
                    return;
                }
                std::thread::sleep(poll_sleep_duration(poll_step));
                poll_step = poll_step.saturating_add(1);
            }
            Err(_) => {
                kill_process_group(&mut child);
                return;
            }
        }
    }
}

/// Runs a pinned MSVC tool (`cl.exe`, `undname.exe`, ...) against an explicit repository `root`
/// rather than discovering the workspace root from the process cwd.
pub(in crate::engines::msvc) fn run_tool_for_root(
    root: &Path,
    program: &str,
    arguments: &[String],
    cwd: &Path,
) -> Result<Output, crate::Error> {
    let rebyte_dir = rebyte_core::workspace::rebyte_dir_for(root);
    let launcher = super::wine_launcher::launcher_for_rebyte_dir(&rebyte_dir)?;
    ensure_wineserver_warm_with(&launcher);
    let program_path = super::super::toolset::compiler_bin_for(root).join(program);
    let mut command = if launcher.prefix.is_empty() {
        let mut command = std::process::Command::new(&program_path);
        command.args(arguments);
        command
    } else {
        let mut command = std::process::Command::new(&launcher.prefix[0]);
        command.args(&launcher.prefix[1..]);
        command.arg(&program_path);
        command.args(arguments);
        command
    };
    command.current_dir(cwd).envs(&launcher.env);
    wait_output_with_timeout(command, program, TOOL_DEFAULT_TIMEOUT)
}

/// Runs a pinned MSVC tool (`cl.exe`, `undname.exe`, ...) in `cwd` using the default launcher.
pub fn run_tool(program: &str, arguments: &[String], cwd: &Path) -> Result<Output, crate::Error> {
    let launcher = cached_launcher()?;
    run_tool_with(&launcher, program, arguments, cwd)
}

/// Runs a pinned MSVC tool with `launcher` and the default timeout.
pub fn run_tool_with(
    launcher: &Launcher,
    program: &str,
    arguments: &[String],
    cwd: &Path,
) -> Result<Output, crate::Error> {
    run_tool_with_timeout(launcher, program, arguments, cwd, TOOL_DEFAULT_TIMEOUT)
}

/// Runs a pinned MSVC tool with `launcher` and an explicit `timeout`, warming Wine first if needed.
pub fn run_tool_with_timeout(
    launcher: &Launcher,
    program: &str,
    arguments: &[String],
    cwd: &Path,
    timeout: Duration,
) -> Result<Output, crate::Error> {
    run_tool_in(
        launcher,
        &super::super::toolset::compiler_bin()?,
        program,
        arguments,
        cwd,
        timeout,
    )
}

/// Runs `program` from an explicit `bin_dir` (such as a staged copy of the pinned toolset) with
/// `launcher` and `timeout`, warming Wine first if needed.
pub fn run_tool_in(
    launcher: &Launcher,
    bin_dir: &Path,
    program: &str,
    arguments: &[String],
    cwd: &Path,
    timeout: Duration,
) -> Result<Output, crate::Error> {
    ensure_wineserver_warm_with(launcher);
    let program_path = bin_dir.join(program);
    let mut command = if launcher.prefix.is_empty() {
        let mut command = std::process::Command::new(&program_path);
        command.args(arguments);
        command
    } else {
        let mut command = std::process::Command::new(&launcher.prefix[0]);
        command.args(&launcher.prefix[1..]);
        command.arg(&program_path);
        command.args(arguments);
        command
    };
    command.current_dir(cwd).envs(&launcher.env);
    wait_output_with_timeout(command, program, timeout)
}
