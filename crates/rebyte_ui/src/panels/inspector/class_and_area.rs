//! Inspector detail views for a selected class or area.

use crate::panels::shared::format::{fmt_int, money};
use crate::panels::shared::widgets::{
    MONO, SEMIBOLD, bar, card, chip, dot, label, list_row, pill, plain_card, state_dot,
};
use crate::state::{Data, Message, State};
use crate::theme::{self, Pal};
use iced::widget::{Column, Space, column, container, row, text};
use iced::{Alignment, Element, Length};

const AREA_CLASS_CAP: usize = 400;

pub(super) fn class_view<'a>(
    state: &'a State,
    area: &'a str,
    stem: &'a str,
    p: Pal,
) -> Element<'a, Message> {
    let class = state
        .tree_classes
        .get(area)
        .and_then(|cs| cs.iter().find(|c| c.stem == stem));
    let fns = state.tree_fns.get(&(area.to_string(), stem.to_string()));
    let (total, done, review) = class
        .map(|c| (c.total, c.done, c.review))
        .unwrap_or((0, 0, 0));
    let hue = state.area_hue(area);
    let header = plain_card(
        p,
        column![
            row![
                text(class.map(|c| c.name.as_str()).unwrap_or(stem))
                    .size(20)
                    .font(SEMIBOLD),
                Space::new().width(Length::Fill),
                chip(p, hue, area),
            ]
            .align_y(Alignment::Center),
            row![
                text(format!(
                    "{done} accepted · {review} review · {} open",
                    (total - done - review).max(0)
                ))
                .size(12)
                .color(p.sub),
                Space::new().width(Length::Fill),
                text(format!("{total} functions")).size(12).color(p.faint),
            ],
            bar(
                p,
                &[(done as f64, p.ok), (review as f64, p.warn)],
                total as f64,
                8.0
            ),
        ]
        .spacing(8),
    );
    let mut list = Column::new().spacing(1);
    if let Some(fns) = fns {
        for fun in fns {
            let agent = state
                .live_cache
                .by_addr
                .get(&fun.address)
                .and_then(|&idx| state.live_work.agents.get(idx))
                .filter(|a| !a.stalled);
            let mut line = row![
                state_dot(p, fun.state, 9.0),
                text(format!("{:#x}", fun.address))
                    .size(12)
                    .font(MONO)
                    .width(120),
                text(format!("{} B", fun.bytes))
                    .size(12)
                    .color(p.sub)
                    .width(60),
                text(fun.state.as_str()).size(12).color(p.sub),
                Space::new().width(Length::Fill),
            ]
            .spacing(10)
            .align_y(Alignment::Center);
            if let Some(agent) = agent {
                line = line.push(
                    text(format!(
                        "{} {}",
                        agent.activity.lane().icon(),
                        agent.activity.label()
                    ))
                    .size(11)
                    .font(SEMIBOLD)
                    .color(hue),
                );
            }
            list = list.push(list_row(
                p,
                line,
                false,
                Message::SelectFunction(area.to_string(), stem.to_string(), fun.address),
            ));
        }
    }
    column![header, card(p, label(p, "FUNCTIONS"), list)]
        .spacing(12)
        .into()
}

pub(super) fn area_view<'a>(
    state: &'a State,
    data: &'a Data,
    area: &'a str,
    p: Pal,
) -> Element<'a, Message> {
    let overview = data.areas.iter().find(|a| a.area == area);
    let classes = state.tree_classes.get(area);
    let (total, done, review) = overview
        .map(|a| (a.total, a.done, a.review))
        .unwrap_or((0, 0, 0));
    let cost = data.costs.get(area).copied().unwrap_or(0.0);
    let live = state.live_cache.by_area.get(area).copied().unwrap_or(0);
    let hue = state.area_hue(area);
    let header = plain_card(
        p,
        column![
            row![
                dot(hue, 14.0),
                text(area).size(22).font(SEMIBOLD),
                Space::new().width(Length::Fill),
                if live > 0 {
                    pill(
                        format!("{live} agents working"),
                        hue,
                        theme::with_alpha(hue, 0.14),
                    )
                } else {
                    Space::new().into()
                },
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            row![
                text(format!(
                    "{} classes · {} functions · {}",
                    classes.map(|c| c.len()).unwrap_or(0),
                    fmt_int(total),
                    money(cost)
                ))
                .size(12)
                .color(p.sub),
                Space::new().width(Length::Fill),
                text(format!(
                    "{} accepted · {} review · {} open",
                    fmt_int(done),
                    fmt_int(review),
                    fmt_int((total - done - review).max(0))
                ))
                .size(12)
                .color(p.sub),
            ],
            bar(
                p,
                &[(done as f64, p.ok), (review as f64, p.warn)],
                total as f64,
                8.0
            ),
        ]
        .spacing(8),
    );
    let mut list = Column::new().spacing(1);
    if let Some(classes) = classes {
        for class in classes.iter().take(AREA_CLASS_CAP) {
            let open = (class.total - class.done - class.review).max(0);
            let live_here = if live > 0 {
                state
                    .live_cache
                    .by_class
                    .get(&(area.to_string(), class.stem.clone()))
                    .copied()
                    .unwrap_or(0)
            } else {
                0
            };
            let mut line = row![
                container(
                    text(class.name.as_str())
                        .size(12)
                        .font(if live_here > 0 {
                            SEMIBOLD
                        } else {
                            iced::Font::DEFAULT
                        })
                        .wrapping(text::Wrapping::None)
                )
                .width(200)
                .clip(true),
                container(bar(
                    p,
                    &[(class.done as f64, p.ok), (class.review as f64, p.warn)],
                    class.total as f64,
                    6.0
                ))
                .width(Length::Fill),
                text(format!("{} · {} · {}", class.done, class.review, open))
                    .size(11)
                    .font(MONO)
                    .color(p.sub)
                    .width(110)
                    .align_x(Alignment::End),
            ]
            .spacing(12)
            .align_y(Alignment::Center);
            line = line.push(if live_here > 0 {
                dot(hue, 8.0)
            } else {
                Space::new().width(8).into()
            });
            list = list.push(list_row(
                p,
                line,
                false,
                Message::RevealClass(area.to_string(), class.stem.clone()),
            ));
        }
        if classes.len() > AREA_CLASS_CAP {
            list = list.push(
                container(
                    text(format!(
                        "{} more classes — type in the filter",
                        classes.len() - AREA_CLASS_CAP
                    ))
                    .size(11)
                    .color(p.faint),
                )
                .padding([6, 8]),
            );
        }
        list = list.push(
            container(
                text(format!(
                    "Header coverage · {} of {} headers in engine/include/{area}/",
                    state.headers_have, state.headers_total
                ))
                .size(11)
                .color(p.faint),
            )
            .padding([8, 8]),
        );
    }
    column![
        header,
        card(
            p,
            row![
                label(p, "CLASSES"),
                Space::new().width(Length::Fill),
                text("accepted · review · open").size(10).color(p.faint)
            ],
            list
        )
    ]
    .spacing(12)
    .into()
}
