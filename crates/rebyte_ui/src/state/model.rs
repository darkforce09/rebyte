//! Dashboard state model, pre-computed live view cache, message types, and initial window boot.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use rebyte_core::db_access::unix_now;
use rebyte_core::ui_data::sync::checkout_paths;
use rebyte_core::ui_data::{
    AreaOverview, BandAreaRow, ClassInfo, FunctionInfo, LiveStatus, RecentCall, Snapshot,
    SyncReport, TryInfo, UiIndex,
};
use rebyte_core::{CallStage, FunctionState, ProjectConfig, project};

use super::live_work::{Lane, LiveWork};
use crate::theme::{AreaHues, Pal};

/// Active middle-column inspector tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Function,
    Agents,
    SizeBand,
    SizeBands,
}

/// One search result in the left-column filter panel.
#[derive(Clone, Debug)]
pub(crate) enum Hit {
    Area(String),
    Class {
        area: String,
        stem: String,
        name: String,
    },
    Function {
        area: String,
        stem: String,
        addr: u64,
        state: FunctionState,
    },
}

/// Snapshot and aggregated area/cost projections computed off the UI thread.
#[derive(Clone, Debug)]
pub(crate) struct Data {
    pub(crate) snapshot: Snapshot,
    pub(crate) areas: Vec<AreaOverview>,
    pub(crate) costs: HashMap<String, f64>,
    pub(crate) size_band_areas: Vec<BandAreaRow>,
}

/// Pre-computed maps and sorted index vectors rebuilt only when live work or snapshot
/// data changes so `view()` performs zero map building and zero sorting per frame.
#[derive(Clone, Debug, Default)]
pub(crate) struct LiveViewCache {
    pub(crate) by_area: HashMap<String, usize>,
    pub(crate) by_class: HashMap<(String, String), usize>,
    pub(crate) by_addr: HashMap<u64, usize>,
    pub(crate) live_areas: Vec<usize>,
    pub(crate) idle_areas: Vec<usize>,
    pub(crate) working_agents: Vec<usize>,
    pub(crate) stalled_agents: Vec<usize>,
    pub(crate) band_areas: Vec<usize>,
    pub(crate) lane_agents: [Vec<usize>; 3],
}

impl LiveViewCache {
    /// Returns indices into `state.live_work.agents` for working agents in `lane`.
    pub(crate) fn agents_in_lane(&self, lane: Lane) -> &[usize] {
        &self.lane_agents[lane.index()]
    }
}

/// Complete Iced application state for the native live reconstruction dashboard.
pub(crate) struct State {
    pub(crate) repo: PathBuf,
    pub(crate) worktree: Option<String>,
    pub(crate) project: Arc<ProjectConfig>,
    pub(crate) checkout: String,
    pub(crate) synced_at: i64,
    pub(crate) files: i64,
    pub(crate) sync_error: Option<String>,
    pub(crate) index: Option<UiIndex>,
    pub(crate) data: Option<Data>,
    pub(crate) refresh_gen: u64,
    pub(crate) live_status: LiveStatus,
    pub(crate) live_work: LiveWork,
    pub(crate) live_cache: LiveViewCache,
    pub(crate) recent: Vec<RecentCall>,
    pub(crate) now: i64,
    pub(crate) pulse: bool,
    pub(crate) dark: bool,
    pub(crate) forced_theme: bool,
    pub(crate) hues: AreaHues,
    pub(crate) cached_theme: iced::Theme,
    pub(crate) tab: Tab,
    pub(crate) first_sync: bool,
    pub(crate) filter: String,
    pub(crate) hits: Vec<Hit>,
    pub(crate) open_areas: HashSet<String>,
    pub(crate) open_classes: HashSet<(String, String)>,
    pub(crate) tree_classes: HashMap<String, Vec<ClassInfo>>,
    pub(crate) tree_fns: HashMap<(String, String), Vec<FunctionInfo>>,
    pub(crate) sel_area: Option<String>,
    pub(crate) sel_class: Option<(String, String)>,
    pub(crate) sel_fn: Option<u64>,
    pub(crate) headers_have: usize,
    pub(crate) headers_total: usize,
    pub(crate) tries: Vec<TryInfo>,
    pub(crate) try_stages: Vec<(CallStage, Vec<String>)>,
    pub(crate) fn_cost: f64,
    pub(crate) size_band: usize,
    pub(crate) size_band_open: HashSet<String>,
    pub(crate) size_band_fns: HashMap<String, (Vec<FunctionInfo>, i64, i64)>,
    pub(crate) done_open: bool,
    pub(crate) stalled_open: bool,
    pub(crate) size_band_show_all: bool,
    pub(crate) win_width: f32,
}

impl State {
    /// Resolves the sticky theme color for `area` in the active light or dark mode.
    pub(crate) fn area_hue(&self, area: &str) -> iced::Color {
        self.hues.color(self.dark, area)
    }
}

/// Iced update messages dispatched by subscriptions, background tasks, and user widgets.
#[derive(Debug, Clone)]
pub(crate) enum Message {
    SyncTick(SyncReport, UiIndex),
    DataReady(u64, Box<Data>, Vec<RecentCall>),
    LiveTick(LiveStatus),
    SyncError(String),
    Tick,
    ThemeMode(iced::theme::Mode),
    Tab(Tab),
    Filter(String),
    ToggleArea(String),
    RevealArea(String),
    ToggleClass(String, String),
    RevealClass(String, String),
    SelectFunction(String, String, u64),
    Reveal(String, String, u64),
    SelectSizeBand(usize),
    ToggleSizeBandArea(String),
    ToggleDone,
    ToggleStalled,
    ToggleSizeBandShowAll,
    Resized(f32),
}

/// Initializes dashboard state for `repo` (optional worktree filter) and requests system theme.
pub(crate) fn boot(repo: PathBuf, worktree: Option<String>) -> (State, Task<Message>) {
    let layout = checkout_paths::resolve_for_worktree(&repo, worktree.as_deref());
    let project = project::load_for_or_default(&repo);
    let size_band = project
        .size_bands
        .bands
        .iter()
        .position(|p| p.id == layout.checkout_name)
        .unwrap_or_else(|| usize::from(project.size_bands.bands.len() > 1));
    // `REBYTE_THEME=light|dark` pins the theme; otherwise it follows the system.
    let forced = rebyte_core::config::env().theme;
    let forced_theme = matches!(forced.as_deref(), Some("light" | "dark"));
    let dark = forced.as_deref() != Some("light");
    let cached_theme = Pal::for_dark(dark).theme();
    let state = State {
        repo,
        worktree,
        project,
        checkout: layout.checkout_name.clone(),
        synced_at: 0,
        files: 0,
        sync_error: None,
        index: None,
        data: None,
        refresh_gen: 0,
        live_status: LiveStatus::default(),
        live_work: LiveWork::default(),
        live_cache: LiveViewCache::default(),
        recent: Vec::new(),
        now: unix_now(),
        pulse: false,
        dark,
        forced_theme,
        hues: AreaHues::default(),
        cached_theme,
        tab: Tab::Function,
        first_sync: true,
        filter: String::new(),
        hits: Vec::new(),
        open_areas: HashSet::new(),
        open_classes: HashSet::new(),
        tree_classes: HashMap::new(),
        tree_fns: HashMap::new(),
        sel_area: None,
        sel_class: None,
        sel_fn: None,
        headers_have: 0,
        headers_total: 0,
        tries: Vec::new(),
        try_stages: Vec::new(),
        fn_cost: 0.0,
        size_band,
        size_band_open: HashSet::new(),
        size_band_fns: HashMap::new(),
        done_open: false,
        stalled_open: false,
        size_band_show_all: false,
        win_width: 1440.0,
    };
    let task = if forced_theme {
        Task::none()
    } else {
        iced::system::theme().map(Message::ThemeMode)
    };
    // The watch subscription delivers the first tick (with the initial index)
    // as soon as the opening sync finishes.
    (state, task)
}
