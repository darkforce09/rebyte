//! Async and blocking HTTPS JSON POST helpers (via `curl -K` ephemeral 0600 header configs) and shared Tokio runtime bridge.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rebyte_core::process_group::configure_process_group;
use serde_json::Value;

use super::run_child::{ChildGroupGuard, spawn_lossy_drain};

/// RAII guard that removes an ephemeral file on drop.
pub(in crate::engines::llm::providers) struct EphemeralFile(PathBuf);

impl EphemeralFile {
    pub(in crate::engines::llm::providers) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for EphemeralFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn escape_curl_quoted(input: &str, out: &mut String) {
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
}

/// Formats HTTP headers as `curl -K` `header = "Name: Value"` lines, rejecting CR/LF/NUL.
pub(in crate::engines::llm::providers) fn format_curl_header_config(
    headers: &[(&str, &str)],
) -> Result<String, String> {
    let mut out = String::new();
    for (name, value) in headers {
        if name.contains(['\r', '\n', '\0']) || value.contains(['\r', '\n', '\0']) {
            return Err(format!(
                "invalid HTTP header `{name}`: CR, LF, and NUL are not permitted"
            ));
        }
        out.push_str("header = \"");
        escape_curl_quoted(name, &mut out);
        out.push_str(": ");
        escape_curl_quoted(value, &mut out);
        out.push_str("\"\n");
    }
    Ok(out)
}

/// Creates a mode-`0600` ephemeral `curl -K` header config file inside `tmp_dir`.
pub(in crate::engines::llm::providers) fn create_curl_header_config_in(
    tmp_dir: &Path,
    headers: &[(&str, &str)],
) -> Result<EphemeralFile, String> {
    let config_body = format_curl_header_config(headers)?;
    std::fs::create_dir_all(tmp_dir).map_err(|error| {
        format!(
            "creating curl header temp dir {}: {error}",
            tmp_dir.display()
        )
    })?;
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let pid = std::process::id();
    for _ in 0..16 {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = tmp_dir.join(format!("curl-hdr-{pid}-{seq}.cfg"));
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&path) {
            Ok(mut file) => {
                let guard = EphemeralFile(path);
                file.write_all(config_body.as_bytes())
                    .map_err(|error| format!("writing curl header config: {error}"))?;
                file.flush()
                    .map_err(|error| format!("flushing curl header config: {error}"))?;
                return Ok(guard);
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!("creating curl header config: {error}"));
            }
        }
    }
    Err("could not allocate a unique ephemeral curl header config filename".to_string())
}

/// Sends a blocking HTTPS POST with a JSON payload via `curl`, passing all headers via an
/// ephemeral `0600` `-K` config file under `.rebyte/tmp/http` with process-group isolation,
/// non-blocking pipe drains, immediate-stop polling, and an outer wall-clock deadline.
pub(in crate::engines::llm) fn https_post_json_blocking(
    url: &str,
    headers: &[(&str, &str)],
    payload: &[u8],
    max_time_secs: u64,
    connect_timeout_secs: u64,
) -> Result<String, String> {
    let tmp_dir = rebyte_core::workspace::http_tmp_dir()
        .map_err(|error| format!("locating rebyte tmp/http dir: {error}"))?;
    let header_cfg = create_curl_header_config_in(&tmp_dir, headers)?;
    let timeout_arg = max_time_secs.to_string();
    let connect_arg = connect_timeout_secs.to_string();

    let mut command = Command::new("curl");
    command
        .arg("-sS")
        .arg("--http2")
        .arg("--compressed")
        .arg("--connect-timeout")
        .arg(&connect_arg)
        .arg("-X")
        .arg("POST")
        .arg(url)
        .arg("--max-time")
        .arg(&timeout_arg)
        .arg("-K")
        .arg(header_cfg.path())
        .arg("--data-binary")
        .arg("@-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_process_group(&mut command);

    let mut child = command
        .spawn()
        .map_err(|error| format!("https POST did not start (curl): {error}"))?;
    let _tracked = rebyte_core::job_context::TrackedChildGuard::new(child.id());
    let out_rx = spawn_lossy_drain(child.stdout.take());
    let err_rx = spawn_lossy_drain(child.stderr.take());
    if let Some(mut stdin) = child.stdin.take() {
        let payload_owned = payload.to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&payload_owned);
        });
    }
    let mut guard = ChildGroupGuard::new(child);
    let deadline = Instant::now() + Duration::from_secs(max_time_secs.saturating_add(30));
    let status = loop {
        match guard.as_mut().try_wait() {
            Ok(Some(st)) => {
                guard.disarm();
                break st;
            }
            Ok(None) => {
                if rebyte_core::job_context::is_immediate_stop() {
                    guard.kill_now();
                    return Err("stopped before https POST finished".to_string());
                }
                if Instant::now() >= deadline {
                    guard.kill_now();
                    return Err("https POST timed out".to_string());
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(error) => {
                guard.kill_now();
                return Err(format!("https POST failed: {error}"));
            }
        }
    };
    drop(header_cfg);
    let stdout = out_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap_or_default();
    let stderr = err_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap_or_default();
    if !status.success() {
        return Err(format!(
            "https POST failed: {}",
            stderr.trim().chars().take(800).collect::<String>()
        ));
    }
    Ok(stdout)
}

/// Sends an async HTTPS POST via `curl` with an explicit `max_time_secs` timeout.
pub(crate) async fn https_post_json_with_timeout(
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
    max_time_secs: u64,
) -> Result<String, String> {
    let url = url.to_string();
    let headers: Vec<(String, String)> = headers
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    let payload = serde_json::to_vec(body)
        .map_err(|error| format!("serializing HTTPS JSON payload: {error}"))?;
    let parent_ctx = rebyte_core::job_context::capture();
    tokio::task::spawn_blocking(move || {
        rebyte_core::job_context::with_context(parent_ctx, || {
            let header_refs: Vec<(&str, &str)> = headers
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            https_post_json_blocking(&url, &header_refs, &payload, max_time_secs, 15)
        })
    })
    .await
    .map_err(|error| format!("https POST failed: {error}"))?
}

static API_RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

pub(super) fn api_runtime() -> &'static tokio::runtime::Runtime {
    API_RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
            .expect("caller api tokio runtime")
    })
}

/// Runs an API future on `API_RUNTIME`, bridging through a scoped OS thread if already on a Tokio worker.
pub(in crate::engines::llm::providers) fn block_on_api<F, T>(fut: F) -> T
where
    F: std::future::Future<Output = T> + Send,
    T: Send,
{
    if tokio::runtime::Handle::try_current().is_ok() {
        let ctx = rebyte_core::job_context::capture();
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    rebyte_core::job_context::with_context(ctx, || api_runtime().block_on(fut))
                })
                .join()
                .expect("caller api thread panicked")
        })
    } else {
        api_runtime().block_on(fut)
    }
}
