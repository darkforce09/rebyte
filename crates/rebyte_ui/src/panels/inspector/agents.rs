//! Agents inspector tab: active and quiet worker cards grouped by area hue, plus recently finished units.

use super::DONE_CAP;
use crate::panels::shared::format::{elapsed, fmt_int};
use crate::panels::shared::widgets::{
    MONO, SEMIBOLD, dot, empty, list_row, plain_card, progress, state_dot, stripe,
};
use crate::panels::{TREE_W, WORK_LANES_W};
use crate::state::{Activity, Agent, Data, Message, State};
use crate::theme::{self, Pal};
use iced::widget::{Column, Row, Space, button, column, container, row, text};
use iced::{Alignment, Element, Length};

pub(super) fn agents_tab<'a>(state: &'a State, data: &'a Data, p: Pal) -> Element<'a, Message> {
    let mut col = Column::new().spacing(14);
    let working = &state.live_cache.working_agents;
    if working.is_empty() {
        col = col.push(empty(
            p,
            "No agents working",
            "Agents appear here as soon as a run writes to the work dir.",
        ));
    } else {
        col = col.push(card_grid(state, working, p, false));
    }
    let quiet = &state.live_cache.stalled_agents;
    if !quiet.is_empty() {
        col = col.push(disclosure_row(
            p,
            state.stalled_open,
            format!("{} quiet", quiet.len()),
            "open units with no write, compile or emulator tick for 5+ minutes",
            Message::ToggleStalled,
        ));
        if state.stalled_open {
            col = col.push(card_grid(state, quiet, p, true));
        }
    }
    let done = &data.snapshot.done;
    if !done.is_empty() {
        col = col.push(disclosure_row(
            p,
            state.done_open,
            format!("{} finished", fmt_int(done.len() as i64)),
            "in the last 30 minutes",
            Message::ToggleDone,
        ));
        if state.done_open {
            let mut list = Column::new().spacing(1);
            for unit in done.iter().take(DONE_CAP) {
                list = list.push(list_row(
                    p,
                    row![
                        state_dot(p, unit.state, 8.0),
                        dot(state.area_hue(&unit.area), 7.0),
                        container(
                            text(format!("{} · {}", unit.area, unit.stem))
                                .size(12)
                                .wrapping(text::Wrapping::None)
                        )
                        .width(Length::Fill)
                        .clip(true),
                        text(format!("{:#x}", unit.addr))
                            .size(12)
                            .font(MONO)
                            .color(p.sub),
                        text(unit.state.as_str())
                            .size(12)
                            .color(p.state(unit.state))
                            .width(80),
                        text(format!("{} tries", unit.tries))
                            .size(11)
                            .color(p.faint)
                            .width(50),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    false,
                    Message::Reveal(unit.area.clone(), unit.stem.clone(), unit.addr),
                ));
            }
            if done.len() > DONE_CAP {
                list = list.push(
                    container(
                        text(format!("{} more", fmt_int((done.len() - DONE_CAP) as i64)))
                            .size(11)
                            .color(p.faint),
                    )
                    .padding([6, 8]),
                );
            }
            col = col.push(plain_card(p, list));
        }
    }
    col.into()
}

fn disclosure_row<'a>(
    p: Pal,
    open: bool,
    title: String,
    note: &'static str,
    msg: Message,
) -> Element<'a, Message> {
    list_row(
        p,
        row![
            text(if open { "▾" } else { "▸" })
                .size(11)
                .color(p.faint)
                .width(12),
            text(title).size(13).font(SEMIBOLD).color(p.sub),
            text(note).size(12).color(p.faint),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        false,
        msg,
    )
}

/// Cards per row from the inspector's width (window minus the two side columns).
fn agent_columns(state: &State) -> usize {
    let inner = state.win_width - TREE_W - WORK_LANES_W - 40.0;
    ((inner / 230.0).floor() as usize).clamp(1, 6)
}

fn card_grid<'a>(state: &'a State, indices: &[usize], p: Pal, dim: bool) -> Element<'a, Message> {
    let columns = agent_columns(state);
    let mut rows = Column::new().spacing(10);
    for chunk in indices.chunks(columns) {
        let mut line = Row::new().spacing(10);
        let mut pushed = 0usize;
        for &idx in chunk {
            if let Some(agent) = state.live_work.agents.get(idx) {
                line = line.push(agent_card(state, agent, p, dim));
                pushed += 1;
            }
        }
        for _ in pushed..columns {
            line = line.push(Space::new().width(Length::FillPortion(1)));
        }
        rows = rows.push(line);
    }
    rows.into()
}

fn agent_card<'a>(state: &'a State, agent: &'a Agent, p: Pal, dim: bool) -> Element<'a, Message> {
    let hue = if dim {
        p.faint
    } else {
        state.area_hue(&agent.area)
    };
    let selected = !agent.is_header() && state.sel_fn == Some(agent.addr);
    let stage = match &agent.activity {
        Activity::Emulating { run, of } => format!(
            "{} {}/{}",
            agent.activity.lane().icon(),
            fmt_int(*run as i64),
            fmt_int(*of as i64)
        ),
        other => format!("{} {}", other.lane().icon(), other.label()),
    };
    let body = column![
        row![
            text(agent.area.as_str()).size(10).font(SEMIBOLD).color(hue),
            Space::new().width(Length::Fill),
            text(elapsed(state.now - agent.since_unix))
                .size(11)
                .font(MONO)
                .color(p.sub),
        ]
        .align_y(Alignment::Center),
        container(
            text(agent.stem.as_str())
                .size(13)
                .font(SEMIBOLD)
                .color(if dim { p.sub } else { p.ink })
                .wrapping(text::Wrapping::None)
        )
        .width(Length::Fill)
        .clip(true),
        text(format!("{} · try {}", agent.target(), agent.try_no))
            .size(11)
            .font(MONO)
            .color(p.sub),
        text(stage).size(12).color(if dim { p.faint } else { hue }),
        progress(p, agent.activity.progress(), hue, 4.0),
    ]
    .spacing(3);
    button(
        row![stripe(hue, 82), body]
            .spacing(10)
            .align_y(Alignment::Center),
    )
    .padding([10, 12])
    .width(Length::FillPortion(1))
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(p.card.into()),
            text_color: p.ink,
            border: iced::Border {
                color: if selected {
                    p.accent
                } else if hovered {
                    theme::with_alpha(hue, 0.6)
                } else {
                    p.hair
                },
                width: if selected { 2.0 } else { 1.0 },
                radius: 10.0.into(),
            },
            shadow: iced::Shadow::default(),
            snap: true,
        }
    })
    .on_press(Message::Reveal(
        agent.area.clone(),
        agent.stem.clone(),
        agent.addr,
    ))
    .into()
}
