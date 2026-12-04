//! Safe cross-platform process-group spawning and batch termination (zero `unsafe`).

use std::process::{Child, Command, Stdio};

#[cfg(unix)]
use std::time::{Duration, Instant};

/// Places a spawned command in its own process group on Unix so
/// [`kill_process_group`] can terminate the child and all of its descendants.
pub fn configure_process_group(cmd: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(not(unix))]
    {
        let _ = cmd;
    }
}

#[cfg(unix)]
fn send_signal_to_group(pgid: u32, signal: &str) {
    let flag = format!("-{signal}");
    let target = format!("-{pgid}");
    let _ = Command::new("kill")
        .args([flag.as_str(), "--", target.as_str()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Kills a batch of process groups by leader PID/PGID without requiring ownership of `&mut Child`:
/// on Unix sends `SIGTERM` to every valid PID, sleeps once for 50 ms, then sends `SIGKILL` to all;
/// on Windows runs `taskkill /T /F /PID <pid>` for each valid PID.
pub fn kill_pgids(pids: &[u32]) {
    let valid: Vec<u32> = pids.iter().copied().filter(|&pid| pid != 0).collect();
    if valid.is_empty() {
        return;
    }
    #[cfg(unix)]
    {
        for &pid in &valid {
            send_signal_to_group(pid, "TERM");
        }
        std::thread::sleep(Duration::from_millis(50));
        for &pid in &valid {
            send_signal_to_group(pid, "KILL");
        }
    }
    #[cfg(windows)]
    {
        for &pid in &valid {
            let _ = Command::new("taskkill")
                .args(["/T", "/F", "/PID", &pid.to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = valid;
    }
}

/// Kills a single process group by leader PID/PGID without requiring ownership of `&mut Child`
/// (used by `--now` job cancellation to terminate tracked child process groups immediately).
pub fn kill_pgid(pid: u32) {
    kill_pgids(&[pid]);
}

/// Kills a spawned process and its entire process group (on Unix via the OS
/// `kill` binary) or process tree (on Windows via `taskkill /T /F`), then reaps
/// the child so no zombies or orphaned grandchildren holding stdio FDs survive.
pub fn kill_process_group(child: &mut Child) {
    let pid = child.id();
    #[cfg(unix)]
    {
        if pid > 0 {
            send_signal_to_group(pid, "TERM");
            let grace = Instant::now() + Duration::from_millis(200);
            while Instant::now() < grace {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    // Still SIGKILL any straggling grandchildren in the group.
                    send_signal_to_group(pid, "KILL");
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            send_signal_to_group(pid, "KILL");
        }
    }
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}
