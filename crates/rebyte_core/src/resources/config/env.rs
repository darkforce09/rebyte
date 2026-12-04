//! Single centralized reader for all `REBYTE_*` and provider API-key environment variables.

use std::path::PathBuf;

/// Typed snapshot of all supported environment variables read across the workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnvConfig {
    /// Optional dashboard theme pin (`REBYTE_THEME=light|dark`).
    pub theme: Option<String>,
    /// Contributor owner override (`REBYTE_OWNER`).
    pub owner: Option<String>,
    /// Target executable directory override (`REBYTE_ENGINE`).
    pub engine_dir: Option<PathBuf>,
    /// Ghidra export directory override (`REBYTE_EXPORT`).
    pub export_dir: Option<PathBuf>,
    /// Explicit daemon executable override (`REBYTE_DAEMON_EXE`).
    pub daemon_exe: Option<PathBuf>,
    /// Disables wrapping auto-started Linux daemons in `systemd-run --user --scope` (`REBYTE_NO_SYSTEMD_SCOPE`).
    pub no_systemd_scope: bool,
    /// Test-only daemon build-ID override (`REBYTE_TEST_BUILD_ID`).
    pub test_build_id: Option<String>,
    /// Daemon idle exit timeout override in seconds (`REBYTE_DAEMON_IDLE_TIMEOUT`).
    pub daemon_idle_timeout: Option<u64>,
    /// Enables test-only daemon job kinds (`REBYTE_ENABLE_TEST_JOBS`).
    pub enable_test_jobs: bool,
    /// Disables the Linux `/proc/meminfo` + PSI scheduler admission gate (`REBYTE_DISABLE_MEM_GATE`).
    pub disable_mem_gate: bool,
    /// Optional emulation concurrency slot override (`REBYTE_EMU_CONCURRENCY`).
    pub emu_concurrency: Option<usize>,
    /// Optional shared emulation thread-pool size override (`REBYTE_EMU_THREADS`).
    pub emu_threads: Option<usize>,
    /// Optional emulation backend mode override (`REBYTE_EMU_BACKEND=auto|fast|unicorn|verify`).
    pub emu_backend: Option<String>,
    /// Debugging aid: prints, for every seed of one function, how the seed was judged, how both
    /// runs ended and what the stand-in calls of the game's run answered
    /// (`REBYTE_TRACE_CALLS=0x14…[:0x14…]`: the function, optionally one callee).
    pub trace_calls: Option<String>,
    /// Debugging aid: prints, for each branch a function's check leaves with an unreached side,
    /// what the jump depends on (`REBYTE_EXPLAIN_UNREACHED`).
    pub explain_unreached: bool,
    /// Seeds no reference counts into objects (`REBYTE_NO_COUNT_SEEDING`).
    pub no_count_seeding: bool,
    /// Disables SQLite semantic example retrieval (`REBYTE_NO_EMBEDDINGS`).
    pub no_embeddings: bool,
    /// Deterministic test-double reply file path (`REBYTE_FAKE_CALLS`).
    pub fake_calls: Option<String>,
    /// Raw `GEMINI_API_KEY` value (may contain comma/newline-separated keys).
    pub gemini_api_key: Option<String>,
    /// Raw `GOOGLE_API_KEY` fallback value (may contain comma/newline-separated keys).
    pub google_api_key: Option<String>,
    /// Primary Muse contributor API key (`META_API_KEY`).
    pub meta_api_key: Option<String>,
    /// Secondary Muse contributor API key (`ANTHROPIC_AUTH_TOKEN`).
    pub anthropic_auth_token: Option<String>,
    /// Number of independent Linux Wine prefixes for parallel `cl.exe` scaling (`REBYTE_WINE_SHARDS`).
    pub wine_shards: Option<usize>,
    /// Enables shared `/Yc`/`/Yu` precompiled header caching for `engine/engine.h` (`REBYTE_USE_PCH`).
    pub use_pch: bool,
    /// Disables isolated single-function shadow-TU trial compilation (`REBYTE_NO_SHADOW_TU`).
    pub no_shadow_tu: bool,
    /// Set when running inside an Antigravity agent shell (`ANTIGRAVITY_AGENT`).
    pub antigravity_agent: bool,
}

fn non_empty_trimmed(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn non_empty(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn non_empty_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn presence_flag(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

fn truthy_flag(name: &str) -> bool {
    std::env::var(name)
        .ok()
        .is_some_and(|value| !value.is_empty() && value != "0")
}

impl EnvConfig {
    /// Reads all supported process environment variables once into a typed snapshot.
    pub fn from_env() -> Self {
        Self {
            theme: non_empty_trimmed("REBYTE_THEME"),
            owner: non_empty_trimmed("REBYTE_OWNER"),
            engine_dir: non_empty_path("REBYTE_ENGINE"),
            export_dir: non_empty_path("REBYTE_EXPORT"),
            daemon_exe: non_empty_path("REBYTE_DAEMON_EXE"),
            no_systemd_scope: presence_flag("REBYTE_NO_SYSTEMD_SCOPE"),
            test_build_id: non_empty_trimmed("REBYTE_TEST_BUILD_ID"),
            daemon_idle_timeout: std::env::var("REBYTE_DAEMON_IDLE_TIMEOUT")
                .ok()
                .and_then(|value| value.trim().parse::<u64>().ok()),
            enable_test_jobs: presence_flag("REBYTE_ENABLE_TEST_JOBS"),
            disable_mem_gate: presence_flag("REBYTE_DISABLE_MEM_GATE"),
            emu_concurrency: std::env::var("REBYTE_EMU_CONCURRENCY")
                .ok()
                .and_then(|value| value.trim().parse::<usize>().ok())
                .filter(|&count| count > 0),
            emu_threads: std::env::var("REBYTE_EMU_THREADS")
                .ok()
                .and_then(|value| value.trim().parse::<usize>().ok())
                .filter(|&count| count > 0),
            emu_backend: non_empty_trimmed("REBYTE_EMU_BACKEND"),
            trace_calls: non_empty_trimmed("REBYTE_TRACE_CALLS"),
            explain_unreached: presence_flag("REBYTE_EXPLAIN_UNREACHED"),
            no_count_seeding: presence_flag("REBYTE_NO_COUNT_SEEDING"),
            no_embeddings: truthy_flag("REBYTE_NO_EMBEDDINGS"),
            fake_calls: non_empty("REBYTE_FAKE_CALLS"),
            gemini_api_key: std::env::var("GEMINI_API_KEY").ok(),
            google_api_key: std::env::var("GOOGLE_API_KEY").ok(),
            meta_api_key: non_empty("META_API_KEY"),
            anthropic_auth_token: non_empty("ANTHROPIC_AUTH_TOKEN"),
            wine_shards: std::env::var("REBYTE_WINE_SHARDS")
                .ok()
                .and_then(|value| value.trim().parse::<usize>().ok())
                .filter(|&count| count > 0),
            use_pch: truthy_flag("REBYTE_USE_PCH"),
            no_shadow_tu: truthy_flag("REBYTE_NO_SHADOW_TU"),
            antigravity_agent: presence_flag("ANTIGRAVITY_AGENT"),
        }
    }
}

/// Convenience shortcut returning a fresh [`EnvConfig::from_env`] snapshot.
pub fn env() -> EnvConfig {
    EnvConfig::from_env()
}
