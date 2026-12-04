//! Iced subscriptions for live daemon updates, system theme changes, resize events, and tick timers.

use std::path::{Path, PathBuf};

use futures::stream::{self, Stream};
use iced::Subscription;
use rebyte_core::ui_data::{WatchUpdate, subscribe_watch};

use super::model::{Message, State};

/// Registers active subscriptions for daemon telemetry, theme changes, resize events, and 1s ticks.
pub(crate) fn subscription(state: &State) -> Subscription<Message> {
    let mut subs = vec![Subscription::run_with(
        (state.repo.clone(), state.worktree.clone()),
        |(repo, worktree)| subscribe_stream(repo, worktree.clone()),
    )];
    if !state.forced_theme {
        subs.push(iced::system::theme_changes().map(Message::ThemeMode));
    }
    subs.push(iced::window::resize_events().map(|(_, size)| Message::Resized(size.width)));
    if state.live_work.is_live() || state.live_work.stalled_count() > 0 {
        subs.push(iced::time::every(std::time::Duration::from_secs(1)).map(|_| Message::Tick));
    }
    Subscription::batch(subs)
}

enum SubEvent {
    Update(WatchUpdate),
    Error(String),
}

enum SubscribeState {
    Init {
        repo: PathBuf,
        worktree: Option<String>,
    },
    Running(tokio::sync::mpsc::UnboundedReceiver<SubEvent>),
}

fn subscribe_stream(repo: &Path, worktree: Option<String>) -> impl Stream<Item = Message> + use<> {
    let repo = repo.to_path_buf();
    stream::unfold(
        SubscribeState::Init { repo, worktree },
        |state| async move {
            match state {
                SubscribeState::Init { repo, worktree } => {
                    let (event_tx, mut event_rx) = tokio::sync::mpsc::unbounded_channel();
                    let (watch_tx, mut watch_rx) = tokio::sync::mpsc::unbounded_channel();
                    let forward_tx = event_tx.clone();
                    tokio::spawn(async move {
                        while let Some(update) = watch_rx.recv().await {
                            if forward_tx.send(SubEvent::Update(update)).is_err() {
                                break;
                            }
                        }
                    });
                    tokio::spawn(async move {
                        if let Err(err) = subscribe_watch(repo, worktree, watch_tx).await {
                            let _ = event_tx.send(SubEvent::Error(err.to_string()));
                        }
                    });
                    let event = event_rx.recv().await?;
                    Some((
                        sub_event_to_message(event),
                        SubscribeState::Running(event_rx),
                    ))
                }
                SubscribeState::Running(mut event_rx) => {
                    let event = event_rx.recv().await?;
                    Some((
                        sub_event_to_message(event),
                        SubscribeState::Running(event_rx),
                    ))
                }
            }
        },
    )
}

fn sub_event_to_message(event: SubEvent) -> Message {
    match event {
        SubEvent::Update(WatchUpdate::Index(report, index)) => Message::SyncTick(report, index),
        SubEvent::Update(WatchUpdate::Live(live)) => Message::LiveTick(live),
        SubEvent::Error(err) => Message::SyncError(err),
    }
}
