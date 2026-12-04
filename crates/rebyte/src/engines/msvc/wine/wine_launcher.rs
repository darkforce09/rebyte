//! Builds the native or Wine command prefix and keeps a persistent `wineserver` warm on Linux.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

use super::super::toolset::compile_arguments::{msvc_system_include_dirs, native_with};
use super::install_cleanup::neutralize_vctip;
use super::run_tool::{WARMUP_TIMEOUT, wait_status_with_timeout};
use rebyte_core::workspace as paths;

/// Command prefix and environment that start a Windows executable of the pinned MSVC toolset.
#[derive(Debug, Clone)]
pub struct Launcher {
    /// Command prefix arguments before the Windows executable (empty on native Windows).
    pub prefix: Vec<String>,
    /// Process environment variables configured for the tool invocation.
    pub env: HashMap<String, String>,
    /// Whether commands run under Wine (`true` on Linux/Unix, `false` on native Windows).
    pub wine: bool,
}

impl Launcher {
    /// Sets an environment variable for the launched tool. Under `distrobox-host-exec` the
    /// process environment does not cross to the host, so the variable also goes into the
    /// `env NAME=value` prefix right before `wine`.
    pub fn set_env(&mut self, name: &str, value: &str) {
        self.env.insert(name.to_string(), value.to_string());
        if self
            .prefix
            .first()
            .is_some_and(|head| head == "distrobox-host-exec")
            && let Some(pos) = self.prefix.iter().rposition(|arg| arg == "wine")
        {
            let assignment = format!("{name}={value}");
            let existing = self.prefix[..pos]
                .iter()
                .position(|arg| arg.starts_with(&format!("{name}=")));
            match existing {
                Some(at) => self.prefix[at] = assignment,
                None => self.prefix.insert(pos, assignment),
            }
        }
    }
}

fn has_wine() -> bool {
    static HAS_WINE: OnceLock<bool> = OnceLock::new();
    *HAS_WINE.get_or_init(|| paths::which("wine").is_some())
}

fn has_distrobox_host_exec() -> bool {
    static HAS_HOST_EXEC: OnceLock<bool> = OnceLock::new();
    *HAS_HOST_EXEC.get_or_init(|| paths::which("distrobox-host-exec").is_some())
}

/// Returns a cached [`Arc<Launcher>`] for the active `.rebyte/` installation, caching only
/// successful builds that include discovered MSVC/Windows SDK system include directories.
pub(in crate::engines::msvc) fn cached_launcher() -> Result<Arc<Launcher>, crate::Error> {
    static CACHE: OnceLock<RwLock<HashMap<PathBuf, Arc<Launcher>>>> = OnceLock::new();
    let dir_key = paths::rebyte_dir().ok();
    let cache = CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some(dir) = &dir_key
        && let Some(hit) = cache
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .get(dir)
    {
        return Ok(Arc::clone(hit));
    }

    let mut launched = launcher_for(
        cfg!(windows),
        !cfg!(windows) && has_wine(),
        !cfg!(windows) && has_distrobox_host_exec(),
    )?;
    let sys_includes = msvc_system_include_dirs();
    let has_sys_includes = !sys_includes.is_empty();
    if has_sys_includes {
        let joined = sys_includes
            .iter()
            .map(|dir| native_with(dir, cfg!(windows)))
            .collect::<Vec<_>>()
            .join(";");
        let merged = match launched.env.get("INCLUDE") {
            Some(existing) if !existing.trim().is_empty() => format!("{joined};{existing}"),
            _ => joined,
        };
        launched.env.insert("INCLUDE".to_string(), merged.clone());
        if launched
            .prefix
            .first()
            .is_some_and(|head| head == "distrobox-host-exec")
            && let Some(pos) = launched.prefix.iter().rposition(|arg| arg == "wine")
        {
            launched.prefix.insert(pos, format!("INCLUDE={merged}"));
        }
    }
    let arc = Arc::new(launched);
    if has_sys_includes && let Some(dir) = dir_key {
        cache
            .write()
            .unwrap_or_else(|error| error.into_inner())
            .insert(dir, Arc::clone(&arc));
    }
    Ok(arc)
}

/// Builds the active platform's [`Launcher`], injecting MSVC and Windows SDK `INCLUDE` paths.
pub fn launcher() -> Result<Launcher, crate::Error> {
    Ok(cached_launcher()?.as_ref().clone())
}

/// Builds a [`Launcher`] for an explicit `.rebyte/` directory using detected host tools.
pub(in crate::engines::msvc) fn launcher_for_rebyte_dir(
    rebyte_dir: &Path,
) -> Result<Launcher, crate::Error> {
    launcher_with_rebyte_dir(
        Some(rebyte_dir),
        cfg!(windows),
        !cfg!(windows) && has_wine(),
        !cfg!(windows) && has_distrobox_host_exec(),
    )
}

/// Builds a [`Launcher`] for the given platform and host-Wine availability flags.
pub fn launcher_for(
    windows: bool,
    has_wine: bool,
    has_host_exec: bool,
) -> Result<Launcher, crate::Error> {
    launcher_with_rebyte_dir(None, windows, has_wine, has_host_exec)
}

pub(in crate::engines::msvc) fn launcher_with_rebyte_dir(
    explicit_rebyte_dir: Option<&Path>,
    windows: bool,
    has_wine: bool,
    has_host_exec: bool,
) -> Result<Launcher, crate::Error> {
    let mut env: HashMap<String, String> = std::env::vars().collect();
    if windows {
        return Ok(Launcher {
            prefix: Vec::new(),
            env,
            wine: false,
        });
    }
    let rebyte_dir = match explicit_rebyte_dir {
        Some(dir) => dir.to_path_buf(),
        None => paths::rebyte_dir()?,
    };
    let wine_prefix = paths::wine_default_prefix_in(&rebyte_dir);
    env.insert(
        "WINEPREFIX".to_string(),
        wine_prefix.to_string_lossy().into_owned(),
    );
    env.insert("WINEDEBUG".to_string(), "-all".to_string());
    env.insert(
        "WINEDLLOVERRIDES".to_string(),
        "mscoree,mshtml=".to_string(),
    );
    env.remove("DISPLAY");
    env.remove("WAYLAND_DISPLAY");
    if has_wine {
        return Ok(Launcher {
            prefix: vec!["wine".to_string()],
            env,
            wine: true,
        });
    }
    if has_host_exec {
        let mut prefix = vec![
            "distrobox-host-exec".to_string(),
            "env".to_string(),
            "-u".to_string(),
            "DISPLAY".to_string(),
            "-u".to_string(),
            "WAYLAND_DISPLAY".to_string(),
        ];
        for name in ["WINEPREFIX", "WINEDEBUG", "WINEDLLOVERRIDES"] {
            prefix.push(format!("{name}={}", env[name]));
        }
        prefix.push("wine".to_string());
        return Ok(Launcher {
            prefix,
            env,
            wine: true,
        });
    }
    Err(crate::Error::Service(
        "Wine is not installed: the Microsoft compiler needs it on this system (docs/RUNBOOK.md)"
            .to_string(),
    ))
}

const WINESERVER_PERSIST_SECS: &str = "-p1800";
const WINESERVER_REWARM_AFTER_MS: u64 = 1_500_000;
const WARM_WAIT_POLL: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WarmPhase {
    NeverWarmed,
    Warming,
    Warmed { rewarming: bool },
}

struct PrefixWarmState {
    last_warm_ms: AtomicU64,
    phase: Mutex<WarmPhase>,
    cv: Condvar,
}

struct WarmGuard<'a> {
    state: &'a PrefixWarmState,
    cold_start: bool,
    completed: bool,
}

impl Drop for WarmGuard<'_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        let mut phase = self
            .state
            .phase
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if self.cold_start {
            *phase = WarmPhase::NeverWarmed;
        } else if matches!(*phase, WarmPhase::Warmed { rewarming: true }) {
            *phase = WarmPhase::Warmed { rewarming: false };
        }
        drop(phase);
        self.state.cv.notify_all();
    }
}

fn monotonic_ms() -> u64 {
    static PROCESS_EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = PROCESS_EPOCH.get_or_init(Instant::now);
    let elapsed = u64::try_from(epoch.elapsed().as_millis()).unwrap_or(u64::MAX - 1);
    // Offset by 1ms so `0` strictly represents "never warmed".
    elapsed.saturating_add(1)
}

fn prefix_warm_state(prefix_path: &Path) -> Arc<PrefixWarmState> {
    static WARMED_PREFIXES: OnceLock<RwLock<HashMap<PathBuf, Arc<PrefixWarmState>>>> =
        OnceLock::new();
    let map = WARMED_PREFIXES.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some(existing) = map
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .get(prefix_path)
    {
        return Arc::clone(existing);
    }
    let mut guard = map.write().unwrap_or_else(|error| error.into_inner());
    Arc::clone(guard.entry(prefix_path.to_path_buf()).or_insert_with(|| {
        Arc::new(PrefixWarmState {
            last_warm_ms: AtomicU64::new(0),
            phase: Mutex::new(WarmPhase::NeverWarmed),
            cv: Condvar::new(),
        })
    }))
}

fn is_warm_fresh(state: &PrefixWarmState) -> bool {
    let last = state.last_warm_ms.load(Ordering::Acquire);
    last != 0 && monotonic_ms().saturating_sub(last) < WINESERVER_REWARM_AFTER_MS
}

/// Starts a persistent `wineserver` and primes background Wine services once per
/// `WINEPREFIX` with `/dev/null` stdio so `cl.exe`/`undname.exe` calls avoid cold starts.
pub fn ensure_wineserver_warm_with(launcher: &Launcher) {
    if !launcher.wine || cfg!(windows) {
        return;
    }
    let Some(prefix) = launcher.env.get("WINEPREFIX") else {
        return;
    };
    let Some((last_arg, head)) = launcher.prefix.split_last() else {
        return;
    };
    if last_arg != "wine" {
        return;
    }

    let state = prefix_warm_state(Path::new(prefix));
    if is_warm_fresh(&state) {
        return;
    }

    let cold_start = {
        let mut phase = state
            .phase
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        loop {
            if is_warm_fresh(&state) {
                return;
            }
            match *phase {
                WarmPhase::NeverWarmed => {
                    *phase = WarmPhase::Warming;
                    break true;
                }
                WarmPhase::Warming => {
                    if rebyte_core::job_context::is_immediate_stop() {
                        return;
                    }
                    let (next, _) = state
                        .cv
                        .wait_timeout(phase, WARM_WAIT_POLL)
                        .unwrap_or_else(|error| error.into_inner());
                    phase = next;
                }
                WarmPhase::Warmed { rewarming: false } => {
                    *phase = WarmPhase::Warmed { rewarming: true };
                    break false;
                }
                WarmPhase::Warmed { rewarming: true } => {
                    // Another thread is already running periodic rewarm while `wineserver -p1800`
                    // still has persist headroom; concurrent callers proceed immediately.
                    return;
                }
            }
        }
    };

    let mut guard = WarmGuard {
        state: &state,
        cold_start,
        completed: false,
    };

    static VCTIP_CHECKED: OnceLock<()> = OnceLock::new();
    VCTIP_CHECKED.get_or_init(|| {
        if let Ok(root) = paths::root() {
            neutralize_vctip(&root);
        }
    });

    if rebyte_core::job_context::is_immediate_stop() {
        return;
    }
    let _ = std::fs::create_dir_all(prefix);

    let mut server = if head.is_empty() {
        let mut command = std::process::Command::new("wineserver");
        command.arg(WINESERVER_PERSIST_SECS);
        command
    } else {
        let mut command = std::process::Command::new(&head[0]);
        command.args(&head[1..]);
        command.args(["wineserver", WINESERVER_PERSIST_SECS]);
        command
    };
    server.envs(&launcher.env);
    wait_status_with_timeout(server, WARMUP_TIMEOUT);

    if rebyte_core::job_context::is_immediate_stop() {
        return;
    }

    let mut prime = std::process::Command::new(&launcher.prefix[0]);
    prime
        .args(&launcher.prefix[1..])
        .args(["cmd.exe", "/c", "exit"])
        .envs(&launcher.env);
    wait_status_with_timeout(prime, WARMUP_TIMEOUT);

    if rebyte_core::job_context::is_immediate_stop() {
        return;
    }

    let done_ms = monotonic_ms();
    let mut phase = state
        .phase
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    state.last_warm_ms.store(done_ms, Ordering::Release);
    *phase = WarmPhase::Warmed { rewarming: false };
    guard.completed = true;
    drop(phase);
    state.cv.notify_all();
}

/// Explicitly warms the configured Wine prefix(es) before spawning parallel compiler workers.
pub fn warm_wineserver() -> Result<(), crate::Error> {
    if cfg!(windows) {
        return Ok(());
    }
    super::wine_shards::warm_all_wine_shards()
}
