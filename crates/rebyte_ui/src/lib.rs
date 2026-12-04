#![forbid(unsafe_code)]
//! Native Iced live progress dashboard for the a3-cpp reconstruction.
//! Connects to the headless daemon subscription for live scheduler, compile,
//! and emulation events and reads the unit index read-only for drill-down
//! views. Closing the window drops the subscription cleanly without stopping
//! any job.

mod panels;
mod state;
mod theme;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use iced::Size;

use state::State;

/// Launches the native Iced live progress dashboard window for `repo` (optional worktree filter).
pub fn run(repo: PathBuf, worktree: Option<String>) -> Result<(), rebyte_core::Error> {
    iced::application(
        move || state::boot(repo.clone(), worktree.clone()),
        state::update,
        panels::view,
    )
    .title(|state: &State| {
        let name = if state.project.project.name.is_empty() {
            "rebyte"
        } else {
            state.project.project.name.as_str()
        };
        format!("Reconstruction — {name} ({})", state.checkout)
    })
    .theme(|state: &State| state.cached_theme.clone())
    .subscription(state::subscription)
    .window(iced::window::Settings {
        size: Size::new(1440.0, 900.0),
        min_size: Some(Size::new(1180.0, 720.0)),
        ..Default::default()
    })
    .run()
    .map_err(|error| rebyte_core::Error::Message(format!("dashboard window error: {error}")))
}
