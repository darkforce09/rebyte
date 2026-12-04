//! Attempt-stage progress card displaying per-stage outcome dots for the selected function.

use crate::panels::shared::widgets::{BOLD, card, dot, label, outcome_dot};
use crate::state::{Agent, Message, State};
use crate::theme::{self, Pal};
use iced::widget::{Column, Row, Space, container, row, text};
use iced::{Alignment, Element, Length};
use rebyte_core::CallStage;

pub(super) fn attempt_stages<'a>(
    state: &'a State,
    agent: Option<&'a Agent>,
    p: Pal,
) -> Element<'a, Message> {
    let live = agent.filter(|a| !a.stalled);
    if state.try_stages.is_empty() && live.is_none() {
        return Space::new().into();
    }
    let mut col = Column::new().spacing(8);
    if state.try_stages.is_empty() {
        if let Some(agent) = live {
            let pulse = if state.pulse { 1.0 } else { 0.35 };
            let dots = Row::new().spacing(5).align_y(Alignment::Center).push(dot(
                theme::with_alpha(state.area_hue(&agent.area), pulse),
                12.0,
            ));
            col = col.push(
                row![
                    text(CallStage::ModelStep(1).display_name().into_owned())
                        .size(11)
                        .font(BOLD)
                        .color(p.sub)
                        .width(96),
                    dots
                ]
                .align_y(Alignment::Center),
            );
        }
    } else {
        let last_idx = state.try_stages.len() - 1;
        for (idx, (stage, outcomes)) in state.try_stages.iter().enumerate() {
            let mut dots = Row::new().spacing(5).align_y(Alignment::Center);
            for outcome in outcomes {
                dots = dots.push(outcome_dot(p, outcome, 12.0));
            }
            if let Some(agent) = live.filter(|_| idx == last_idx) {
                let pulse = if state.pulse { 1.0 } else { 0.35 };
                dots = dots.push(dot(
                    theme::with_alpha(state.area_hue(&agent.area), pulse),
                    12.0,
                ));
            }
            col = col.push(
                row![
                    text(stage.display_name().into_owned())
                        .size(11)
                        .font(BOLD)
                        .color(p.sub)
                        .width(96),
                    dots
                ]
                .align_y(Alignment::Center),
            );
        }
    }
    let legend = row![
        dot(p.ok, 7.0),
        text("accepted").size(10).color(p.faint),
        dot(p.warn, 7.0),
        text("review / not covered").size(10).color(p.faint),
        dot(p.bad, 7.0),
        text("failed").size(10).color(p.faint),
    ]
    .spacing(5)
    .align_y(Alignment::Center);
    card(
        p,
        row![label(p, "STAGES"), Space::new().width(Length::Fill), legend]
            .align_y(Alignment::Center),
        container(col).padding([6, 8]),
    )
}
