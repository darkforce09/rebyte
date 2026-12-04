//! Dashboard layout: one window, no page scroll. Title bar and overview strip
//! on top; below, three columns for the tree, inspector, and live work lanes.

mod inspector;
mod layout;
pub(crate) mod shared;

use crate::panels::shared::format::{clock, fmt_int};
use crate::panels::shared::widgets::{BOLD, hline, pill, vline};
use crate::state::{Data, Message, State};
use crate::theme::{self, Pal};
use iced::widget::{Space, column, container, row, text, tooltip};
use iced::{Alignment, Element, Length};

pub(crate) const TREE_W: f32 = 300.0;
pub(crate) const WORK_LANES_W: f32 = 350.0;

pub(crate) fn view(state: &State) -> Element<'_, Message> {
    let p = Pal::for_dark(state.dark);
    let Some(data) = &state.data else {
        let mut loading = column![
            text("Reconstruction").size(20).font(BOLD),
            text("Reading the recipe and the call log…")
                .size(13)
                .color(p.sub),
        ]
        .spacing(6)
        .align_x(Alignment::Center);
        if let Some(err) = &state.sync_error {
            loading = loading.push(
                container(text(err.as_str()).size(12).color(p.warn))
                    .padding([8, 12])
                    .max_width(560)
                    .style(theme::tint_card(p, p.warn)),
            );
        }
        return container(loading)
            .center(Length::Fill)
            .style(theme::window(p))
            .into();
    };
    let body = row![
        container(layout::tree::view(state, data, p))
            .width(TREE_W)
            .height(Length::Fill)
            .style(theme::side_panel(p)),
        vline(p),
        container(inspector::view(state, data, p))
            .width(Length::Fill)
            .height(Length::Fill),
        vline(p),
        container(layout::work_lanes::view(state, p))
            .width(WORK_LANES_W)
            .height(Length::Fill)
            .style(theme::side_panel(p)),
    ]
    .height(Length::Fill);
    container(column![
        titlebar(state, data, p),
        hline(p),
        layout::overview::view(state, data, p),
        hline(p),
        body,
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::window(p))
    .into()
}

fn titlebar<'a>(state: &'a State, data: &'a Data, p: Pal) -> Element<'a, Message> {
    let stopped = !data.snapshot.stopped.is_empty();
    let working = state.live_work.working_count();
    let status: Element<'a, Message> = if stopped {
        tooltip(
            pill("■  STOPPED", p.bad, theme::with_alpha(p.bad, 0.14)),
            container(text(data.snapshot.stopped.as_str()).size(12))
                .padding(8)
                .style(theme::card(p)),
            tooltip::Position::Bottom,
        )
        .into()
    } else if state.live_work.is_live() {
        pill(
            format!("●  RUNNING · {working}"),
            p.ok,
            theme::with_alpha(p.ok, 0.14),
        )
    } else {
        pill("○  IDLE", p.sub, theme::with_alpha(p.sub, 0.14))
    };
    let mut bar_row = row![
        text("Reconstruction").size(15).font(BOLD),
        pill(
            format!("tree: {}", data.snapshot.checkout),
            p.sub,
            theme::with_alpha(p.sub, 0.12)
        ),
        Space::new().width(Length::Fill),
        text(format!(
            "synced {} · {} unit files",
            clock(state.synced_at),
            fmt_int(state.files)
        ))
        .size(11)
        .color(p.faint),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    if let Some(err) = &state.sync_error {
        bar_row = bar_row.push(tooltip(
            pill("▲  SYNC WARN", p.warn, theme::with_alpha(p.warn, 0.14)),
            container(text(err.as_str()).size(12).color(p.ink))
                .padding(8)
                .max_width(480)
                .style(theme::card(p)),
            tooltip::Position::Bottom,
        ));
    }
    bar_row = bar_row.push(status);
    container(bar_row)
        .padding([10, 16])
        .width(Length::Fill)
        .style(theme::bar_strip(p))
        .into()
}
