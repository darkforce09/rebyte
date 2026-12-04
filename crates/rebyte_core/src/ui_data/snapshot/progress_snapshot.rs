//! Zero-disk-walk progress snapshot math reading directly from [`UiIndex`] and [`LiveStatus`].

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;

use crate::number_text::round_even;
use crate::project;
use crate::size_bands::{SizeBand, estimate_band_usd};
use crate::ui_data::index::{RecentCall, UiIndex, UnitIndex};
use crate::ui_data::snapshot::live_status::{
    ActiveUnit, AttemptStep, CompileEntry, DoneUnit, EmuEntry, LiveStatus,
};
use crate::ui_data::sync::CheckoutPaths;
use crate::{FunctionState, db_access, units, workspace};

/// Lookback window in seconds for recently finalized units shown in [`Snapshot::done`].
const RECENT_DONE_WINDOW_SECS: i64 = 30 * 60;

/// Global function counts across all units by state bucket.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Overall {
    pub identical: u64,
    pub equivalent: u64,
    pub review: u64,
    pub parked: u64,
    pub open: u64,
    pub total: u64,
}

/// Progress counters and USD cost estimate for one size band.
#[derive(Debug, Clone, Serialize)]
pub struct PhaseStat {
    pub id: String,
    pub band: String,
    pub desc: String,
    pub open: u64,
    pub done: u64,
    pub identical: u64,
    pub equivalent: u64,
    pub review: u64,
    pub parked: u64,
    pub new_headers: u64,
    pub lo: u64,
    pub hi: u64,
    pub est_usd: f64,
    pub pct: f64,
}

/// Summary of total model calls, spend, and the most recent typed call rows.
#[derive(Debug, Clone, Serialize)]
pub struct CallsSummary {
    pub total_calls: i64,
    pub muse_usd: f64,
    pub recent: Vec<RecentCall>,
}

/// Progress summary for one area in the top-areas view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AreaStat {
    pub area: String,
    pub in_sweep: bool,
    pub done: u64,
    pub review: u64,
    pub open_lt1000: u64,
    pub total: u64,
}

/// Complete JSON-serializable snapshot of reconstruction progress and live activity.
#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub timestamp: String,
    pub checkout: String,
    pub stopped: String,
    pub overall: Overall,
    pub phases: Vec<PhaseStat>,
    pub calls: CallsSummary,
    pub top_areas: Vec<AreaStat>,
    /// Live daemon agents, newest activity first.
    pub active: Vec<ActiveUnit>,
    /// Recently finalized non-open units from call history, newest first.
    pub done: Vec<DoneUnit>,
    /// Live compiler invocations, oldest first.
    pub compile: Vec<CompileEntry>,
    /// Live emulator checks ordered by address.
    pub emu: Vec<EmuEntry>,
}

fn count_phase_row<'a>(
    state: FunctionState,
    area: &'a str,
    stem: &'a str,
    has_header: bool,
    is_free: bool,
    band: &mut PhaseStat,
    seen_hdr: &mut HashSet<(&'a str, &'a str)>,
) {
    match state {
        FunctionState::Open => {
            band.open += 1;
            if !is_free && !has_header && seen_hdr.insert((area, stem)) {
                band.new_headers += 1;
            }
        }
        FunctionState::Parked => {
            band.parked += 1;
        }
        FunctionState::Identical => {
            band.done += 1;
            band.identical += 1;
        }
        FunctionState::Equivalent | FunctionState::Generated | FunctionState::Library => {
            band.done += 1;
            band.equivalent += 1;
        }
        FunctionState::Review => {
            band.done += 1;
            band.review += 1;
        }
    }
}

/// Computes a full progress snapshot without live daemon overlay data.
pub fn collect(index: &UiIndex, layout: &CheckoutPaths) -> Snapshot {
    collect_with_live(index, layout, None)
}

/// Computes a full progress snapshot from `index`, `layout`, and optional live daemon status.
pub fn collect_with_live(
    index: &UiIndex,
    layout: &CheckoutPaths,
    live: Option<&LiveStatus>,
) -> Snapshot {
    let proj = project::load_for_or_default(&layout.checkout_root);
    let eng = sweep_engine_areas(&index.units, layout);

    let mut overall = Overall::default();
    let bands = &proj.size_bands.bands;
    let mut phases: Vec<PhaseStat> = bands
        .iter()
        .map(|p| PhaseStat {
            id: p.id.clone(),
            band: format!("[{}, {})", p.min_bytes, p.max_bytes),
            desc: p.description.clone(),
            open: 0,
            done: 0,
            identical: 0,
            equivalent: 0,
            review: 0,
            parked: 0,
            new_headers: 0,
            lo: p.min_bytes,
            hi: p.max_bytes,
            est_usd: 0.0,
            pct: 100.0,
        })
        .collect();
    let mut areas: BTreeMap<&str, AreaStat> = BTreeMap::new();
    let mut seen_scoped_hdr: Vec<HashSet<(&str, &str)>> =
        bands.iter().map(|_| HashSet::new()).collect();
    let mut seen_engine_hdr: HashSet<(&str, &str)> = HashSet::new();

    for row in index.units.unit_rows() {
        let entry = areas.entry(row.area).or_insert_with(|| AreaStat {
            area: row.area.to_string(),
            in_sweep: eng.contains(row.area),
            done: 0,
            review: 0,
            open_lt1000: 0,
            total: 0,
        });
        overall.total += 1;
        entry.total += 1;

        match row.state {
            FunctionState::Identical => {
                overall.identical += 1;
                entry.done += 1;
            }
            FunctionState::Equivalent | FunctionState::Generated | FunctionState::Library => {
                overall.equivalent += 1;
                entry.done += 1;
            }
            FunctionState::Review => {
                overall.review += 1;
                entry.review += 1;
            }
            FunctionState::Parked => {
                overall.parked += 1;
            }
            FunctionState::Open => {
                overall.open += 1;
                if row.bytes < 1000 && !row.skipped {
                    entry.open_lt1000 += 1;
                }
            }
        }

        if row.skipped {
            continue;
        }
        let bytes = u64::from(row.bytes);
        let is_free = row.stem.starts_with(units::FREE);
        for (idx, (band, phase)) in phases.iter_mut().zip(bands.iter()).enumerate() {
            if !phase.all_engine
                && phase.min_bytes <= bytes
                && bytes < phase.max_bytes
                && phase.includes_area(row.area, &eng)
            {
                count_phase_row(
                    row.state,
                    row.area,
                    row.stem,
                    row.has_header,
                    is_free,
                    band,
                    &mut seen_scoped_hdr[idx],
                );
            }
        }
        if eng.contains(row.area) {
            for (band, phase) in phases.iter_mut().zip(bands.iter()) {
                if phase.all_engine && phase.min_bytes <= bytes && bytes < phase.max_bytes {
                    count_phase_row(
                        row.state,
                        row.area,
                        row.stem,
                        row.has_header,
                        is_free,
                        band,
                        &mut seen_engine_hdr,
                    );
                    break;
                }
            }
        }
    }

    for band in &mut phases {
        band.est_usd = round_even(estimate_band_usd(band.open, band.new_headers, band.lo), 2);
        let tot = band.open + band.done;
        band.pct = if tot > 0 {
            round_even(100.0 * band.done as f64 / tot as f64, 2)
        } else {
            100.0
        };
    }

    let mut top: Vec<AreaStat> = areas
        .into_values()
        .filter(|a| a.done + a.review > 0)
        .collect();
    top.sort_by(|a, b| {
        (b.done + b.review)
            .cmp(&(a.done + a.review))
            .then_with(|| a.area.cmp(&b.area))
    });
    top.truncate(20);

    let now_unix = db_access::unix_now();
    let active = live
        .map(|status| active_from_live(index, status))
        .unwrap_or_default();
    let done = index.recent_done_units(now_unix, RECENT_DONE_WINDOW_SECS);

    Snapshot {
        timestamp: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        checkout: layout.checkout_name.clone(),
        stopped: live.map(LiveStatus::stopped_banner).unwrap_or_default(),
        overall,
        phases,
        active,
        done,
        compile: live.map(|l| l.compiles.clone()).unwrap_or_default(),
        emu: live.map(|l| l.emulations.clone()).unwrap_or_default(),
        calls: CallsSummary {
            total_calls: index.calls.call_count(),
            muse_usd: round_even(index.calls.muse_usd(), 4),
            recent: index.recent_calls(20),
        },
        top_areas: top,
    }
}

/// Applies an incremental `StatusEvent` live payload onto an existing [`Snapshot`] without
/// rescanning recipe rows or touching the filesystem.
pub fn apply_live(
    snapshot: &mut Snapshot,
    index: &UiIndex,
    _layout: &CheckoutPaths,
    live: &LiveStatus,
) {
    snapshot.active = active_from_live(index, live);
    snapshot.compile = live.compiles.clone();
    snapshot.emu = live.emulations.clone();
    snapshot.stopped = live.stopped_banner();
}

fn active_from_live(index: &UiIndex, status: &LiveStatus) -> Vec<ActiveUnit> {
    let mut active: Vec<ActiveUnit> = Vec::with_capacity(status.agents.len());
    for agent in &status.agents {
        let stage = AttemptStep::parse(&agent.stage);
        if let Some(existing) = active
            .iter_mut()
            .find(|u| u.area == agent.area && u.stem == agent.stem && u.addr == agent.addr)
        {
            existing.stage = stage;
            existing.stage_hint = agent.stage.clone();
            existing.tries = existing.tries.max(agent.try_no);
            existing.last_active_unix = existing.last_active_unix.max(agent.since_unix);
        } else {
            active.push(ActiveUnit {
                area: agent.area.clone(),
                stem: agent.stem.clone(),
                addr: agent.addr,
                last_active_unix: agent.since_unix,
                stage_hint: agent.stage.clone(),
                stage,
                tries: agent.try_no,
                recorded: index.recorded_tries(&agent.area, &agent.stem, agent.addr),
            });
        }
    }
    active.sort_by(|a, b| {
        b.last_active_unix
            .cmp(&a.last_active_unix)
            .then_with(|| a.area.cmp(&b.area))
            .then_with(|| a.stem.cmp(&b.stem))
            .then_with(|| a.addr.cmp(&b.addr))
    });
    active
}

fn sweep_engine_areas(unit_index: &UnitIndex, layout: &CheckoutPaths) -> HashSet<String> {
    let owner = workspace::owner_for(&layout.checkout_root);
    let blocked = units::blocked_areas_from_claims(unit_index.claims(), &owner);
    let skip = units::skip_sweep_areas_for(&layout.checkout_root);
    let all_areas: Vec<String> = unit_index.areas().iter().map(|a| a.area.clone()).collect();
    units::engine_areas_filtered(&all_areas, &skip, &blocked)
        .into_iter()
        .collect()
}

/// Done and open function counts for one area inside a single size band.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BandAreaRow {
    pub area: String,
    pub done: u64,
    pub open: u64,
}

/// Per-area done/open counts within `band` (ignoring skipped and `Parked` functions).
pub fn band_area_rows(
    unit_index: &UnitIndex,
    layout: &CheckoutPaths,
    band: &SizeBand,
) -> Vec<BandAreaRow> {
    let eng = if band.all_engine {
        sweep_engine_areas(unit_index, layout)
    } else {
        HashSet::new()
    };
    let mut map: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
    for row in unit_index.unit_rows() {
        let in_scope = band.includes_area(row.area, &eng);
        if !in_scope || row.skipped {
            continue;
        }
        let bytes = u64::from(row.bytes);
        if bytes < band.min_bytes || bytes >= band.max_bytes {
            continue;
        }
        match row.state {
            FunctionState::Open => {
                map.entry(row.area).or_insert((0, 0)).1 += 1;
            }
            FunctionState::Identical
            | FunctionState::Equivalent
            | FunctionState::Generated
            | FunctionState::Library
            | FunctionState::Review => {
                map.entry(row.area).or_insert((0, 0)).0 += 1;
            }
            FunctionState::Parked => {}
        }
    }
    map.into_iter()
        .map(|(area, (done, open))| BandAreaRow {
            area: area.to_string(),
            done,
            open,
        })
        .collect()
}
