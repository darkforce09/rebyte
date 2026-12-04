//! Deterministic `test_hold` job (enabled only by `REBYTE_ENABLE_TEST_JOBS`) for daemon IPC integration tests.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use rebyte_core::process_group::{configure_process_group, kill_process_group};
use rebyte_core::{db_access as store, job_context as runtime};
use rebyte_storage::FunctionState;
use serde::Deserialize;
use serde_json::Value;

use super::ExecOutcome;
use crate::Error;

#[derive(Deserialize)]
struct TestHoldParams {
    #[serde(default = "default_hold_steps")]
    steps: u64,
    #[serde(default = "default_hold_ms")]
    step_ms: u64,
    #[serde(default)]
    spawn_child: bool,
    #[serde(default)]
    dirty_unit: Option<(String, String, u64)>,
    #[serde(default)]
    fail_code: Option<i32>,
    #[serde(default)]
    panic_message: Option<String>,
}

fn default_hold_steps() -> u64 {
    20
}

fn default_hold_ms() -> u64 {
    100
}

/// Runs the deterministic test-only hold job used to verify pause/resume/cancel, child-group
/// termination, two-stage `Ctrl-C`, and `SIGKILL` crash reconciliation with dirty-unit flush.
pub(super) fn run_test_hold(
    worktree: &str,
    checkout_root: &Path,
    params: &Value,
) -> Result<ExecOutcome, Error> {
    let p: TestHoldParams = serde_json::from_value(params.clone())?;
    if let Some((area, stem, addr)) = p.dirty_unit {
        let wt = worktree.to_string();
        let now = store::unix_now();
        let area_c = area.clone();
        let stem_c = stem.clone();
        store::write_db(checkout_root, move |db, _| {
            let updated = db.units().update_function_state(
                &wt,
                addr,
                FunctionState::Identical,
                &format!("src/{area_c}/{stem_c}.cpp"),
                "",
                "",
                &[],
                now,
            )?;
            if !updated {
                return Err(rebyte_storage::Error::InvalidArgument(format!(
                    "dirty_unit target {area_c}/{stem_c} {addr:#x} not found in `{wt}`"
                )));
            }
            Ok(())
        })?;
        runtime::emit_stdout(format!("marked_dirty={area}/{stem}:{addr:#x}"));
    }

    if let Some(msg) = p.panic_message {
        runtime::emit_stdout("before_panic=true");
        panic!("{msg}");
    }

    if p.spawn_child {
        #[cfg(unix)]
        let mut cmd = {
            let mut c = Command::new("sh");
            c.args(["-c", "sleep 30"]);
            c
        };
        #[cfg(windows)]
        let mut cmd = {
            let mut c = Command::new("cmd");
            c.args(["/C", "ping -n 30 127.0.0.1 >nul"]);
            c
        };
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        configure_process_group(&mut cmd);
        let mut child = cmd
            .spawn()
            .map_err(|e| Error::Service(format!("spawning test_hold child: {e}")))?;
        let pid = child.id();
        let _guard = runtime::TrackedChildGuard::new(pid);
        runtime::emit_stdout(format!("child_pid={pid}"));
        let max_wait = Duration::from_millis(p.steps.saturating_mul(p.step_ms).max(100));
        let start = Instant::now();
        while start.elapsed() < max_wait {
            if let Ok(Some(_)) = child.try_wait() {
                break;
            }
            if runtime::is_immediate_stop() {
                kill_process_group(&mut child);
                runtime::emit_stdout("child_killed_now=true");
                return Ok(ExecOutcome::ok(130, "test_hold killed immediately"));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        kill_process_group(&mut child);
        return Ok(ExecOutcome::ok(
            p.fail_code.unwrap_or(0),
            "test_hold child done",
        ));
    }

    for step in 0..p.steps {
        if runtime::is_stop_requested() {
            runtime::emit_stdout(format!("stopped_at_step={step}"));
            return Ok(ExecOutcome::ok(
                0,
                format!("stopped cleanly at step {step}"),
            ));
        }
        runtime::emit_stdout(format!("step={step}"));
        runtime::emit_progress(step + 1, p.steps, format!("step {}", step + 1));
        let until = Instant::now() + Duration::from_millis(p.step_ms);
        while Instant::now() < until {
            if runtime::is_immediate_stop() {
                runtime::emit_stdout(format!("aborted_now_at_step={step}"));
                return Ok(ExecOutcome::ok(130, format!("aborted now at step {step}")));
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
    Ok(ExecOutcome::ok(
        p.fail_code.unwrap_or(0),
        format!("test_hold completed {} steps", p.steps),
    ))
}
