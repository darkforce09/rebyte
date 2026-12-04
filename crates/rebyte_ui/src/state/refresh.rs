//! Background snapshot computation, live-work and [`LiveViewCache`] projection,
//! tree/header caches, and zero-allocation search hits from [`UiIndex`].

use std::collections::HashMap;
use std::path::PathBuf;

use iced::Task;
use rebyte_core::project;
use rebyte_core::ui_data::snapshot::progress_snapshot;
use rebyte_core::ui_data::sync::checkout_paths;
use rebyte_core::ui_data::{BandAreaRow, ClassInfo, LiveStatus, RecentCall, UiIndex, hex_contains};

use super::live_work;
use super::model::{Data, Hit, LiveViewCache, Message, State};

const HIT_CAP: usize = 40;

/// Builds the dashboard [`Data`] snapshot and recent-call feed on a background blocking thread.
pub(crate) fn compute_data(
    repo: PathBuf,
    worktree: Option<String>,
    index: UiIndex,
    live_status: LiveStatus,
    size_band: usize,
) -> (Data, Vec<RecentCall>) {
    let project_cfg = project::load_for_or_default(&repo);
    let bands = &project_cfg.size_bands.bands;
    let layout = checkout_paths::resolve_for_worktree(&repo, worktree.as_deref());
    let snapshot = progress_snapshot::collect_with_live(&index, &layout, Some(&live_status));
    let size_band_areas = bands
        .get(size_band.min(bands.len().saturating_sub(1)))
        .map(|phase| progress_snapshot::band_area_rows(&index.units, &layout, phase))
        .unwrap_or_default();
    let recent = index.recent_calls(14);
    let areas = index.units.areas_overview();
    let costs = index.area_costs();
    (
        Data {
            snapshot,
            areas,
            costs,
            size_band_areas,
        },
        recent,
    )
}

/// Spawns [`compute_data`] off the UI thread with a monotonic generation tag.
pub(crate) fn spawn_refresh_data(state: &mut State) -> Task<Message> {
    let Some(index) = state.index.clone() else {
        return Task::none();
    };
    state.refresh_gen = state.refresh_gen.wrapping_add(1);
    let generation = state.refresh_gen;
    let repo = state.repo.clone();
    let worktree = state.worktree.clone();
    let live_status = state.live_status.clone();
    let size_band = state.size_band;
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                compute_data(repo, worktree, index, live_status, size_band)
            })
            .await
        },
        move |res| match res {
            Ok((data, recent)) => Message::DataReady(generation, Box::new(data), recent),
            Err(err) => Message::SyncError(format!("background refresh failed: {err}")),
        },
    )
}

/// Applies a completed background snapshot if its generation is current; returns `false` if stale.
pub(crate) fn apply_data_ready(
    state: &mut State,
    generation: u64,
    mut data: Data,
    recent: Vec<RecentCall>,
) -> bool {
    if generation < state.refresh_gen {
        return false;
    }
    if let Some(index) = state.index.as_ref() {
        let layout = checkout_paths::resolve_for_worktree(&state.repo, state.worktree.as_deref());
        progress_snapshot::apply_live(&mut data.snapshot, index, &layout, &state.live_status);
    }
    state.live_work = live_work::build(
        &data.snapshot.active,
        &data.snapshot.compile,
        &data.snapshot.emu,
        state.now,
    );
    let areas = state.live_work.areas();
    state.hues.assign(&areas);
    state.data = Some(data);
    state.recent = recent;
    rebuild_live_cache(state);
    resort_open_tree_classes(state);
    if !state.filter.is_empty() {
        refresh_hits(state);
    }
    true
}

/// Applies live daemon `StatusEvent` payloads purely in memory without touching disk.
pub(crate) fn refresh_live_work(state: &mut State) {
    let (Some(index), Some(data)) = (state.index.as_ref(), state.data.as_mut()) else {
        return;
    };
    let layout = checkout_paths::resolve_for_worktree(&state.repo, state.worktree.as_deref());
    progress_snapshot::apply_live(&mut data.snapshot, index, &layout, &state.live_status);
    state.live_work = live_work::build(
        &data.snapshot.active,
        &data.snapshot.compile,
        &data.snapshot.emu,
        state.now,
    );
    let areas = state.live_work.areas();
    state.hues.assign(&areas);
    rebuild_live_cache(state);
    resort_open_tree_classes(state);
}

/// Pre-computes all live maps and sorted index vectors so `view()` does zero sorting or map builds.
pub(crate) fn rebuild_live_cache(state: &mut State) {
    let mut cache = LiveViewCache::default();

    for (idx, agent) in state.live_work.agents.iter().enumerate() {
        if agent.stalled {
            cache.stalled_agents.push(idx);
            continue;
        }
        *cache.by_area.entry(agent.area.clone()).or_default() += 1;
        *cache
            .by_class
            .entry((agent.area.clone(), agent.stem.clone()))
            .or_default() += 1;
        if agent.addr != 0 {
            cache.by_addr.insert(agent.addr, idx);
        }
        cache.working_agents.push(idx);
        cache.lane_agents[agent.activity.lane().index()].push(idx);
    }

    // Areas busiest first, then area name ASC, then oldest stage first.
    let agents = &state.live_work.agents;
    cache.working_agents.sort_by(|&a_idx, &b_idx| {
        let a = &agents[a_idx];
        let b = &agents[b_idx];
        let a_count = cache.by_area.get(&a.area).copied().unwrap_or(0);
        let b_count = cache.by_area.get(&b.area).copied().unwrap_or(0);
        b_count
            .cmp(&a_count)
            .then_with(|| a.area.cmp(&b.area))
            .then_with(|| a.since_unix.cmp(&b.since_unix))
            .then_with(|| a.addr.cmp(&b.addr))
    });

    if let Some(data) = state.data.as_ref() {
        for (idx, area) in data.areas.iter().enumerate() {
            if cache.by_area.contains_key(&area.area) {
                cache.live_areas.push(idx);
            } else {
                cache.idle_areas.push(idx);
            }
        }
        cache.live_areas.sort_by(|&a_idx, &b_idx| {
            let a = &data.areas[a_idx];
            let b = &data.areas[b_idx];
            let a_live = cache.by_area.get(&a.area).copied().unwrap_or(0);
            let b_live = cache.by_area.get(&b.area).copied().unwrap_or(0);
            b_live.cmp(&a_live).then_with(|| a.area.cmp(&b.area))
        });

        cache.band_areas = sorted_band_areas(&data.size_band_areas, &cache.by_area);
    }

    state.live_cache = cache;
}

/// Re-sorts all cached `tree_classes` entries with live classes first, then canonical stem order.
pub(crate) fn resort_open_tree_classes(state: &mut State) {
    let by_class = &state.live_cache.by_class;
    for (area, classes) in &mut state.tree_classes {
        sort_classes_live_first(area, classes, by_class);
    }
}

fn sort_classes_live_first(
    area: &str,
    classes: &mut [ClassInfo],
    by_class: &HashMap<(String, String), usize>,
) {
    let live_stems: HashMap<&str, usize> = by_class
        .iter()
        .filter(|((a, _), _)| a == area)
        .map(|((_, stem), &count)| (stem.as_str(), count))
        .collect();
    if live_stems.is_empty() {
        classes.sort_by(|a, b| a.stem.cmp(&b.stem));
        return;
    }
    classes.sort_by(|a, b| {
        let a_live = live_stems.get(a.stem.as_str()).copied().unwrap_or(0);
        let b_live = live_stems.get(b.stem.as_str()).copied().unwrap_or(0);
        b_live.cmp(&a_live).then_with(|| a.stem.cmp(&b.stem))
    });
}

fn sorted_band_areas(rows: &[BandAreaRow], by_area: &HashMap<String, usize>) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..rows.len()).collect();
    indices.sort_by(|&a_idx, &b_idx| {
        let a = &rows[a_idx];
        let b = &rows[b_idx];
        let a_live = by_area.get(&a.area).copied().unwrap_or(0);
        let b_live = by_area.get(&b.area).copied().unwrap_or(0);
        b_live
            .cmp(&a_live)
            .then_with(|| b.done.cmp(&a.done))
            .then_with(|| a.area.cmp(&b.area))
    });
    indices
}

pub(crate) fn refresh_tree(state: &mut State) {
    for area in state.open_areas.clone() {
        load_classes(state, &area);
    }
    for (area, stem) in state.open_classes.clone() {
        load_fns(state, &area, &stem);
    }
    if let Some(area) = state.sel_area.clone() {
        load_classes(state, &area);
        refresh_headers(state, &area);
    }
    if let Some((area, stem)) = state.sel_class.clone() {
        load_fns(state, &area, &stem);
    }
    if !state.filter.is_empty() {
        refresh_hits(state);
    }
}

pub(crate) fn refresh_selection(state: &mut State) {
    refresh_tries(state);
}

pub(crate) fn load_classes(state: &mut State, area: &str) {
    let Some(index) = state.index.as_ref() else {
        return;
    };
    let mut classes = index.units.classes_in_area(area);
    sort_classes_live_first(area, &mut classes, &state.live_cache.by_class);
    state.tree_classes.insert(area.to_string(), classes);
}

pub(crate) fn load_fns(state: &mut State, area: &str, stem: &str) {
    let Some(index) = state.index.as_ref() else {
        return;
    };
    let fns = index.units.functions_in_class(area, stem);
    state
        .tree_fns
        .insert((area.to_string(), stem.to_string()), fns);
}

/// Updates cached header counts for `area` from `UnitIndex` with zero filesystem `stat` syscalls,
/// excluding `free_*` synthetic units from both numerator and denominator.
pub(crate) fn refresh_headers(state: &mut State, area: &str) {
    let Some(index) = state.index.as_ref() else {
        state.headers_have = 0;
        state.headers_total = 0;
        return;
    };
    state.headers_have = index.units.header_count_in_area(area);
    state.headers_total = state
        .tree_classes
        .get(area)
        .map(|classes| {
            classes
                .iter()
                .filter(|c| !c.stem.starts_with(rebyte_core::units::FREE))
                .count()
        })
        .unwrap_or_else(|| {
            index
                .units
                .classes_in_area(area)
                .iter()
                .filter(|c| !c.stem.starts_with(rebyte_core::units::FREE))
                .count()
        });
}

pub(crate) fn refresh_tries(state: &mut State) {
    if let (Some(index), Some(addr)) = (state.index.as_ref(), state.sel_fn) {
        state.tries = index.calls.calls_for(addr);
        state.try_stages = group_try_stages(&state.tries);
        state.fn_cost = index.calls.function_cost(addr);
    }
}

fn group_try_stages(
    tries: &[rebyte_core::ui_data::TryInfo],
) -> Vec<(rebyte_core::CallStage, Vec<String>)> {
    let mut grouped: std::collections::BTreeMap<rebyte_core::CallStage, Vec<String>> =
        std::collections::BTreeMap::new();
    for attempt in tries {
        grouped
            .entry(rebyte_core::CallStage::parse(&attempt.level))
            .or_default()
            .push(attempt.outcome.clone());
    }
    grouped.into_iter().collect()
}

pub(crate) fn refresh_size_band(state: &mut State) {
    let Some(index) = state.index.as_ref() else {
        return;
    };
    let Some(data) = state.data.as_mut() else {
        return;
    };
    let layout = checkout_paths::resolve_for_worktree(&state.repo, state.worktree.as_deref());
    let bands = &state.project.size_bands.bands;
    data.size_band_areas = bands
        .get(state.size_band.min(bands.len().saturating_sub(1)))
        .map(|phase| progress_snapshot::band_area_rows(&index.units, &layout, phase))
        .unwrap_or_default();
    state.live_cache.band_areas =
        sorted_band_areas(&data.size_band_areas, &state.live_cache.by_area);
}

pub(crate) fn refresh_size_band_fns(state: &mut State, area: &str) {
    let Some(index) = state.index.as_ref() else {
        return;
    };
    let bands = &state.project.size_bands.bands;
    let Some(phase) = bands.get(state.size_band.min(bands.len().saturating_sub(1))) else {
        return;
    };
    let rows = index
        .units
        .band_functions(area, phase.min_bytes as i64, phase.max_bytes as i64, 10);
    state.size_band_fns.insert(area.to_string(), rows);
}

pub(crate) fn refresh_hits(state: &mut State) {
    state.hits.clear();
    let (Some(index), Some(data)) = (state.index.as_ref(), state.data.as_ref()) else {
        return;
    };
    let needle = state.filter.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return;
    }
    let hex = needle.trim_start_matches("0x");
    let hexy = hex.len() >= 3 && hex.bytes().all(|b| b.is_ascii_hexdigit());
    let mut hits = Vec::new();
    for area in &data.areas {
        if hits.len() >= HIT_CAP {
            break;
        }
        if area.area.to_ascii_lowercase().contains(&needle) {
            hits.push(Hit::Area(area.area.clone()));
        }
    }
    for area in &data.areas {
        if hits.len() >= HIT_CAP {
            break;
        }
        for class in index.units.classes_in_area(&area.area) {
            if class.name.to_ascii_lowercase().contains(&needle)
                || class.stem.to_ascii_lowercase().contains(&needle)
            {
                hits.push(Hit::Class {
                    area: area.area.clone(),
                    stem: class.stem,
                    name: class.name,
                });
                if hits.len() >= HIT_CAP {
                    break;
                }
            }
        }
    }
    if hexy {
        for row in index.units.unit_rows() {
            if hits.len() >= HIT_CAP {
                break;
            }
            if hex_contains(row.address, hex) {
                hits.push(Hit::Function {
                    area: row.area.to_string(),
                    stem: row.stem.to_string(),
                    addr: row.address,
                    state: row.state,
                });
            }
        }
    }
    state.hits = hits;
}
