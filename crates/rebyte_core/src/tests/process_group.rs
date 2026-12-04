#[cfg(unix)]
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::time::{Duration, Instant};

use crate::resources::process_group::kill_pgids;
#[cfg(unix)]
use crate::resources::process_group::{configure_process_group, kill_process_group};

#[test]
fn kill_pgids_ignores_empty_and_zero_pids() {
    kill_pgids(&[]);
    kill_pgids(&[0, 0]);
}

#[cfg(unix)]
#[test]
fn kill_process_group_terminates_child_and_grandchild() {
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("grandchild.pid");
    let script = format!("sleep 30 & echo $! > {}; wait", marker.display());

    let mut cmd = Command::new("sh");
    cmd.args(["-c", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_process_group(&mut cmd);

    let mut child = cmd.spawn().expect("spawn sh");
    let wait_deadline = Instant::now() + Duration::from_secs(3);
    while !marker.is_file() && Instant::now() < wait_deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let grandchild_pid: u32 = std::fs::read_to_string(&marker)
        .expect("read grandchild pid")
        .trim()
        .parse()
        .expect("parse grandchild pid");

    let started = Instant::now();
    kill_process_group(&mut child);
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "teardown took {:?}",
        started.elapsed()
    );

    // Wait briefly for the kernel to reap the killed grandchild.
    let probe_deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let alive = Command::new("kill")
            .args(["-0", &grandchild_pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if !alive {
            break;
        }
        assert!(
            Instant::now() < probe_deadline,
            "grandchild {grandchild_pid} survived kill_process_group"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
#[test]
fn kill_pgids_terminates_multiple_groups_in_single_batch() {
    let spawn_sleeper = || {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "sleep 30"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        configure_process_group(&mut cmd);
        cmd.spawn().expect("spawn sleeper")
    };

    let mut child_a = spawn_sleeper();
    let mut child_b = spawn_sleeper();
    let pids = [child_a.id(), 0, child_b.id()];

    let started = Instant::now();
    kill_pgids(&pids);
    let _ = child_a.wait();
    let _ = child_b.wait();
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "batch kill took {:?}",
        started.elapsed()
    );
}
