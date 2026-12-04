//! Current-status card for the selected function, showing active lane progress or settled outcome.

use crate::panels::shared::format::{elapsed, fmt_int, short_model};
use crate::panels::shared::widgets::{MONO, SEMIBOLD, chip, dot, progress};
use crate::state::{Activity, Agent, Lane, Message, State};
use crate::theme::{self, Pal};
use iced::widget::{Space, column, container, row, text};
use iced::{Alignment, Color, Element, Length};
use rebyte_core::{CallStage, FunctionState};

/// The single most important card: what is happening to this function now.
pub(super) fn now_card<'a>(
    state: &'a State,
    agent: Option<&'a Agent>,
    fn_state: FunctionState,
    p: Pal,
) -> Element<'a, Message> {
    if let Some(agent) = agent {
        let hue = state.area_hue(&agent.area);
        if agent.stalled {
            return container(
                row![
                    text("◌").size(18).color(p.warn),
                    column![
                        text("Quiet").size(14).font(SEMIBOLD).color(p.warn),
                        text(format!(
                            "{} on try {} — nothing written for {}",
                            agent.activity.label(),
                            agent.try_no,
                            elapsed(state.now - agent.since_unix)
                        ))
                        .size(12)
                        .color(p.sub),
                    ]
                    .spacing(2),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding(14)
            .width(Length::Fill)
            .style(theme::tint_card(p, p.warn))
            .into();
        }
        let detail = match &agent.activity {
            Activity::Emulating { run, of } => format!(
                "try {} · run {} of {}",
                agent.try_no,
                fmt_int(*run as i64),
                fmt_int(*of as i64)
            ),
            _ => format!("try {}", agent.try_no),
        };
        let lane = agent.activity.lane();
        let steps = row![
            step(
                p,
                "Model",
                lane == Lane::Model,
                matches!(lane, Lane::Compiler | Lane::Emulator),
                hue,
            ),
            step(
                p,
                "Compiler",
                lane == Lane::Compiler,
                lane == Lane::Emulator,
                hue,
            ),
            step(p, "Emulator", lane == Lane::Emulator, false, hue),
        ]
        .spacing(6);
        return container(
            column![
                row![
                    text(lane.icon()).size(18).color(hue),
                    column![
                        text(agent.activity.label()).size(15).font(SEMIBOLD),
                        text(detail).size(12).color(p.sub),
                    ]
                    .spacing(1),
                    Space::new().width(Length::Fill),
                    column![
                        text(elapsed(state.now - agent.since_unix))
                            .size(15)
                            .font(MONO),
                        chip(p, hue, &agent.area),
                    ]
                    .spacing(4)
                    .align_x(Alignment::End),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
                progress(p, agent.activity.progress(), hue, 6.0),
                steps,
            ]
            .spacing(10),
        )
        .padding(14)
        .width(Length::Fill)
        .style(theme::now_card(p, hue))
        .into();
    }
    let settled_try = state.tries.iter().rev().find(|t| {
        matches!(
            t.outcome.as_str(),
            "identical" | "equivalent" | "review" | "parked"
        )
    });
    let try_detail = |fallback: &str| match settled_try {
        Some(t) => format!(
            "{} · try {} · {}",
            CallStage::parse(&t.level).display_name(),
            t.try_no.map(|n| n.to_string()).unwrap_or_default(),
            short_model(&t.model)
        ),
        None => fallback.to_string(),
    };
    let (title, detail, color) = match fn_state {
        FunctionState::Open if state.tries.is_empty() => (
            "Not attempted yet".to_string(),
            "No agent has picked this function up.".to_string(),
            p.sub,
        ),
        FunctionState::Open => (
            "Waiting".to_string(),
            format!("{} tries so far, no agent on it now.", state.tries.len()),
            p.sub,
        ),
        FunctionState::Review => (
            "Needs review".to_string(),
            try_detail("Flagged for manual review or waiver."),
            p.state(fn_state),
        ),
        FunctionState::Parked => (
            "Parked".to_string(),
            try_detail("Deferred in the recipe."),
            p.state(fn_state),
        ),
        FunctionState::Identical
        | FunctionState::Equivalent
        | FunctionState::Generated
        | FunctionState::Library => (
            format!("Accepted · {}", fn_state.as_str()),
            try_detail("Recorded by the tool."),
            p.state(fn_state),
        ),
    };
    container(
        row![
            dot(color, 10.0),
            column![
                text(title).size(14).font(SEMIBOLD).color(color),
                text(detail).size(12).color(p.sub),
            ]
            .spacing(2),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::tint_card(p, color))
    .into()
}

fn step<'a>(p: Pal, name: &'static str, now: bool, past: bool, hue: Color) -> Element<'a, Message> {
    let (fg, bg) = if now {
        (
            hue,
            theme::with_alpha(hue, if p.dark { 0.25 } else { 0.15 }),
        )
    } else if past {
        (p.sub, theme::with_alpha(p.sub, 0.10))
    } else {
        (p.faint, Color::TRANSPARENT)
    };
    container(
        text(if past {
            format!("✓ {name}")
        } else {
            name.to_string()
        })
        .size(11)
        .font(if now { SEMIBOLD } else { iced::Font::DEFAULT })
        .color(fg)
        .width(Length::Fill)
        .align_x(Alignment::Center),
    )
    .padding([3, 8])
    .width(Length::Fill)
    .style(theme::fill(bg, 6.0))
    .into()
}
