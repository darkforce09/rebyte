//! Small shared visuals built from plain containers: segmented bars, dots,
//! pills, chips, section labels, and the segmented control.

use crate::state::Message;
use crate::theme::{self, Pal};
use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Color, Element, Font, Length, font};
use rebyte_core::FunctionState;

pub(crate) const SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::DEFAULT
};
pub(crate) const BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..Font::DEFAULT
};
pub(crate) const MONO: Font = Font::MONOSPACE;

/// Portions sum used by the bars; nonzero segments get at least `MIN_PORTION`
/// so a sliver of review or failure never disappears.
const PORTIONS: f32 = 10_000.0;
const MIN_PORTION: u16 = 35;

/// A macOS storage-style bar: colored segments over a track.
pub(crate) fn bar<'a>(
    p: Pal,
    segments: &[(f64, Color)],
    total: f64,
    height: f32,
) -> Element<'a, Message> {
    let mut cells = row![].spacing(0).height(height);
    let mut used: u32 = 0;
    if total > 0.0 {
        for &(value, color) in segments {
            if value <= 0.0 {
                continue;
            }
            let portion = ((value / total) as f32 * PORTIONS)
                .round()
                .max(MIN_PORTION as f32) as u16;
            used += portion as u32;
            cells = cells.push(
                container(Space::new())
                    .width(Length::FillPortion(portion))
                    .height(height)
                    .style(theme::fill(color, height / 2.0)),
            );
        }
    }
    let rest = (PORTIONS as u32).saturating_sub(used) as u16;
    if rest > 0 {
        cells = cells.push(Space::new().width(Length::FillPortion(rest)).height(height));
    }
    container(cells)
        .width(Length::Fill)
        .height(height)
        .style(theme::fill(p.track, height / 2.0))
        .into()
}

pub(crate) fn progress<'a>(
    p: Pal,
    fraction: f32,
    color: Color,
    height: f32,
) -> Element<'a, Message> {
    bar(p, &[(fraction.clamp(0.0, 1.0) as f64, color)], 1.0, height)
}

pub(crate) fn dot<'a>(color: Color, size: f32) -> Element<'a, Message> {
    container(Space::new())
        .width(size)
        .height(size)
        .style(theme::fill(color, size / 2.0))
        .into()
}

fn ring<'a>(color: Color, size: f32) -> Element<'a, Message> {
    container(Space::new())
        .width(size)
        .height(size)
        .style(theme::ring(color, size / 2.0))
        .into()
}

/// The recipe state as a dot: filled for decided states, hollow for open.
pub(crate) fn state_dot<'a>(p: Pal, state: FunctionState, size: f32) -> Element<'a, Message> {
    match state {
        FunctionState::Open => ring(p.open, size),
        _ => dot(p.state(state), size),
    }
}

pub(crate) fn outcome_dot<'a>(p: Pal, outcome: &str, size: f32) -> Element<'a, Message> {
    dot(p.outcome(outcome), size)
}

/// A rounded vertical stripe in the agent's area hue.
pub(crate) fn stripe<'a>(color: Color, height: impl Into<Length>) -> Element<'a, Message> {
    container(Space::new())
        .width(3)
        .height(height)
        .style(theme::fill(color, 1.5))
        .into()
}

pub(crate) fn pill<'a>(
    label: impl text::IntoFragment<'a>,
    fg: Color,
    bg: Color,
) -> Element<'a, Message> {
    container(text(label).size(11).font(SEMIBOLD).color(fg))
        .padding([2, 8])
        .style(theme::fill(bg, 99.0))
        .into()
}

pub(crate) fn verdict_pill<'a>(p: Pal, outcome: &str) -> Element<'a, Message> {
    let c = p.outcome(outcome);
    pill(
        outcome.to_string(),
        c,
        theme::with_alpha(c, if p.dark { 0.2 } else { 0.12 }),
    )
}

pub(crate) fn state_pill<'a>(p: Pal, state: FunctionState) -> Element<'a, Message> {
    let c = match state {
        FunctionState::Open => p.sub,
        _ => p.state(state),
    };
    pill(
        state.as_str(),
        c,
        theme::with_alpha(c, if p.dark { 0.2 } else { 0.12 }),
    )
}

/// The agent chip: area name in its hue, the color that marks this agent everywhere.
pub(crate) fn chip<'a>(p: Pal, hue: Color, area: &str) -> Element<'a, Message> {
    container(
        row![
            dot(hue, 7.0),
            text(area.to_string()).size(11).font(SEMIBOLD).color(hue)
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([2, 8])
    .style(theme::fill(
        theme::with_alpha(hue, if p.dark { 0.2 } else { 0.11 }),
        99.0,
    ))
    .into()
}

pub(crate) fn label<'a>(p: Pal, title: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(title).size(11).font(SEMIBOLD).color(p.sub).into()
}

pub(crate) fn hline<'a>(p: Pal) -> Element<'a, Message> {
    container(Space::new())
        .width(Length::Fill)
        .height(1)
        .style(theme::hairline(p))
        .into()
}

pub(crate) fn vline<'a>(p: Pal) -> Element<'a, Message> {
    container(Space::new())
        .width(1)
        .height(Length::Fill)
        .style(theme::hairline(p))
        .into()
}

/// A card with a header strip and a body.
pub(crate) fn card<'a>(
    p: Pal,
    head: impl Into<Element<'a, Message>>,
    body: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(column![
        container(head)
            .padding([8, 12])
            .width(Length::Fill)
            .style(theme::card_head(p)),
        hline(p),
        container(body).padding([6, 4]).width(Length::Fill),
    ])
    .width(Length::Fill)
    .style(theme::card(p))
    .into()
}

pub(crate) fn plain_card<'a>(
    p: Pal,
    body: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(body)
        .padding(12)
        .width(Length::Fill)
        .style(theme::card(p))
        .into()
}

pub(crate) fn empty<'a>(p: Pal, title: &'a str, hint: &'a str) -> Element<'a, Message> {
    container(
        column![
            text(title).size(14).font(SEMIBOLD).color(p.sub),
            text(hint).size(12).color(p.faint),
        ]
        .spacing(4)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([40, 20])
    .align_x(Alignment::Center)
    .into()
}

/// A macOS segmented control.
pub(crate) fn segmented<'a, T: Copy + PartialEq + 'a>(
    p: Pal,
    items: Vec<(String, T)>,
    active: T,
    on: impl Fn(T) -> Message + 'a,
) -> Element<'a, Message> {
    let mut cells = row![].spacing(2);
    for (title, value) in items {
        let on_this = value == active;
        cells = cells.push(
            button(
                text(title)
                    .size(12)
                    .font(if on_this { SEMIBOLD } else { Font::DEFAULT })
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([4, 12])
            .width(Length::Fill)
            .style(theme::segment(p, on_this))
            .on_press(on(value)),
        );
    }
    container(cells)
        .padding(2)
        .style(theme::segment_track(p))
        .into()
}

/// A full-width list row with hover and selection tint.
pub(crate) fn list_row<'a>(
    p: Pal,
    content: impl Into<Element<'a, Message>>,
    selected: bool,
    on_press: Message,
) -> Element<'a, Message> {
    button(content)
        .padding([4, 8])
        .width(Length::Fill)
        .style(theme::row_button(p, selected))
        .on_press(on_press)
        .into()
}
