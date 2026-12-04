//! Left column: a filter field and the area -> class -> function tree. Areas with
//! work in flight float to the top under LIVE; every live class and function
//! carries its agent's hue and stage, so "what is being worked on" is visible
//! before anything is clicked.

use crate::panels::shared::format::fmt_int;
use crate::panels::shared::widgets::{MONO, SEMIBOLD, bar, dot, label, list_row, state_dot};
use crate::state::{Data, Hit, Message, State};
use crate::theme::{self, Pal};
use iced::widget::{Column, Space, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};
use rebyte_core::ui_data::{AreaOverview, ClassInfo};

const CLASS_CAP: usize = 400;

pub(crate) fn view<'a>(state: &'a State, data: &'a Data, p: Pal) -> Element<'a, Message> {
    let search = text_input("Filter areas, classes, 0x…", &state.filter)
        .on_input(Message::Filter)
        .padding([6, 10])
        .size(13)
        .style(theme::search(p));
    let body = if state.filter.trim().is_empty() {
        tree(state, data, p)
    } else {
        hits(state, p)
    };
    column![
        container(search).padding([12, 12]),
        scrollable(container(body).padding(iced::Padding {
            top: 0.0,
            right: 14.0,
            bottom: 12.0,
            left: 8.0
        }))
        .height(Length::Fill)
        .style(theme::scroll(p)),
    ]
    .into()
}

fn tree<'a>(state: &'a State, data: &'a Data, p: Pal) -> Element<'a, Message> {
    let mut col = Column::new().spacing(1);
    if !state.live_cache.live_areas.is_empty() {
        col = col.push(group_label(
            p,
            format!("LIVE · {} areas", state.live_cache.live_areas.len()),
        ));
        for &idx in &state.live_cache.live_areas {
            if let Some(area) = data.areas.get(idx) {
                col = push_area(col, state, area, p);
            }
        }
        col = col.push(Space::new().height(8));
    }
    col = col.push(group_label(p, format!("ALL AREAS · {}", data.areas.len())));
    for &idx in &state.live_cache.idle_areas {
        if let Some(area) = data.areas.get(idx) {
            col = push_area(col, state, area, p);
        }
    }
    col.into()
}

fn group_label<'a>(p: Pal, title: String) -> Element<'a, Message> {
    container(label(p, title)).padding([6, 8]).into()
}

fn disclosure<'a>(p: Pal, open: bool) -> Element<'a, Message> {
    text(if open { "▾" } else { "▸" })
        .size(11)
        .color(p.faint)
        .width(10)
        .into()
}

fn push_area<'a>(
    mut col: Column<'a, Message>,
    state: &'a State,
    area: &'a AreaOverview,
    p: Pal,
) -> Column<'a, Message> {
    let open = state.open_areas.contains(&area.area);
    let selected =
        state.sel_area.as_deref() == Some(area.area.as_str()) && state.sel_class.is_none();
    let hue = state.area_hue(&area.area);
    let live = state
        .live_cache
        .by_area
        .get(&area.area)
        .copied()
        .unwrap_or(0);
    let mut line = row![
        disclosure(p, open),
        dot(hue, 9.0),
        container(
            text(area.area.as_str())
                .size(13)
                .font(if live > 0 {
                    SEMIBOLD
                } else {
                    iced::Font::DEFAULT
                })
                .wrapping(text::Wrapping::None)
        )
        .width(Length::Fill)
        .clip(true),
    ]
    .spacing(7)
    .align_y(Alignment::Center);
    if live > 0 {
        line = line.push(live_badge(p, hue, live));
    }
    line = line
        .push(
            container(bar(
                p,
                &[(area.done as f64, p.ok), (area.review as f64, p.warn)],
                area.total as f64,
                5.0,
            ))
            .width(40),
        )
        .push(
            text(format!("{}/{}", fmt_int(area.done), fmt_int(area.total)))
                .size(10)
                .color(p.faint)
                .width(62)
                .align_x(Alignment::End),
        );
    col = col.push(list_row(
        p,
        line,
        selected,
        Message::ToggleArea(area.area.clone()),
    ));
    if !open {
        return col;
    }
    let Some(classes) = state.tree_classes.get(&area.area) else {
        return col;
    };
    for class in classes.iter().take(CLASS_CAP) {
        col = push_class(col, state, &area.area, class, p);
    }
    if classes.len() > CLASS_CAP {
        col = col.push(
            container(
                text(format!(
                    "{} more classes — type in the filter",
                    classes.len() - CLASS_CAP
                ))
                .size(11)
                .color(p.faint),
            )
            .padding(iced::Padding::ZERO.left(36.0).top(4.0)),
        );
    }
    col
}

fn live_badge<'a>(p: Pal, hue: iced::Color, n: usize) -> Element<'a, Message> {
    container(
        row![
            dot(hue, 6.0),
            text(n.to_string()).size(11).font(SEMIBOLD).color(hue)
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding([1, 6])
    .style(theme::fill(
        theme::with_alpha(hue, if p.dark { 0.22 } else { 0.13 }),
        99.0,
    ))
    .into()
}

fn push_class<'a>(
    mut col: Column<'a, Message>,
    state: &'a State,
    area: &'a str,
    class: &'a ClassInfo,
    p: Pal,
) -> Column<'a, Message> {
    let key = (area.to_string(), class.stem.clone());
    let open = state.open_classes.contains(&key);
    let selected = state.sel_class.as_ref() == Some(&key) && state.sel_fn.is_none();
    let live = state.live_cache.by_class.get(&key).copied().unwrap_or(0);
    let hue = state.area_hue(area);
    let mut line = row![
        Space::new().width(14),
        disclosure(p, open),
        container(
            text(class.name.as_str())
                .size(12)
                .font(if live > 0 {
                    SEMIBOLD
                } else {
                    iced::Font::DEFAULT
                })
                .wrapping(text::Wrapping::None)
        )
        .width(Length::Fill)
        .clip(true),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if live > 0 {
        line = line.push(dot(hue, 7.0));
    }
    let tone = if class.done >= class.total && class.total > 0 {
        p.ok
    } else {
        p.faint
    };
    line = line.push(
        text(format!("{}/{}", class.done, class.total))
            .size(10)
            .color(tone)
            .width(48)
            .align_x(Alignment::End),
    );
    col = col.push(list_row(
        p,
        line,
        selected,
        Message::ToggleClass(area.to_string(), class.stem.clone()),
    ));
    if !open {
        return col;
    }
    if let Some(fns) = state.tree_fns.get(&key) {
        for fun in fns {
            let agent = state
                .live_cache
                .by_addr
                .get(&fun.address)
                .and_then(|&idx| state.live_work.agents.get(idx))
                .filter(|a| !a.stalled);
            let mut line = row![
                Space::new().width(32),
                state_dot(p, fun.state, 8.0),
                text(format!("{:#x}", fun.address)).size(12).font(MONO),
                Space::new().width(Length::Fill),
            ]
            .spacing(7)
            .align_y(Alignment::Center);
            if let Some(agent) = agent {
                line = line.push(
                    text(format!(
                        "{} {}",
                        agent.activity.lane().icon(),
                        agent.activity.label()
                    ))
                    .size(10)
                    .font(SEMIBOLD)
                    .color(hue),
                );
            }
            line = line.push(
                text(format!("{} B", fun.bytes))
                    .size(10)
                    .color(p.faint)
                    .width(40)
                    .align_x(Alignment::End),
            );
            col = col.push(list_row(
                p,
                line,
                state.sel_fn == Some(fun.address),
                Message::SelectFunction(area.to_string(), class.stem.clone(), fun.address),
            ));
        }
    }
    col
}

fn hits<'a>(state: &'a State, p: Pal) -> Element<'a, Message> {
    if state.hits.is_empty() {
        return container(text("No matches").size(12).color(p.faint))
            .padding([12, 8])
            .into();
    }
    let mut col = Column::new().spacing(1);
    let mut last_kind = "";
    for hit in &state.hits {
        let kind = match hit {
            Hit::Area(_) => "AREAS",
            Hit::Class { .. } => "CLASSES",
            Hit::Function { .. } => "FUNCTIONS",
        };
        if kind != last_kind {
            col = col.push(group_label(p, kind.to_string()));
            last_kind = kind;
        }
        let (content, msg): (Element<'a, Message>, Message) = match hit {
            Hit::Area(area) => (
                row![dot(state.area_hue(area), 9.0), text(area.as_str()).size(13)]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into(),
                Message::RevealArea(area.clone()),
            ),
            Hit::Class { area, stem, name } => (
                row![
                    dot(state.area_hue(area), 7.0),
                    text(name.as_str()).size(12),
                    Space::new().width(Length::Fill),
                    text(area.as_str()).size(10).color(p.faint),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
                Message::RevealClass(area.clone(), stem.clone()),
            ),
            Hit::Function {
                area,
                stem,
                addr,
                state: st,
            } => (
                row![
                    state_dot(p, *st, 8.0),
                    text(format!("{addr:#x}")).size(12).font(MONO),
                    Space::new().width(Length::Fill),
                    container(
                        text(format!("{area} · {stem}"))
                            .size(10)
                            .color(p.faint)
                            .wrapping(text::Wrapping::None)
                    )
                    .max_width(150)
                    .clip(true),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
                Message::Reveal(area.clone(), stem.clone(), *addr),
            ),
        };
        col = col.push(list_row(p, content, false, msg));
    }
    col.into()
}
