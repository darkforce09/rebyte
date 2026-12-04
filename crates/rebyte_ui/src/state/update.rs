//! State transitions in response to UI interactions, background snapshot delivery, and subscriptions.

use iced::Task;
use rebyte_core::db_access::unix_now;

use super::model::{Message, State, Tab};
use super::refresh::{
    apply_data_ready, load_classes, load_fns, rebuild_live_cache, refresh_headers, refresh_hits,
    refresh_live_work, refresh_selection, refresh_size_band, refresh_size_band_fns, refresh_tree,
    refresh_tries, resort_open_tree_classes, spawn_refresh_data,
};
use crate::theme::Pal;

/// Applies one dashboard [`Message`] to [`State`] and returns any follow-up async [`Task`].
pub(crate) fn update(state: &mut State, message: Message) -> Task<Message> {
    match message {
        Message::SyncTick(report, index) => {
            state.sync_error = None;
            state.synced_at = report.at_unix;
            state.files = report.total_unit_files as i64;
            state.index = Some(index);
            state.now = unix_now();
            refresh_tree(state);
            refresh_selection(state);
            for area in state.size_band_open.clone() {
                refresh_size_band_fns(state, &area);
            }
            return spawn_refresh_data(state);
        }
        Message::DataReady(generation, data, recent) => {
            if apply_data_ready(state, generation, *data, recent) && state.first_sync {
                state.first_sync = false;
                if state.live_work.working_count() > 0 {
                    state.tab = Tab::Agents;
                }
            }
        }
        Message::LiveTick(live_status) => {
            state.sync_error = None;
            state.live_status = live_status;
            state.now = unix_now();
            refresh_live_work(state);
        }
        Message::SyncError(err) => {
            state.sync_error = Some(err);
        }
        Message::Tick => {
            state.now = unix_now();
            state.pulse = !state.pulse;
            if state.live_work.update_stalled(state.now) {
                rebuild_live_cache(state);
                resort_open_tree_classes(state);
            }
        }
        Message::ThemeMode(mode) => {
            if !state.forced_theme {
                state.dark = !matches!(mode, iced::theme::Mode::Light);
                state.cached_theme = Pal::for_dark(state.dark).theme();
            }
        }
        Message::Tab(tab) => state.tab = tab,
        Message::Filter(text) => {
            state.filter = text;
            refresh_hits(state);
        }
        Message::ToggleArea(area) => {
            if state.open_areas.remove(&area) {
                if state.sel_area.as_deref() == Some(area.as_str()) && state.sel_fn.is_none() {
                    state.sel_class = None;
                }
            } else {
                state.open_areas.insert(area.clone());
                load_classes(state, &area);
            }
            select_area(state, area);
            state.tab = Tab::Function;
        }
        Message::RevealArea(area) => {
            state.open_areas.insert(area.clone());
            load_classes(state, &area);
            select_area(state, area);
            state.tab = Tab::Function;
        }
        Message::ToggleClass(area, stem) => {
            if !state.tree_classes.contains_key(&area) {
                load_classes(state, &area);
            }
            let key = (area.clone(), stem.clone());
            if !state.open_classes.remove(&key) {
                state.open_classes.insert(key.clone());
                load_fns(state, &area, &stem);
            } else if !state.tree_fns.contains_key(&key) {
                load_fns(state, &area, &stem);
            }
            select_area(state, area);
            state.sel_class = Some(key);
            state.sel_fn = None;
            state.tries.clear();
            state.try_stages.clear();
            state.tab = Tab::Function;
        }
        Message::RevealClass(area, stem) => {
            reveal_class(state, area, stem);
        }
        Message::SelectFunction(area, stem, addr) => {
            select_function(state, area, stem, addr, false);
        }
        Message::Reveal(area, stem, 0) => {
            // The class-header ladder: open and select the class itself.
            reveal_class(state, area, stem);
        }
        Message::Reveal(area, stem, addr) => {
            select_function(state, area, stem, addr, true);
        }
        Message::SelectSizeBand(band) => {
            let max_idx = state.project.size_bands.bands.len().saturating_sub(1);
            state.size_band = band.min(max_idx);
            state.size_band_open.clear();
            state.size_band_fns.clear();
            state.tab = Tab::SizeBand;
            refresh_size_band(state);
        }
        Message::ToggleSizeBandArea(area) => {
            if !state.size_band_open.remove(&area) {
                state.size_band_open.insert(area.clone());
                refresh_size_band_fns(state, &area);
            }
        }
        Message::ToggleDone => state.done_open = !state.done_open,
        Message::ToggleStalled => state.stalled_open = !state.stalled_open,
        Message::ToggleSizeBandShowAll => state.size_band_show_all = !state.size_band_show_all,
        Message::Resized(width) => state.win_width = width,
    }
    Task::none()
}

fn select_area(state: &mut State, area: String) {
    if state.sel_area.as_deref() != Some(area.as_str()) {
        state.sel_class = None;
        state.sel_fn = None;
        state.tries.clear();
        state.try_stages.clear();
    }
    refresh_headers(state, &area);
    state.sel_area = Some(area);
}

fn reveal_class(state: &mut State, area: String, stem: String) {
    state.open_areas.insert(area.clone());
    state.open_classes.insert((area.clone(), stem.clone()));
    load_classes(state, &area);
    load_fns(state, &area, &stem);
    select_area(state, area.clone());
    state.sel_class = Some((area, stem));
    state.sel_fn = None;
    state.tries.clear();
    state.try_stages.clear();
    state.tab = Tab::Function;
}

fn select_function(state: &mut State, area: String, stem: String, addr: u64, reveal: bool) {
    if reveal {
        state.open_areas.insert(area.clone());
        state.open_classes.insert((area.clone(), stem.clone()));
    }
    load_classes(state, &area);
    load_fns(state, &area, &stem);
    select_area(state, area.clone());
    state.sel_class = Some((area, stem));
    state.sel_fn = Some(addr);
    refresh_tries(state);
    state.tab = Tab::Function;
}
