//! Live worker status entries and pure activity models driven by `rebyte daemon`'s `subscribe` stream.

use serde::Serialize;

use crate::FunctionState;
use crate::daemon_ipc::{
    JobSummary, LiveAgent, LiveCompile, LiveEmu, PausedPool, SchedulerSnapshot,
};

/// Coarse stage within an active attempt derived from daemon live-agent reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttemptStep {
    Preparing,
    CallingModel,
    Writing,
    Building,
}

impl AttemptStep {
    /// Parses a daemon live-agent stage string into an [`AttemptStep`].
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "preparing" | "prompt" => Self::Preparing,
            "writing" | "write" => Self::Writing,
            "building" | "build" | "compiling" | "compile" | "checking" | "check" => Self::Building,
            _ => Self::CallingModel,
        }
    }
}

/// One unit currently being worked on by a live daemon agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ActiveUnit {
    pub area: String,
    pub stem: String,
    /// Function start address, or `0` for a class-header run.
    pub addr: u64,
    pub last_active_unix: i64,
    pub stage_hint: String,
    pub stage: AttemptStep,
    pub tries: usize,
    /// Number of call attempts already recorded in `rebyte.db` for this unit.
    pub recorded: usize,
}

/// One unit recently finalized (non-open state) derived from in-memory call history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DoneUnit {
    pub area: String,
    pub stem: String,
    pub addr: u64,
    pub state: FunctionState,
    pub tries: usize,
}

/// Active compiler invocation broadcast from the daemon.
#[derive(Clone, Debug, Serialize)]
pub struct CompileEntry {
    pub name: String,
    pub source: String,
    pub pid: u32,
    pub start_unix: i64,
    /// The ladder unit the source belongs to, when it sits in a work-dir try
    /// folder (`<area>/<stem>/<hex>/tryNN/…`); `None` for repository sources.
    pub unit: Option<SourceUnit>,
    /// A header probe (`<stem>__header_t<N>`) rather than the unit itself.
    pub header_probe: bool,
}

impl CompileEntry {
    /// Converts a daemon [`LiveCompile`] event into a [`CompileEntry`].
    pub fn from_live(live: &LiveCompile) -> Self {
        Self {
            unit: source_unit(&live.source),
            header_probe: live.header_probe || live.name.contains("__header_t"),
            name: live.name.clone(),
            source: live.source.clone(),
            pid: live.id as u32,
            start_unix: live.start_unix,
        }
    }
}

/// Parsed work-directory unit identity extracted from a compile source path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SourceUnit {
    pub area: String,
    /// The unit's trial folder name: its stem, or the short form
    /// [`trial_stem_folder`](crate::workspace::trial_stem_folder) gives a long stem.
    pub stem: String,
    pub address: u64,
    pub try_no: u32,
}

/// Active emulator verification run broadcast from the daemon.
#[derive(Clone, Debug, Serialize)]
pub struct EmuEntry {
    pub address: u64,
    pub run: u64,
    pub of: u64,
    /// When the check started.
    pub start_unix: i64,
}

impl EmuEntry {
    /// Converts a daemon [`LiveEmu`] event into an [`EmuEntry`].
    pub fn from_live(live: &LiveEmu) -> Self {
        Self {
            address: live.address,
            run: live.run,
            of: live.of,
            start_unix: live.start_unix,
        }
    }
}

/// Live status payload pushed by `rebyte daemon` via `status_event` to `subscribe` clients.
#[derive(Clone, Debug, Default)]
pub struct LiveStatus {
    pub scheduler: SchedulerSnapshot,
    pub jobs: Vec<JobSummary>,
    pub compiles: Vec<CompileEntry>,
    pub emulations: Vec<EmuEntry>,
    pub agents: Vec<LiveAgent>,
    pub paused_pools: Vec<PausedPool>,
}

impl LiveStatus {
    /// Builds a sorted [`LiveStatus`] snapshot from one daemon `StatusEvent` payload.
    pub fn from_event(
        scheduler: SchedulerSnapshot,
        jobs: Vec<JobSummary>,
        compiles: Vec<LiveCompile>,
        emulations: Vec<LiveEmu>,
        agents: Vec<LiveAgent>,
        paused_pools: Vec<PausedPool>,
    ) -> Self {
        let mut compile_entries: Vec<CompileEntry> =
            compiles.iter().map(CompileEntry::from_live).collect();
        compile_entries.sort_by(|a, b| a.start_unix.cmp(&b.start_unix).then(a.name.cmp(&b.name)));
        let mut emu_entries: Vec<EmuEntry> = emulations.iter().map(EmuEntry::from_live).collect();
        emu_entries.sort_by_key(|e| e.address);
        Self {
            scheduler,
            jobs,
            compiles: compile_entries,
            emulations: emu_entries,
            agents,
            paused_pools,
        }
    }

    /// Formats a compact single-line summary of currently paused quota pools.
    pub fn stopped_banner(&self) -> String {
        if self.paused_pools.is_empty() {
            return String::new();
        }
        let mut pools = self.paused_pools.clone();
        pools.sort_by(|a, b| a.pool.cmp(&b.pool));
        pools
            .into_iter()
            .map(|p| {
                let msg: String = p.reason.trim().chars().take(120).collect();
                format!("[{}] {msg}", p.pool)
            })
            .collect::<Vec<_>>()
            .join(" | ")
            .chars()
            .take(160)
            .collect()
    }
}

/// Reads `…/<area>/<stem>/<hex>/tryNN/<file>` out of a compile source path.
pub fn source_unit(source: &str) -> Option<SourceUnit> {
    let parts: Vec<&str> = source
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect();
    for i in (3..parts.len()).rev() {
        let Some(try_no) = parts[i]
            .strip_prefix("try")
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let hex = parts[i - 1];
        if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let Ok(address) = u64::from_str_radix(hex, 16) else {
            continue;
        };
        return Some(SourceUnit {
            area: parts[i - 3].to_string(),
            stem: parts[i - 2].to_string(),
            address,
            try_no,
        });
    }
    None
}
