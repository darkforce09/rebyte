//! Process-wide slot caps, Linux `/proc/meminfo` & `/proc/pressure/memory` sampling,
//! and hysteresis memory-pressure admission gate.
//!
//! Hard OS-level memory enforcement:
//! - **Linux**: auto-started `rebyte daemon` runs inside `systemd-run --user --scope` with
//!   `MemoryHigh=12G` (`12,288 MiB`) and `MemoryMax=16G` (`16,384 MiB`), configured in
//!   `rebyte_core::daemon_ipc::client`.
//! - **Windows (deferred later work)**: Windows Job Object (`CreateJobObjectW` +
//!   `JOB_OBJECT_LIMIT_JOB_MEMORY` + `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) is deferred to
//!   a follow-up Windows pass per Section 7.3 of the workspace restructure plan.

use std::time::{Duration, Instant};

/// Global concurrent `cl.exe` slots across all worktree sessions (scaled for sharded Linux Wine
/// prefixes; still strictly bounded by the MemoryGate 4 GiB floor and PSI backoff).
/// Batched `/MP<N>` invocations cap `N` to available global slots and acquire `N` permits.
pub const MAX_COMPILE_SLOTS: usize = 12;

/// Global concurrent function emulations across all worktree sessions (pure-Rust `FastVM`
/// uses ~40 KiB per slot, multiplexed across the bounded shared emulation thread pool).
pub const MAX_EMU_SLOTS: usize = 100;

/// Inner concurrency cap for heavy Unicorn 2.1.5 fallback instances (~65 MiB virtual / RSS guard).
pub const MAX_UNICORN_SLOTS: usize = 8;

/// Minimum available RAM (`MemAvailable`) required to admit new compile/emu work (Phase 0).
pub const MIN_FREE_MEM_MB: u64 = 4096;

/// Hysteresis resume threshold for `MemAvailable` after soft/hard backoff (Phase 0).
pub const RESUME_FREE_MEM_MB: u64 = 4608;

/// `/proc/pressure/memory` `avg10` soft backoff threshold for `some` (Phase 0).
pub const PSI_SOFT_SOME: f64 = 5.0;
/// `/proc/pressure/memory` `avg10` soft backoff threshold for `full` (Phase 0).
pub const PSI_SOFT_FULL: f64 = 1.0;

/// `/proc/pressure/memory` `avg10` hard pause threshold for `some` (Phase 0).
pub const PSI_HARD_SOME: f64 = 15.0;
/// `/proc/pressure/memory` `avg10` hard pause threshold for `full` (Phase 0).
pub const PSI_HARD_FULL: f64 = 5.0;

/// `/proc/pressure/memory` `avg10` hysteresis resume threshold for `some` (Phase 0).
pub const RESUME_PSI_SOME: f64 = 2.0;
/// `/proc/pressure/memory` `avg10` hysteresis resume threshold for `full` (Phase 0).
pub const RESUME_PSI_FULL: f64 = 0.5;

/// Shared Rayon emulation thread count: `REBYTE_EMU_THREADS` override or `(cpus * 3 / 4).clamp(4, 24)`
/// (`21` on 28-thread i7-14700K, leaving headroom for desktop responsiveness and compiles).
pub fn emulation_thread_count() -> usize {
    if let Some(threads) = rebyte_core::config::env().emu_threads {
        return threads.clamp(1, 64);
    }
    let cpus = std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(8);
    (cpus * 3 / 4).clamp(4, 24)
}

/// Raw Linux memory and PSI sample.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MemorySample {
    pub mem_available_mb: u64,
    pub psi_some10: f64,
    pub psi_full10: f64,
    /// `true` when `/proc/meminfo` was readable (Linux); `false` on Windows/other OSes.
    pub sampled: bool,
}

/// Hysteresis-guarded pressure tier controlling scheduler slot admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PressureLevel {
    #[default]
    Normal,
    SoftBackoff,
    HardPause,
}

/// Stateful hysteresis admission evaluator fed by [`sample_system_memory`].
#[derive(Debug, Clone, Default)]
pub struct MemoryGate {
    level: PressureLevel,
    last: MemorySample,
}

impl MemoryGate {
    /// Creates a new memory gate starting at [`PressureLevel::Normal`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the current [`PressureLevel`].
    pub fn level(&self) -> PressureLevel {
        self.level
    }

    /// Returns the most recent [`MemorySample`].
    pub fn last_sample(&self) -> MemorySample {
        self.last
    }

    /// Returns `true` when memory pressure has backed off slot admission.
    pub fn is_backed_off(&self) -> bool {
        self.level != PressureLevel::Normal
    }

    /// Updates the hysteresis state from a fresh sample and returns the new [`PressureLevel`].
    pub fn update(&mut self, sample: MemorySample) -> PressureLevel {
        self.last = sample;
        if !sample.sampled {
            self.level = PressureLevel::Normal;
            return self.level;
        }
        let hard_trigger = sample.mem_available_mb < MIN_FREE_MEM_MB
            || sample.psi_some10 >= PSI_HARD_SOME
            || sample.psi_full10 >= PSI_HARD_FULL;
        let soft_trigger = sample.psi_some10 >= PSI_SOFT_SOME || sample.psi_full10 >= PSI_SOFT_FULL;
        let can_resume = sample.mem_available_mb >= RESUME_FREE_MEM_MB
            && sample.psi_some10 < RESUME_PSI_SOME
            && sample.psi_full10 < RESUME_PSI_FULL;

        self.level = match self.level {
            PressureLevel::Normal => {
                if hard_trigger {
                    PressureLevel::HardPause
                } else if soft_trigger {
                    PressureLevel::SoftBackoff
                } else {
                    PressureLevel::Normal
                }
            }
            PressureLevel::SoftBackoff => {
                if hard_trigger {
                    PressureLevel::HardPause
                } else if can_resume {
                    PressureLevel::Normal
                } else {
                    PressureLevel::SoftBackoff
                }
            }
            PressureLevel::HardPause => {
                if hard_trigger {
                    PressureLevel::HardPause
                } else if can_resume {
                    PressureLevel::Normal
                } else {
                    PressureLevel::SoftBackoff
                }
            }
        };
        self.level
    }

    /// Refreshes from the OS (`/proc/meminfo` + `/proc/pressure/memory` on Linux).
    pub fn refresh_from_os(&mut self) -> PressureLevel {
        self.update(sample_system_memory())
    }

    /// Effective slot cap under the current pressure level:
    /// - `Normal`: full `max_slots`
    /// - `SoftBackoff`: half `max_slots` (at least 1 so in-flight work drains)
    /// - `HardPause`: `0` (pause all new slot grants until memory recovers)
    pub fn effective_slots(&self, max_slots: usize) -> usize {
        match self.level {
            PressureLevel::Normal => max_slots,
            PressureLevel::SoftBackoff => (max_slots / 2).max(1),
            PressureLevel::HardPause => 0,
        }
    }
}

/// Coordinates non-blocking single-flight `/proc` sampling outside the scheduler mutex.
#[derive(Debug, Default)]
pub(super) struct MemorySampler {
    gate: MemoryGate,
    last_sample: Option<Instant>,
    sampling: bool,
}

impl MemorySampler {
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Claims the right to read `/proc` outside the scheduler lock when `ttl` has elapsed.
    pub(super) fn try_begin_sample(&mut self, enforce: bool, ttl: Duration) -> bool {
        if !enforce || self.sampling {
            return false;
        }
        let stale = self.last_sample.is_none_or(|ts| ts.elapsed() >= ttl);
        if !stale {
            return false;
        }
        self.sampling = true;
        true
    }

    /// Clears the in-flight sampling flag if sampling unwound before [`Self::finish_sample`].
    pub(super) fn abort_sample(&mut self) {
        self.sampling = false;
    }

    /// Applies a fresh OS sample, resets the in-flight sampling flag, and reports whether
    /// effective compile or emulation slot capacity increased.
    pub(super) fn finish_sample(
        &mut self,
        sample: MemorySample,
        enforce: bool,
        max_compile: usize,
        max_emu: usize,
    ) -> (bool, bool) {
        let old_compile = self.effective_slots(enforce, max_compile);
        let old_emu = self.effective_slots(enforce, max_emu);
        self.gate.update(sample);
        self.last_sample = Some(Instant::now());
        self.sampling = false;
        (
            self.effective_slots(enforce, max_compile) > old_compile,
            self.effective_slots(enforce, max_emu) > old_emu,
        )
    }

    pub(super) fn effective_slots(&self, enforce: bool, max_slots: usize) -> usize {
        if enforce {
            self.gate.effective_slots(max_slots)
        } else {
            max_slots
        }
    }

    pub(super) fn last_sample(&self) -> MemorySample {
        self.gate.last_sample()
    }

    pub(super) fn is_backed_off(&self) -> bool {
        self.gate.is_backed_off()
    }
}

/// Parses `MemAvailable:` (in kB) from `/proc/meminfo` text into MiB.
pub fn parse_meminfo_available_mb(text: &str) -> Option<u64> {
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemAvailable:") {
            let kb: u64 = rest.split_whitespace().next()?.parse().ok()?;
            return Some(kb / 1024);
        }
    }
    None
}

/// Parses `some avg10=...` and `full avg10=...` from `/proc/pressure/memory` text.
pub fn parse_psi_memory(text: &str) -> (f64, f64) {
    let mut some10 = 0.0f64;
    let mut full10 = 0.0f64;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(kind) = parts.next() else {
            continue;
        };
        for token in parts {
            if let Some(val) = token.strip_prefix("avg10=")
                && let Ok(parsed) = val.parse::<f64>()
                && parsed.is_finite()
            {
                match kind {
                    "some" => some10 = parsed,
                    "full" => full10 = parsed,
                    _ => {}
                }
            }
        }
    }
    (some10, full10)
}

/// Reads current system memory and PSI pressure on Linux (safe no-op on other platforms).
pub fn sample_system_memory() -> MemorySample {
    #[cfg(target_os = "linux")]
    {
        let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") else {
            return MemorySample::default();
        };
        let Some(mem_available_mb) = parse_meminfo_available_mb(&meminfo) else {
            return MemorySample::default();
        };
        let (psi_some10, psi_full10) = std::fs::read_to_string("/proc/pressure/memory")
            .ok()
            .map(|text| parse_psi_memory(&text))
            .unwrap_or((0.0, 0.0));
        MemorySample {
            mem_available_mb,
            psi_some10,
            psi_full10,
            sampled: true,
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        MemorySample::default()
    }
}
