//! Persistent `agy --input-format stream-json --output-format stream-json` process pool.
//!
//! Keeps live `agy` subprocesses warm across retry turns and intra-unit continuation siblings,
//! eliminating repeated process startup and 60-tool schema reloads (~2-4s + KV cold start saved
//! per turn). On when the profile's `child_pool` keeps processes, bounded to its `max_live` idle
//! children with its idle TTL and process-group cleanup on drop/stop.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::stream_input;
use crate::engines::llm::catalog::{ChildPool, Profile};
use rebyte_core::process_group::{configure_process_group, kill_process_group};

const POLL_SLICE: Duration = Duration::from_millis(250);

struct PersistentAgyChild {
    pid: u32,
    child: Child,
    stdin: ChildStdin,
    stdout_rx: Receiver<String>,
    stderr_rx: Receiver<String>,
    last_used: Instant,
    idle_ttl: Duration,
}

impl Drop for PersistentAgyChild {
    fn drop(&mut self) {
        kill_process_group(&mut self.child);
    }
}

impl PersistentAgyChild {
    fn spawn(argv: &[String], cwd: &Path, idle_ttl: Duration) -> Result<Self, String> {
        let mut cmd = Command::new(&argv[0]);
        cmd.args(&argv[1..])
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        configure_process_group(&mut cmd);
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("failed to spawn persistent agy: {e}"))?;
        let pid = child.id();
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "persistent agy missing stdin pipe".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "persistent agy missing stdout pipe".to_string())?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| "persistent agy missing stderr pipe".to_string())?;

        let (out_tx, out_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if out_tx.send(line).is_err() {
                    break;
                }
            }
        });
        let (err_tx, err_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                if err_tx.send(line).is_err() {
                    break;
                }
            }
        });

        Ok(Self {
            pid,
            child,
            stdin,
            stdout_rx: out_rx,
            stderr_rx: err_rx,
            last_used: Instant::now(),
            idle_ttl,
        })
    }

    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Sends one NDJSON user turn and collects output lines until a terminal
    /// `{"event":"result","result":{...}}` event arrives, returning `(raw_ndjson, result_obj, stderr)`.
    fn send_turn(
        &mut self,
        ask: &str,
        timeout: Duration,
        quota_group: Option<&str>,
    ) -> Result<(String, Value, String), String> {
        let payload = stream_input(ask);
        self.stdin
            .write_all(payload.as_bytes())
            .and_then(|()| self.stdin.flush())
            .map_err(|e| format!("writing turn to persistent agy stdin: {e}"))?;

        let deadline = Instant::now() + timeout;
        let mut raw_lines = Vec::new();
        let mut stderr_lines = Vec::new();
        loop {
            while let Ok(err_line) = self.stderr_rx.try_recv() {
                stderr_lines.push(err_line);
            }
            if rebyte_core::job_context::is_immediate_stop() {
                return Err("stopped while waiting on persistent agy".to_string());
            }
            if let Some(group) = quota_group
                && !group.is_empty()
                && crate::runtime::quota_outage::pool_outage_reason(group).is_some()
            {
                return Err(format!("stopped due to pool outage ({group})"));
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(format!(
                    "persistent agy timed out after {}s",
                    timeout.as_secs()
                ));
            }
            match self.stdout_rx.recv_timeout(remaining.min(POLL_SLICE)) {
                Ok(line) => {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        raw_lines.push(line.clone());
                        if let Ok(val) = serde_json::from_str::<Value>(trimmed)
                            && val.get("event").and_then(Value::as_str) == Some("result")
                            && let Some(inner) = val.get("result")
                            && inner.is_object()
                        {
                            self.last_used = Instant::now();
                            while let Ok(err_line) = self.stderr_rx.try_recv() {
                                stderr_lines.push(err_line);
                            }
                            return Ok((
                                raw_lines.join("\n"),
                                inner.clone(),
                                stderr_lines.join("\n"),
                            ));
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    if !self.is_alive() {
                        while let Ok(err_line) = self.stderr_rx.try_recv() {
                            stderr_lines.push(err_line);
                        }
                        let err_tail = stderr_lines.join("\n");
                        return Err(if err_tail.trim().is_empty() {
                            "persistent agy exited before emitting result event".to_string()
                        } else {
                            format!("persistent agy exited: {}", err_tail.trim())
                        });
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    while let Ok(err_line) = self.stderr_rx.try_recv() {
                        stderr_lines.push(err_line);
                    }
                    let err_tail = stderr_lines.join("\n");
                    return Err(if err_tail.trim().is_empty() {
                        "persistent agy stdout closed before emitting result event".to_string()
                    } else {
                        format!("persistent agy closed: {}", err_tail.trim())
                    });
                }
            }
        }
    }
}

#[derive(Default)]
struct AgyPool {
    sessions: HashMap<(String, String), PersistentAgyChild>,
}

impl AgyPool {
    fn prune_stale(&mut self, limits: PoolLimits) {
        self.sessions
            .retain(|_, h| h.last_used.elapsed() < limits.idle_ttl && h.is_alive());
        while self.sessions.len() >= limits.max_live {
            let oldest = self
                .sessions
                .iter()
                .min_by_key(|(_, h)| h.last_used)
                .map(|(k, _)| k.clone());
            if let Some(k) = oldest {
                self.sessions.remove(&k);
            } else {
                break;
            }
        }
    }

    fn prune_expired(&mut self) -> usize {
        let before = self.sessions.len();
        self.sessions
            .retain(|_, h| h.last_used.elapsed() < h.idle_ttl && h.is_alive());
        before.saturating_sub(self.sessions.len())
    }
}

static AGY_POOL: OnceLock<Mutex<AgyPool>> = OnceLock::new();

fn pool() -> &'static Mutex<AgyPool> {
    AGY_POOL.get_or_init(|| Mutex::new(AgyPool::default()))
}

/// Drops every idle pooled `agy` subprocess immediately (killing and reaping their process groups).
/// Active turns already checked out of the pool are unaffected and tracked via `TrackedChildGuard`.
pub(in crate::engines::llm::providers) fn drain_pool() -> usize {
    let Some(lock) = AGY_POOL.get() else {
        return 0;
    };
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let count = guard.sessions.len();
    guard.sessions.clear();
    count
}

/// Reaps any idle pooled `agy` subprocess whose idle TTL has elapsed or that already exited.
pub(in crate::engines::llm::providers) fn prune_expired_idle() -> usize {
    let Some(lock) = AGY_POOL.get() else {
        return 0;
    };
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    guard.prune_expired()
}

/// Size and idle lifetime of the pool of live `agy` children.
#[derive(Debug, Clone, Copy)]
pub(super) struct PoolLimits {
    max_live: usize,
    idle_ttl: Duration,
}

/// The pooled session a turn continues: backend model, conversation id (empty for a new
/// conversation) and the quota group its reply is attributed to.
pub(super) struct PooledSession<'a> {
    pub model: &'a str,
    pub conversation: &'a str,
    pub quota_group: &'a str,
}

/// The pool limits of `profile`, or `None` when its `child_pool` keeps no processes.
pub(super) fn pool_limits(profile: &Profile) -> Option<PoolLimits> {
    match profile.child_pool {
        ChildPool::Off => None,
        ChildPool::Keep {
            max_live,
            idle_ttl_secs,
        } => Some(PoolLimits {
            max_live: max_live as usize,
            idle_ttl: Duration::from_secs(idle_ttl_secs),
        }),
    }
}

/// Attempts one turn using a live pooled `agy` subprocess (or spawns a new persistent one).
/// Returns `Ok((raw_ndjson, result_obj, stderr))` on success, or `Err(reason)` if the caller
/// should fall back to the one-shot subprocess path.
pub(super) fn try_persistent_agy_turn(
    argv: &[String],
    session: PooledSession<'_>,
    ask: &str,
    cwd: &Path,
    timeout: Duration,
    limits: PoolLimits,
) -> Result<(String, Value, String), String> {
    let PooledSession {
        model,
        conversation,
        quota_group,
    } = session;
    let mut handle = if !conversation.is_empty() {
        let mut guard = pool().lock().unwrap_or_else(|e| e.into_inner());
        guard.prune_stale(limits);
        guard
            .sessions
            .remove(&(model.to_string(), conversation.to_string()))
    } else {
        let mut guard = pool().lock().unwrap_or_else(|e| e.into_inner());
        guard.prune_stale(limits);
        None
    };

    if let Some(ref mut existing) = handle
        && !existing.is_alive()
    {
        handle = None;
    }

    let mut child = match handle {
        Some(mut existing) => {
            existing.idle_ttl = limits.idle_ttl;
            existing
        }
        None => PersistentAgyChild::spawn(argv, cwd, limits.idle_ttl)?,
    };

    // Track this active child's process group on the current job so `stop --now` / `pause --now`
    // terminates it immediately without waiting for poll slices or blocked stdin writes.
    let (raw, result_val, stderr) = {
        let _tracked = rebyte_core::job_context::TrackedChildGuard::new(child.pid);
        child.send_turn(ask, timeout, Some(quota_group))?
    };
    let conv_id = result_val
        .get("conversation_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(conversation)
        .to_string();
    let status_ok = match result_val.get("status") {
        None => true,
        Some(Value::String(s)) => s == "SUCCESS",
        Some(_) => false,
    };
    let explicit_err = result_val
        .get("is_error")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || !status_ok;

    if !explicit_err && !conv_id.is_empty() && child.is_alive() {
        let mut guard = pool().lock().unwrap_or_else(|e| e.into_inner());
        guard.prune_stale(limits);
        guard.sessions.insert((model.to_string(), conv_id), child);
    }
    Ok((raw, result_val, stderr))
}
