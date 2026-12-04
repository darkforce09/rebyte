//! Headless daemon auto-start under `daemon.start.lock` (systemd user scope on Linux, shell
//! launcher on Windows, direct fallback).

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::STARTUP_WAIT_BUDGET;
#[cfg(target_os = "linux")]
use super::{SYSTEMD_MEMORY_HIGH, SYSTEMD_MEMORY_MAX};
#[cfg(unix)]
use crate::daemon_ipc::wire::daemon_files::app_sock_path_for;
#[cfg(target_os = "linux")]
use crate::daemon_ipc::wire::daemon_files::app_unit_hash;
use crate::daemon_ipc::wire::daemon_files::{app_lock_path_for, app_log_path_for};
use crate::daemon_ipc::wire::daemon_lock::{StartLockGuard, is_app_lock_held};
use crate::daemon_ipc::wire::transport::{IpcEndpoint, IpcStream};
#[cfg(target_os = "linux")]
use crate::workspace;
use crate::{Error, process_group};

/// Resolves the `rebyte` executable to spawn when auto-starting `rebyte daemon`.
fn resolve_app_exe() -> Result<PathBuf, Error> {
    if let Some(override_exe) = crate::resources::config::env().daemon_exe {
        return Ok(override_exe);
    }
    std::env::current_exe()
        .map_err(|e| Error::Message(format!("resolving current executable: {e}")))
}

fn open_app_log_handles(main_checkout: &Path) -> Result<(Stdio, Stdio), Error> {
    let log_path = app_log_path_for(main_checkout);
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let out = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|source| Error::FileIo {
            path: log_path.clone(),
            source,
        })?;
    let err = out.try_clone().map_err(|source| Error::FileIo {
        path: log_path,
        source,
    })?;
    Ok((Stdio::from(out), Stdio::from(err)))
}

fn spawn_direct(main_checkout: &Path, exe: &Path) -> Result<Child, Error> {
    let (stdout, stderr) = open_app_log_handles(main_checkout)?;
    let mut cmd = Command::new(exe);
    cmd.args(["daemon", "--auto-started"])
        .current_dir(main_checkout)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr);
    process_group::configure_process_group(&mut cmd);
    cmd.spawn()
        .map_err(|e| Error::Message(format!("spawning detached `rebyte daemon`: {e}")))
}

#[cfg(target_os = "linux")]
fn spawn_with_systemd_scope(main_checkout: &Path, exe: &Path) -> Result<Option<Child>, Error> {
    if crate::resources::config::env().no_systemd_scope {
        return Ok(None);
    }
    if workspace::which("systemd-run").is_none() {
        return Ok(None);
    }
    static SCOPE_SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SCOPE_SEQ.fetch_add(1, Ordering::Relaxed);
    let hash = app_unit_hash(main_checkout);
    let unit = format!(
        "rebyte-daemon-{}-{}-{}",
        &hash[..8],
        std::process::id(),
        seq
    );
    let (stdout, stderr) = open_app_log_handles(main_checkout)?;
    let mut cmd = Command::new("systemd-run");
    cmd.args([
        "--user",
        "--scope",
        "--collect",
        &format!("--unit={unit}"),
        "-p",
        &format!("MemoryHigh={SYSTEMD_MEMORY_HIGH}"),
        "-p",
        &format!("MemoryMax={SYSTEMD_MEMORY_MAX}"),
        "--",
    ])
    .arg(exe)
    .args(["daemon", "--auto-started"])
    .current_dir(main_checkout)
    .stdin(Stdio::null())
    .stdout(stdout)
    .stderr(stderr);
    process_group::configure_process_group(&mut cmd);
    match cmd.spawn() {
        Ok(child) => Ok(Some(child)),
        Err(_) => Ok(None),
    }
}

#[cfg(not(target_os = "linux"))]
fn spawn_with_systemd_scope(_main_checkout: &Path, _exe: &Path) -> Result<Option<Child>, Error> {
    Ok(None)
}

/// Environment variable that hands the daemon executable's path to the Windows shell launcher.
#[cfg(any(windows, test))]
pub(crate) const SHELL_LAUNCH_EXE_VAR: &str = "REBYTE_LAUNCH_EXE";
/// Environment variable that hands the daemon log's path to the Windows shell launcher.
#[cfg(any(windows, test))]
pub(crate) const SHELL_LAUNCH_LOG_VAR: &str = "REBYTE_LAUNCH_LOG";

/// PowerShell script that starts `rebyte daemon --auto-started` through the Windows shell.
///
/// `Start-Process` without redirection creates the process with `ShellExecuteEx`, which hands
/// it none of the caller's handles. The process it starts is `cmd.exe`, hidden, which appends
/// the daemon's output to the log and reads both paths from the environment, so no path is
/// quoted on a command line. The script holds no double quote: `[char]34` stands for it, which
/// keeps the script one plain argument of `powershell.exe -Command`.
#[cfg(any(windows, test))]
pub(crate) fn shell_launch_script() -> String {
    format!(
        "$q=[char]34; \
         $a='/d /s /c '+$q+$q+'%{exe}%'+$q+' daemon --auto-started >> '+$q+'%{log}%'+$q+' 2>&1'+$q; \
         Start-Process -FilePath $env:ComSpec -ArgumentList $a -WindowStyle Hidden",
        exe = SHELL_LAUNCH_EXE_VAR,
        log = SHELL_LAUNCH_LOG_VAR,
    )
}

/// Starts the daemon through the Windows shell so that it holds none of this process's handles.
///
/// A process that `Command::spawn` creates on Windows inherits every inheritable handle of its
/// parent, whatever its own stdio is set to. A client whose output is read through a pipe (a
/// script, a test, an agent's shell) would hand that pipe to the daemon, and its reader would
/// wait until the daemon's idle exit. Returns the launcher process, which ends as soon as the
/// daemon is started; `None` when PowerShell cannot be run, which leaves the direct spawn.
#[cfg(windows)]
fn spawn_with_shell_launcher(main_checkout: &Path, exe: &Path) -> Result<Option<Child>, Error> {
    use std::os::windows::process::CommandExt;
    /// `CREATE_NO_WINDOW`: the launcher never opens a console window of its own.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let log_path = app_log_path_for(main_checkout);
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(shell_launch_script())
        .env(SHELL_LAUNCH_EXE_VAR, exe)
        .env(SHELL_LAUNCH_LOG_VAR, &log_path)
        .current_dir(main_checkout)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    match cmd.spawn() {
        Ok(child) => Ok(Some(child)),
        Err(_) => Ok(None),
    }
}

#[cfg(not(windows))]
fn spawn_with_shell_launcher(_main_checkout: &Path, _exe: &Path) -> Result<Option<Child>, Error> {
    Ok(None)
}

/// Warning emitted when a short-lived agent shell auto-starts a background daemon.
pub(crate) fn agent_autostart_warning(in_agent_shell: bool) -> Option<&'static str> {
    in_agent_shell.then_some(
        "rebyte: warning: auto-starting `rebyte daemon` from a short-lived agent command; \
         start `rebyte daemon` as a persistent daemon task so its runtime environment stays alive across jobs",
    )
}

/// Spawns the daemon unless one already holds `daemon.lock`. The flag is `true` when the child
/// is a launcher (`systemd-run`, the Windows shell launcher) and not the daemon itself.
fn spawn_if_needed(
    main_checkout: &Path,
    app_lock_path: &Path,
) -> Result<Option<(Child, bool)>, Error> {
    if is_app_lock_held(app_lock_path) {
        return Ok(None);
    }
    if let Some(warning) =
        agent_autostart_warning(crate::resources::config::env().antigravity_agent)
    {
        eprintln!("{warning}");
    }
    #[cfg(unix)]
    {
        let sock = app_sock_path_for(main_checkout);
        if sock.exists() {
            let _ = std::fs::remove_file(&sock);
        }
    }
    let exe = resolve_app_exe()?;
    if let Some(child) = spawn_with_systemd_scope(main_checkout, &exe)? {
        Ok(Some((child, true)))
    } else if let Some(child) = spawn_with_shell_launcher(main_checkout, &exe)? {
        Ok(Some((child, true)))
    } else {
        let child = spawn_direct(main_checkout, &exe)?;
        Ok(Some((child, false)))
    }
}

fn reap_in_background(mut child: Child) {
    let _ = std::thread::Builder::new()
        .name("rebyte-daemon-reaper".into())
        .spawn(move || {
            let _ = child.wait();
        });
}

pub(super) fn is_connect_retryable(err: &std::io::Error) -> bool {
    matches!(
        err.kind(),
        std::io::ErrorKind::NotFound
            | std::io::ErrorKind::ConnectionRefused
            | std::io::ErrorKind::ConnectionReset
            | std::io::ErrorKind::PermissionDenied
    )
}

pub(super) async fn connect_or_spawn_raw(main_checkout: &Path) -> Result<IpcStream, Error> {
    let endpoint = IpcEndpoint::for_main_checkout(main_checkout);
    match IpcStream::connect(&endpoint).await {
        Ok(stream) => return Ok(stream),
        Err(err) if !is_connect_retryable(&err) => {
            return Err(Error::Message(format!(
                "connecting to {}: {err}",
                endpoint.display_label()
            )));
        }
        Err(_) => {}
    }

    // Hold `daemon.start.lock` only across startup coordination.
    let main_owned = main_checkout.to_path_buf();
    let _start_guard: StartLockGuard =
        tokio::task::spawn_blocking(move || StartLockGuard::acquire(&main_owned))
            .await
            .map_err(|e| Error::Message(format!("acquiring daemon.start.lock: {e}")))??;

    // A peer client may have finished starting `rebyte daemon` while we waited.
    if let Ok(stream) = IpcStream::connect(&endpoint).await {
        return Ok(stream);
    }

    let app_lock_path = app_lock_path_for(main_checkout);
    let main_for_spawn = main_checkout.to_path_buf();
    let lock_for_spawn = app_lock_path.clone();
    let mut spawned: Option<(Child, bool)> =
        tokio::task::spawn_blocking(move || spawn_if_needed(&main_for_spawn, &lock_for_spawn))
            .await
            .map_err(|e| Error::Message(format!("spawning `rebyte daemon`: {e}")))??;

    let deadline = Instant::now() + STARTUP_WAIT_BUDGET;
    let mut delay = Duration::from_millis(25);
    loop {
        if let Ok(stream) = IpcStream::connect(&endpoint).await {
            if let Some((child, _)) = spawned.take() {
                reap_in_background(child);
            }
            return Ok(stream);
        }
        let exited = match spawned.as_mut() {
            Some((child, via_launcher)) => match child.try_wait() {
                Ok(Some(status)) => Some((status, *via_launcher)),
                _ => None,
            },
            None => None,
        };
        if let Some((status, via_launcher)) = exited {
            let lock_probe = app_lock_path.clone();
            let lock_held = tokio::task::spawn_blocking(move || is_app_lock_held(&lock_probe))
                .await
                .unwrap_or(false);
            if lock_held {
                spawned = None;
            } else if via_launcher && !status.success() {
                // The launcher failed immediately (`systemd-run --user --scope` in headless CI
                // without a user systemd bus, or PowerShell refused on Windows) and no daemon
                // holds `daemon.lock`: fall back once to direct spawn.
                let main_for_fallback = main_checkout.to_path_buf();
                let direct_child = tokio::task::spawn_blocking(move || {
                    let exe = resolve_app_exe()?;
                    spawn_direct(&main_for_fallback, &exe)
                })
                .await
                .map_err(|e| Error::Message(format!("spawning direct `rebyte daemon`: {e}")))??;
                spawned = Some((direct_child, false));
            } else if !via_launcher {
                return Err(Error::Message(format!(
                    "`rebyte daemon` exited during startup with {status} (see {})",
                    app_log_path_for(main_checkout).display()
                )));
            } else {
                spawned = None;
            }
        }
        if Instant::now() >= deadline {
            if let Some((child, _)) = spawned.take() {
                reap_in_background(child);
            }
            return Err(Error::Message(format!(
                "timed out waiting for `rebyte daemon` on {} (see {})",
                endpoint.display_label(),
                app_log_path_for(main_checkout).display()
            )));
        }
        tokio::time::sleep(delay).await;
        delay = (delay * 2).min(Duration::from_millis(200));
    }
}
