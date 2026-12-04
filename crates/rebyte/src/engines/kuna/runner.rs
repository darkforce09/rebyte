//! Subprocess runner and CI-mockable [`KunaRunner`] trait for PE64 and COFF `.obj` decompilation.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::KunaInstall;
use super::assertions::KunaAssertions;

/// MSVC-tuned Kuna option bundle verified in the T2.0 live pilot on `arma3_x64.exe`.
pub const KUNA_MSVC_OPTIONS: &[&str] = &[
    "--mode",
    "fast",
    "--option",
    "ctypes",
    "on",
    "--option",
    "partialaccess",
    "on",
    "--option",
    "stackstruct",
    "on",
    "--option",
    "calltargettype",
    "on",
    "--option",
    "switchguardbound",
    "on",
    "--option",
    "switchmodbound",
    "on",
    "--option",
    "unrolledguard",
    "on",
    "--option",
    "devectorize",
    "on",
    "--option",
    "structdefs",
    "on",
];

const KUNA_TIMEOUT_SECS: u64 = 60;
static ASSERT_SEQ: AtomicU64 = AtomicU64::new(1);

/// One decompiled function returned by `kuna decompile-all --json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KunaFunctionOutput {
    pub address: u64,
    pub name: String,
    pub code: Option<String>,
    pub error: Option<String>,
}

/// Parsed batch output of `kuna decompile-all --json`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KunaBatchOutput {
    pub functions: Vec<KunaFunctionOutput>,
    pub assertions_applied: u64,
    pub assertions_rejected: u64,
}

/// Abstract runner trait so unit tests exercise Kuna caching, assertion wiring, and `.obj`
/// diffing offline without spawning the real binary.
pub trait KunaRunner {
    fn decompile_pe64(
        &self,
        exe_path: &Path,
        addrs: &[u64],
        assertions: Option<&KunaAssertions>,
    ) -> Result<KunaBatchOutput, crate::Error>;

    fn decompile_coff_obj(&self, obj_path: &Path) -> Result<KunaBatchOutput, crate::Error>;
}

/// Production subprocess [`KunaRunner`] executing `<main>/.rebyte/tools/kuna/kuna[.exe]` with
/// `KUNA_SPECS` and `XDG_CACHE_HOME`/`LOCALAPPDATA` pinned inside `.rebyte/` (Law 4).
pub struct SubprocessKunaRunner {
    install: KunaInstall,
    tmp_dir: PathBuf,
}

impl SubprocessKunaRunner {
    /// Creates a subprocess runner bound to a verified [`KunaInstall`] and scratch temp directory.
    pub fn new(install: KunaInstall, tmp_dir: PathBuf) -> Self {
        Self { install, tmp_dir }
    }

    fn run_kuna(&self, args: &[String]) -> Result<KunaBatchOutput, crate::Error> {
        let _ = std::fs::create_dir_all(&self.install.cache);
        let mut cmd = Command::new(&self.install.bin);
        cmd.args(args)
            .env("KUNA_SPECS", &self.install.specs)
            .env("XDG_CACHE_HOME", &self.install.cache)
            .env("LOCALAPPDATA", &self.install.cache)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|source| crate::Error::Io {
            op: "spawning kuna",
            path: self.install.bin.clone(),
            source,
        })?;
        // Drain stdout and stderr concurrently while polling for exit so large JSON outputs
        // (>64 KiB OS pipe buffer) can never deadlock the child process.
        let mut stdout_pipe = child.stdout.take();
        let mut stderr_pipe = child.stderr.take();
        let out_handle = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(ref mut pipe) = stdout_pipe {
                let _ = pipe.read_to_end(&mut buf);
            }
            buf
        });
        let err_handle = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(ref mut pipe) = stderr_pipe {
                let _ = pipe.read_to_end(&mut buf);
            }
            buf
        });

        let deadline = Instant::now() + Duration::from_secs(KUNA_TIMEOUT_SECS);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_handle.join();
                    let _ = err_handle.join();
                    return Err(crate::Error::Service(format!(
                        "kuna timed out after {KUNA_TIMEOUT_SECS}s"
                    )));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(15)),
                Err(source) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_handle.join();
                    let _ = err_handle.join();
                    return Err(crate::Error::Io {
                        op: "waiting on kuna",
                        path: self.install.bin.clone(),
                        source,
                    });
                }
            }
        };
        let stdout = out_handle.join().unwrap_or_default();
        let stderr = err_handle.join().unwrap_or_default();
        if !status.success() {
            let stderr_text = String::from_utf8_lossy(&stderr);
            return Err(crate::Error::Service(format!(
                "kuna exited with {}: {}",
                status.code().unwrap_or(-1),
                stderr_text.trim()
            )));
        }
        parse_kuna_json(&String::from_utf8_lossy(&stdout))
    }
}

impl KunaRunner for SubprocessKunaRunner {
    fn decompile_pe64(
        &self,
        exe_path: &Path,
        addrs: &[u64],
        assertions: Option<&KunaAssertions>,
    ) -> Result<KunaBatchOutput, crate::Error> {
        let mut args: Vec<String> = vec![
            "decompile-all".to_string(),
            exe_path.to_string_lossy().into_owned(),
        ];
        for &va in addrs {
            args.push("--addr".to_string());
            args.push(format!("{va:#x}"));
        }
        let mut assert_file: Option<PathBuf> = None;
        if let Some(a) = assertions
            && !a.text.trim().is_empty()
        {
            let _ = std::fs::create_dir_all(&self.tmp_dir);
            let seq = ASSERT_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = self
                .tmp_dir
                .join(format!("kuna-{}-{seq}.kuna", std::process::id()));
            std::fs::write(&path, &a.text).map_err(|source| crate::Error::Io {
                op: "writing kuna assertions",
                path: path.clone(),
                source,
            })?;
            args.push("--assert".to_string());
            args.push(format!("@{}", path.display()));
            assert_file = Some(path);
        }
        args.push("--json".to_string());
        args.push("--omit".to_string());
        args.push("aliases,ranges,line_mappings,variables,types".to_string());
        for &opt in KUNA_MSVC_OPTIONS {
            args.push(opt.to_string());
        }
        let res = self.run_kuna(&args);
        if let Some(path) = assert_file {
            let _ = std::fs::remove_file(path);
        }
        res
    }

    fn decompile_coff_obj(&self, obj_path: &Path) -> Result<KunaBatchOutput, crate::Error> {
        let args = vec![
            "decompile-all".to_string(),
            obj_path.to_string_lossy().into_owned(),
            "--json".to_string(),
            "--omit".to_string(),
            "aliases,ranges,line_mappings,variables,types".to_string(),
            "--option".to_string(),
            "ctypes".to_string(),
            "on".to_string(),
            "--option".to_string(),
            "structdefs".to_string(),
            "on".to_string(),
        ];
        self.run_kuna(&args)
    }
}

#[derive(Deserialize)]
struct RawKunaJson {
    #[serde(default)]
    functions: Vec<RawKunaFn>,
    #[serde(default)]
    assertions: Vec<RawKunaAssertion>,
}

#[derive(Deserialize)]
struct RawKunaFn {
    #[serde(default)]
    address: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

#[derive(Deserialize)]
struct RawKunaAssertion {
    #[serde(default)]
    status: String,
}

/// Parses `kuna decompile-all --json` stdout into [`KunaBatchOutput`].
pub fn parse_kuna_json(raw: &str) -> Result<KunaBatchOutput, crate::Error> {
    let parsed: RawKunaJson = serde_json::from_str(raw)
        .map_err(|e| crate::Error::Service(format!("parsing kuna JSON output: {e}")))?;
    let mut applied = 0u64;
    let mut rejected = 0u64;
    for a in &parsed.assertions {
        if a.status == "applied" {
            applied += 1;
        } else {
            rejected += 1;
        }
    }
    Ok(KunaBatchOutput {
        functions: parsed
            .functions
            .into_iter()
            .map(|f| KunaFunctionOutput {
                address: f.address,
                name: f.name,
                code: f.code,
                error: f.error,
            })
            .collect(),
        assertions_applied: applied,
        assertions_rejected: rejected,
    })
}
