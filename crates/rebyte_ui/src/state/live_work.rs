//! Live work model joining daemon active units, compile status, and emulator
//! status into one agent per unit in flight. Pure functions of a snapshot and
//! the clock so the joins stay directly testable.

use rebyte_core::ui_data::{ActiveUnit, AttemptStep, CompileEntry, EmuEntry};

/// A unit with no write, compile or emulator tick for this long is stalled
/// (its worker died or the run stopped), not working.
pub(crate) const STALL_SECS: i64 = 300;

/// Pipeline lane in which a live agent is currently executing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lane {
    Model = 0,
    Compiler = 1,
    Emulator = 2,
}

/// Fine-grained current activity of a live agent within its pipeline lane.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Activity {
    Preparing,
    CallingModel,
    Writing,
    /// Source written; compiling or checking with no live signal yet (a
    /// compile permit wait, or a worker that predates the status files).
    Queued,
    Compiling {
        header: bool,
    },
    Emulating {
        run: u64,
        of: u64,
    },
}

impl Activity {
    pub(crate) fn lane(&self) -> Lane {
        match self {
            Activity::Preparing | Activity::CallingModel | Activity::Writing => Lane::Model,
            Activity::Queued | Activity::Compiling { .. } => Lane::Compiler,
            Activity::Emulating { .. } => Lane::Emulator,
        }
    }

    /// Zero-allocation human-readable label for the current stage.
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Activity::Preparing => "Preparing prompt",
            Activity::CallingModel => "Calling model",
            Activity::Writing => "Writing source",
            Activity::Queued => "Building",
            Activity::Compiling { header: true } => "Compiling header",
            Activity::Compiling { header: false } => "Compiling",
            Activity::Emulating { .. } => "Emulating",
        }
    }

    /// Fraction through the try: model ≈ first third, compile second, emulator last.
    pub(crate) fn progress(&self) -> f32 {
        match self {
            Activity::Preparing => 0.05,
            Activity::CallingModel => 0.15,
            Activity::Writing => 0.30,
            Activity::Queued => 0.35,
            Activity::Compiling { .. } => 0.45,
            Activity::Emulating { run, of } => {
                0.55 + 0.45 * (*run as f32 / (*of).max(1) as f32).min(1.0)
            }
        }
    }
}

impl Lane {
    pub(crate) const fn index(self) -> usize {
        match self {
            Lane::Model => 0,
            Lane::Compiler => 1,
            Lane::Emulator => 2,
        }
    }

    pub(crate) fn icon(self) -> &'static str {
        match self {
            Lane::Model => "◉",
            Lane::Compiler => "⚙",
            Lane::Emulator => "▶",
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Lane::Model => "Model",
            Lane::Compiler => "Compiler",
            Lane::Emulator => "Emulator",
        }
    }
}

/// One live unit in flight across the model, compiler, or emulator lanes.
#[derive(Clone, Debug)]
pub(crate) struct Agent {
    pub(crate) area: String,
    /// The unit's file stem; `addr` 0 means the class-header ladder.
    pub(crate) stem: String,
    pub(crate) addr: u64,
    pub(crate) activity: Activity,
    /// When the current stage began (compile/emulator start, else newest write).
    pub(crate) since_unix: i64,
    /// The try being produced or checked.
    pub(crate) try_no: usize,
    pub(crate) stalled: bool,
    /// Whether a live compile or emulator signal backs this agent.
    pub(crate) signalled: bool,
}

/// Active units and loose compiler/emulator runs with no unit directory behind them.
#[derive(Clone, Debug, Default)]
pub(crate) struct LiveWork {
    pub(crate) agents: Vec<Agent>,
    pub(crate) loose_compiles: Vec<CompileEntry>,
    pub(crate) loose_emu: Vec<EmuEntry>,
}

impl Agent {
    pub(crate) fn is_header(&self) -> bool {
        self.addr == 0
    }

    /// `0x140bd…` for a function, `class header` for the class-header ladder.
    pub(crate) fn target(&self) -> String {
        if self.is_header() {
            "class header".to_string()
        } else {
            format!("{:#x}", self.addr)
        }
    }
}

impl LiveWork {
    pub(crate) fn working(&self) -> impl Iterator<Item = &Agent> {
        self.agents.iter().filter(|a| !a.stalled)
    }

    pub(crate) fn stalled(&self) -> impl Iterator<Item = &Agent> {
        self.agents.iter().filter(|a| a.stalled)
    }

    pub(crate) fn stalled_count(&self) -> usize {
        self.stalled().count()
    }

    pub(crate) fn agent_for(&self, addr: u64) -> Option<&Agent> {
        if addr == 0 {
            return None;
        }
        self.agents.iter().find(|a| a.addr == addr)
    }

    /// Live areas in a stable order, for hue assignment.
    pub(crate) fn areas(&self) -> Vec<&str> {
        let mut areas: Vec<&str> = self.working().map(|a| a.area.as_str()).collect();
        areas.sort_unstable();
        areas.dedup();
        areas
    }

    pub(crate) fn working_count(&self) -> usize {
        self.working().count()
    }

    pub(crate) fn is_live(&self) -> bool {
        self.working_count() > 0 || !self.loose_compiles.is_empty() || !self.loose_emu.is_empty()
    }

    /// Updates stall status for all agents purely in memory as `now` advances.
    /// Drops newly quiet class-header agents and returns `true` if any agent changed
    /// stall status or was removed.
    pub(crate) fn update_stalled(&mut self, now: i64) -> bool {
        let mut changed = false;
        self.agents.retain_mut(|agent| {
            let next_stalled = !agent.signalled && now - agent.since_unix > STALL_SECS;
            if next_stalled && agent.is_header() {
                changed = true;
                return false;
            }
            if agent.stalled != next_stalled {
                agent.stalled = next_stalled;
                changed = true;
            }
            true
        });
        changed
    }
}

fn starts_with_hex_t(text: &str, addr: u64) -> bool {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut buf = [0u8; 18];
    let start = if addr == 0 {
        buf[15] = b'0';
        15
    } else {
        let mut value = addr;
        let mut pos = 16usize;
        while value > 0 {
            pos -= 1;
            buf[pos] = HEX[(value & 0xf) as usize];
            value >>= 4;
        }
        pos
    };
    buf[16] = b'_';
    buf[17] = b't';
    text.as_bytes().starts_with(&buf[start..18])
}

fn matches_area_stem_name(name: &str, area: &str, stem: &str, addr: u64) -> bool {
    if name == stem {
        return true;
    }
    if name
        .strip_prefix(area)
        .and_then(|rest| rest.strip_prefix("__"))
        == Some(stem)
    {
        return true;
    }
    if let Some(after_stem) = name
        .strip_prefix(stem)
        .and_then(|rest| rest.strip_prefix("__"))
    {
        return after_stem.starts_with("header_t") || starts_with_hex_t(after_stem, addr);
    }
    false
}

fn compile_matches(entry: &CompileEntry, unit: &ActiveUnit) -> bool {
    match &entry.unit {
        Some(src) => {
            src.area == unit.area
                && src.address == unit.addr
                && src.stem == rebyte_core::workspace::trial_stem_folder(&unit.stem)
        }
        None => matches_area_stem_name(&entry.name, &unit.area, &unit.stem, unit.addr),
    }
}

/// Joins active units with live compiler and emulator entries into a sorted [`LiveWork`] projection.
pub(crate) fn build(
    active: &[ActiveUnit],
    compile: &[CompileEntry],
    emu: &[EmuEntry],
    now: i64,
) -> LiveWork {
    let mut used_compile = vec![false; compile.len()];
    let mut used_emu = vec![false; emu.len()];
    let mut agents = Vec::with_capacity(active.len());
    for unit in active {
        let emu_hit = emu.iter().position(|e| e.address == unit.addr);
        let compile_hit = compile.iter().position(|c| compile_matches(c, unit));
        let (activity, since) = if let Some(i) = emu_hit {
            used_emu[i] = true;
            let e = &emu[i];
            let since = if e.start_unix > 0 {
                e.start_unix
            } else {
                unit.last_active_unix
            };
            (
                Activity::Emulating {
                    run: e.run,
                    of: e.of,
                },
                since,
            )
        } else if let Some(i) = compile_hit {
            used_compile[i] = true;
            let c = &compile[i];
            (
                Activity::Compiling {
                    header: c.header_probe,
                },
                if c.start_unix > 0 {
                    c.start_unix
                } else {
                    unit.last_active_unix
                },
            )
        } else {
            let judged = unit.tries > 0 && unit.recorded >= unit.tries;
            if judged && unit.addr == 0 && unit.stage == AttemptStep::Building {
                // The header ladder logged its verdict: that folder is finished.
                continue;
            }
            let activity = match unit.stage {
                AttemptStep::Preparing => Activity::Preparing,
                AttemptStep::CallingModel => Activity::CallingModel,
                AttemptStep::Writing => Activity::Writing,
                AttemptStep::Building if judged => Activity::Preparing,
                AttemptStep::Building => Activity::Queued,
            };
            (activity, unit.last_active_unix)
        };
        // A compile or emulator tick proves the worker alive; otherwise go by writes.
        let signalled = emu_hit.is_some() || compile_hit.is_some();
        let stalled = !signalled && now - unit.last_active_unix > STALL_SECS;
        // Header work is short; a quiet header folder is finished, not stuck.
        if stalled && unit.addr == 0 {
            continue;
        }
        let try_no = match activity.lane() {
            Lane::Model => unit.tries + 1,
            _ => unit.tries.max(1),
        };
        agents.push(Agent {
            area: unit.area.clone(),
            stem: unit.stem.clone(),
            addr: unit.addr,
            activity,
            since_unix: since,
            try_no,
            stalled,
            signalled,
        });
    }
    // Oldest stage first: rows keep their place while they run, new work lands below.
    agents.sort_by(|a, b| a.since_unix.cmp(&b.since_unix).then(a.addr.cmp(&b.addr)));
    LiveWork {
        agents,
        loose_compiles: compile
            .iter()
            .zip(&used_compile)
            .filter(|(_, used)| !**used)
            .map(|(c, _)| c.clone())
            .collect(),
        loose_emu: emu
            .iter()
            .zip(&used_emu)
            .filter(|(_, used)| !**used)
            .map(|(e, _)| e.clone())
            .collect(),
    }
}
