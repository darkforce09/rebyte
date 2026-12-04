//! Right column: live work lanes (Model, Compiler, Emulator) showing every
//! active unit in its current stage with elapsed time, followed by recently
//! finished verdicts. Every row links back into the tree and inspector.

use crate::panels::shared::format::{elapsed, fmt_int, short_model};
use crate::panels::shared::widgets::{
    BOLD, MONO, SEMIBOLD, card, dot, hline, label, list_row, pill, progress, stripe,
};
use crate::state::{Activity, Agent, Lane, Message, State, Tab};
use crate::theme::{self, Pal};
use iced::widget::{Column, Space, column, container, row, scrollable, text};
use iced::{Alignment, Color, Element, Length};

const LANE_CAP: usize = 12;
/// The model lane is the crowded one; it stays short so the compiler and
/// emulator lanes are always in view.
const MODEL_CAP: usize = 8;

pub(crate) fn view<'a>(state: &'a State, p: Pal) -> Element<'a, Message> {
    let working = state.live_work.working_count();
    let head = row![
        text("Live").size(14).font(BOLD),
        Space::new().width(Length::Fill),
        text(if working > 0 {
            format!(
                "{working} {}",
                if working == 1 { "agent" } else { "agents" }
            )
        } else {
            "nothing in flight".to_string()
        })
        .size(11)
        .color(p.sub),
    ]
    .align_y(Alignment::Center);
    let mut col = column![
        lane(state, Lane::Model, p),
        lane(state, Lane::Compiler, p),
        lane(state, Lane::Emulator, p),
    ]
    .spacing(10);
    let stalled = state.live_cache.stalled_agents.len();
    if stalled > 0 {
        col = col.push(list_row(
            p,
            row![
                dot(p.warn, 8.0),
                text(format!("{stalled} quiet"))
                    .size(12)
                    .font(SEMIBOLD)
                    .color(p.warn),
                text("open, no activity for 5+ min").size(11).color(p.faint),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            false,
            Message::Tab(Tab::Agents),
        ));
    }
    col = col.push(finished(state, p));
    column![
        container(head).padding([12, 14]),
        scrollable(container(col).padding(iced::Padding {
            top: 0.0,
            right: 14.0,
            bottom: 12.0,
            left: 12.0
        }))
        .height(Length::Fill)
        .style(theme::scroll(p)),
    ]
    .into()
}

fn lane<'a>(state: &'a State, lane: Lane, p: Pal) -> Element<'a, Message> {
    let agent_indices = state.live_cache.agents_in_lane(lane);
    let loose = match lane {
        Lane::Compiler => state.live_work.loose_compiles.len(),
        Lane::Emulator => state.live_work.loose_emu.len(),
        Lane::Model => 0,
    };
    let count = agent_indices.len() + loose;
    let head = row![
        text(lane.icon())
            .size(13)
            .color(if count > 0 { p.accent } else { p.faint }),
        text(lane.title()).size(12).font(SEMIBOLD),
        Space::new().width(Length::Fill),
        if count > 0 {
            pill(count.to_string(), p.accent, p.accent_soft)
        } else {
            text("idle").size(11).color(p.faint).into()
        },
    ]
    .spacing(7)
    .align_y(Alignment::Center);
    if count == 0 {
        return container(head)
            .padding([8, 12])
            .width(Length::Fill)
            .style(theme::card(p))
            .into();
    }
    let mut rows = Column::new().spacing(if lane == Lane::Model { 0 } else { 2 });
    let cap = if lane == Lane::Model {
        MODEL_CAP
    } else {
        LANE_CAP
    };
    for &idx in agent_indices.iter().take(cap) {
        let Some(agent) = state.live_work.agents.get(idx) else {
            continue;
        };
        rows = rows.push(if lane == Lane::Model {
            compact_row(state, agent, p)
        } else {
            agent_row(state, agent, p)
        });
    }
    if agent_indices.len() > cap {
        rows = rows.push(list_row(
            p,
            text(format!("{} more — open Agents", agent_indices.len() - cap))
                .size(11)
                .color(p.accent),
            false,
            Message::Tab(Tab::Agents),
        ));
    }
    if lane == Lane::Compiler {
        for entry in &state.live_work.loose_compiles {
            rows = rows.push(match &entry.unit {
                Some(unit) => loose_row(
                    p,
                    unit.stem.clone(),
                    format!(
                        "{} · try {}{}",
                        if unit.address == 0 {
                            "class header".to_string()
                        } else {
                            format!("{:#x}", unit.address)
                        },
                        unit.try_no,
                        if entry.header_probe { " · header" } else { "" }
                    ),
                    state.area_hue(&unit.area),
                    state.now - entry.start_unix,
                    None,
                    Some(Message::Reveal(
                        unit.area.clone(),
                        unit.stem.clone(),
                        unit.address,
                    )),
                ),
                None => loose_row(
                    p,
                    entry.name.clone(),
                    "repository source".to_string(),
                    p.faint,
                    state.now - entry.start_unix,
                    None,
                    None,
                ),
            });
        }
    }
    if lane == Lane::Emulator {
        for entry in &state.live_work.loose_emu {
            rows = rows.push(loose_row(
                p,
                format!("{:#x}", entry.address),
                format!(
                    "run {} of {}",
                    fmt_int(entry.run as i64),
                    fmt_int(entry.of as i64)
                ),
                p.faint,
                if entry.start_unix > 0 {
                    state.now - entry.start_unix
                } else {
                    -1
                },
                Some(entry.run as f32 / entry.of.max(1) as f32),
                None,
            ));
        }
    }
    container(column![
        container(head).padding([8, 12]),
        hline(p),
        container(rows).padding([4, 4]),
    ])
    .width(Length::Fill)
    .style(theme::card(p))
    .into()
}

/// One line per agent: hue, class, target, elapsed.
fn compact_row<'a>(state: &'a State, agent: &'a Agent, p: Pal) -> Element<'a, Message> {
    let hue = state.area_hue(&agent.area);
    list_row(
        p,
        row![
            stripe(hue, 16),
            container(
                text(agent.stem.as_str())
                    .size(12)
                    .font(SEMIBOLD)
                    .wrapping(text::Wrapping::None)
            )
            .width(Length::Fill)
            .clip(true),
            text(if agent.is_header() {
                "header".to_string()
            } else {
                format!("{:x}", agent.addr)
            })
            .size(10)
            .font(MONO)
            .color(p.faint),
            text(if matches!(agent.activity, Activity::CallingModel) {
                String::new()
            } else {
                agent.activity.label().to_lowercase()
            })
            .size(10)
            .color(p.faint),
            text(elapsed(state.now - agent.since_unix))
                .size(11)
                .font(MONO)
                .color(p.sub)
                .width(62)
                .align_x(Alignment::End),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        agent.addr != 0 && state.sel_fn == Some(agent.addr),
        Message::Reveal(agent.area.clone(), agent.stem.clone(), agent.addr),
    )
}

fn agent_row<'a>(state: &'a State, agent: &'a Agent, p: Pal) -> Element<'a, Message> {
    let hue = state.area_hue(&agent.area);
    let detail = match &agent.activity {
        Activity::Emulating { run, of } => {
            format!("run {} of {}", fmt_int(*run as i64), fmt_int(*of as i64))
        }
        Activity::Compiling { header: true } => format!("try {} · header", agent.try_no),
        other => format!("try {} · {}", agent.try_no, other.label().to_lowercase()),
    };
    let mut body = column![
        row![
            container(
                text(agent.stem.as_str())
                    .size(12)
                    .font(SEMIBOLD)
                    .wrapping(text::Wrapping::None)
            )
            .width(Length::Fill)
            .clip(true),
            text(elapsed(state.now - agent.since_unix))
                .size(11)
                .font(MONO)
                .color(p.sub),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![
            text(agent.target()).size(11).font(MONO).color(p.sub),
            text(detail).size(11).color(p.faint),
        ]
        .spacing(8),
    ]
    .spacing(2)
    .width(Length::Fill);
    if let Activity::Emulating { run, of } = &agent.activity {
        body = body.push(progress(p, *run as f32 / (*of).max(1) as f32, hue, 4.0));
    }
    let tall = matches!(agent.activity, Activity::Emulating { .. });
    list_row(
        p,
        row![stripe(hue, if tall { 42 } else { 32 }), body]
            .spacing(9)
            .align_y(Alignment::Center),
        agent.addr != 0 && state.sel_fn == Some(agent.addr),
        Message::Reveal(agent.area.clone(), agent.stem.clone(), agent.addr),
    )
}

/// Work whose unit is not in the live list: a unit that just finished, or a
/// repository build (`rebyte verify`). Hued and clickable when the unit is known.
fn loose_row<'a>(
    p: Pal,
    name: String,
    what: String,
    hue: Color,
    secs: i64,
    fraction: Option<f32>,
    reveal: Option<Message>,
) -> Element<'a, Message> {
    let mut body = column![
        row![
            container(
                text(name)
                    .size(12)
                    .font(SEMIBOLD)
                    .wrapping(text::Wrapping::None)
            )
            .width(Length::Fill)
            .clip(true),
            text(if secs >= 0 {
                elapsed(secs)
            } else {
                String::new()
            })
            .size(11)
            .font(MONO)
            .color(p.sub),
        ]
        .spacing(6),
        text(what).size(11).font(MONO).color(p.faint),
    ]
    .spacing(2)
    .width(Length::Fill);
    if let Some(f) = fraction {
        body = body.push(progress(p, f, hue, 4.0));
    }
    let line = row![stripe(hue, 32), body]
        .spacing(9)
        .align_y(Alignment::Center);
    match reveal {
        Some(msg) => list_row(p, line, false, msg),
        None => container(line).padding([4, 8]).into(),
    }
}

fn finished<'a>(state: &'a State, p: Pal) -> Element<'a, Message> {
    let mut rows = Column::new().spacing(1);
    if state.recent.is_empty() {
        rows = rows.push(container(text("No calls yet").size(11).color(p.faint)).padding([6, 8]));
    }
    for call in &state.recent {
        let addr = call.addr.unwrap_or(0);
        let style = p.outcome_style(&call.outcome);
        let color = style.color;
        let glyph = style.glyph;
        let hue: Color = call
            .area
            .as_deref()
            .map(|a| state.area_hue(a))
            .unwrap_or(p.faint);
        let try_text = call.try_no.map(|n| n.to_string()).unwrap_or_default();
        let line = row![
            text(glyph).size(12).font(BOLD).color(color).width(12),
            column![
                row![
                    text(if addr == 0 {
                        "class header".to_string()
                    } else {
                        format!("{addr:#x}")
                    })
                    .size(11)
                    .font(MONO),
                    Space::new().width(Length::Fill),
                    text(call.outcome.as_str())
                        .size(11)
                        .font(SEMIBOLD)
                        .color(color),
                ]
                .align_y(Alignment::Center),
                row![
                    dot(hue, 6.0),
                    container(
                        text(call.class.as_str())
                            .size(11)
                            .color(p.sub)
                            .wrapping(text::Wrapping::None)
                    )
                    .width(Length::Fill)
                    .clip(true),
                    text(format!(
                        "{}·{} {}",
                        call.level,
                        try_text,
                        short_model(&call.model)
                    ))
                    .size(10)
                    .color(p.faint),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            ]
            .spacing(1)
            .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        rows = rows.push(match (&call.area, &call.stem) {
            (Some(area), Some(stem)) => list_row(
                p,
                line,
                addr != 0 && state.sel_fn == Some(addr),
                Message::Reveal(area.clone(), stem.clone(), addr),
            ),
            _ => container(line).padding([4, 8]).into(),
        });
    }
    card(
        p,
        row![
            label(p, "JUST FINISHED"),
            Space::new().width(Length::Fill),
            text("newest first").size(10).color(p.faint)
        ]
        .align_y(Alignment::Center),
        rows,
    )
}
