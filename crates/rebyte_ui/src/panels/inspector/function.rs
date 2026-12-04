//! Function inspector tab: routes selection to function, class, or area detail
//! views and renders the function summary header and tries table.

use super::TRIES_CAP;
use super::attempt_stages::attempt_stages;
use super::class_and_area::{area_view, class_view};
use super::now_card::now_card;
use crate::panels::shared::format::{money, short_model};
use crate::panels::shared::widgets::{
    MONO, SEMIBOLD, card, chip, empty, hline, plain_card, state_pill, verdict_pill,
};
use crate::state::{Data, Message, State};
use crate::theme::Pal;
use iced::widget::{Column, Space, column, container, row, text};
use iced::{Alignment, Element, Length};
use rebyte_core::{CallStage, FunctionState};

pub(super) fn function_tab<'a>(state: &'a State, data: &'a Data, p: Pal) -> Element<'a, Message> {
    if let (Some(addr), Some((area, stem))) = (state.sel_fn, &state.sel_class) {
        return function_view(state, area, stem, addr, p);
    }
    if let Some((area, stem)) = &state.sel_class {
        return class_view(state, area, stem, p);
    }
    if let Some(area) = &state.sel_area {
        return area_view(state, data, area, p);
    }
    empty(
        p,
        "Nothing selected",
        "Pick an area on the left, or any row in the Live pane on the right.",
    )
}

fn function_view<'a>(
    state: &'a State,
    area: &'a str,
    stem: &'a str,
    addr: u64,
    p: Pal,
) -> Element<'a, Message> {
    let info = state
        .tree_fns
        .get(&(area.to_string(), stem.to_string()))
        .and_then(|fns| fns.iter().find(|f| f.address == addr));
    let class_name = state
        .tree_classes
        .get(area)
        .and_then(|cs| cs.iter().find(|c| c.stem == stem))
        .map(|c| c.name.as_str())
        .unwrap_or(stem);
    let fn_state = info.map(|f| f.state).unwrap_or(FunctionState::Open);
    let agent = state.live_work.agent_for(addr);
    let hue = state.area_hue(area);

    let header = plain_card(
        p,
        column![
            row![
                text(format!("{addr:#x}")).size(24).font(MONO),
                Space::new().width(Length::Fill),
                state_pill(p, fn_state),
            ]
            .align_y(Alignment::Center),
            row![
                chip(p, hue, area),
                text(class_name).size(13).font(SEMIBOLD),
                text(format!(
                    "{} · {} {} · {}",
                    info.map(|f| format!("{} bytes", f.bytes))
                        .unwrap_or_default(),
                    state.tries.len(),
                    if state.tries.len() == 1 {
                        "try"
                    } else {
                        "tries"
                    },
                    money(state.fn_cost)
                ))
                .size(12)
                .color(p.sub),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    );

    let mut col = column![header].spacing(12);
    col = col.push(now_card(state, agent, fn_state, p));
    col = col.push(attempt_stages(state, agent, p));
    if !state.tries.is_empty() {
        col = col.push(tries_table(state, p));
    }
    col.into()
}

fn tries_table<'a>(state: &'a State, p: Pal) -> Element<'a, Message> {
    let head = row![
        text("Try").size(11).color(p.sub).width(125),
        text("Model").size(11).color(p.sub).width(90),
        text("Verdict").size(11).color(p.sub).width(Length::Fill),
        text("Out")
            .size(11)
            .color(p.sub)
            .width(60)
            .align_x(Alignment::End),
        text("Model time")
            .size(11)
            .color(p.sub)
            .width(80)
            .align_x(Alignment::End),
    ]
    .spacing(8);
    let mut rows = Column::new().spacing(0);
    for (i, attempt) in state.tries.iter().rev().take(TRIES_CAP).enumerate() {
        if i > 0 {
            rows = rows.push(hline(p));
        }
        rows = rows.push(
            container(
                row![
                    text(format!(
                        "{} · {}",
                        CallStage::parse(&attempt.level).display_name(),
                        attempt
                            .try_no
                            .map_or_else(|| "?".to_string(), |n| n.to_string())
                    ))
                    .size(12)
                    .width(125),
                    text(short_model(&attempt.model))
                        .size(12)
                        .color(p.sub)
                        .width(90),
                    container(verdict_pill(p, &attempt.outcome)).width(Length::Fill),
                    text(
                        attempt
                            .output_tokens
                            .map(|n| format!("{:.1}k", n as f64 / 1000.0))
                            .unwrap_or_default()
                    )
                    .size(12)
                    .font(MONO)
                    .color(p.sub)
                    .width(60)
                    .align_x(Alignment::End),
                    text(
                        attempt
                            .model_seconds
                            .map(|s| format!("{s:.0} s"))
                            .unwrap_or_default()
                    )
                    .size(12)
                    .font(MONO)
                    .color(p.sub)
                    .width(80)
                    .align_x(Alignment::End),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([6, 8]),
        );
    }
    if state.tries.len() > TRIES_CAP {
        rows = rows.push(
            container(
                text(format!("{} earlier tries", state.tries.len() - TRIES_CAP))
                    .size(11)
                    .color(p.faint),
            )
            .padding([6, 8]),
        );
    }
    card(p, container(head).padding([0, 8]), rows)
}
