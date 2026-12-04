//! Top overview strip showing project totals, active size band, live work lanes, and total spend.

use crate::panels::shared::format::{fmt_int, money};
use crate::panels::shared::widgets::{MONO, SEMIBOLD, bar, dot, vline};
use crate::state::{Data, Lane, Message, State};
use crate::theme::Pal;
use iced::widget::{Space, column, container, row, text};
use iced::{Alignment, Element, Length};

/// Four glanceable cells: whole project, current size band, live pipeline, spend.
pub(crate) fn view<'a>(state: &'a State, data: &'a Data, p: Pal) -> Element<'a, Message> {
    let ov = &data.snapshot.overall;
    let done = ov.identical + ov.equivalent;
    let legend = |c, n: u64, what: &'static str| {
        row![
            dot(c, 8.0),
            text(fmt_int(n as i64)).size(12).font(SEMIBOLD),
            text(what).size(12).color(p.sub),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
    };
    let mut project_head = row![
        text(fmt_int(done as i64)).size(20).font(SEMIBOLD),
        text(format!("of {} functions", fmt_int(ov.total as i64)))
            .size(12)
            .color(p.sub),
        Space::new().width(Length::Fill),
        legend(p.ok, ov.identical, "identical"),
        legend(p.ok2, ov.equivalent, "equivalent"),
        legend(p.warn, ov.review, "review"),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    if ov.parked > 0 {
        project_head = project_head.push(legend(p.sub, ov.parked, "parked"));
    }
    let project = column![
        project_head,
        bar(
            p,
            &[
                (ov.identical as f64, p.ok),
                (ov.equivalent as f64, p.ok2),
                (ov.review as f64, p.warn),
                (ov.parked as f64, p.sub),
            ],
            ov.total as f64,
            8.0,
        ),
    ]
    .spacing(8);

    let bands = &state.project.size_bands.bands;
    let phase = bands.get(state.size_band.min(bands.len().saturating_sub(1)));
    let wave: Element<'a, Message> =
        match phase.and_then(|phase| data.snapshot.phases.iter().find(|b| b.id == phase.id)) {
            Some(band) => column![
                row![
                    text("Size band").size(12).color(p.sub),
                    text(band.id.as_str()).size(12).font(SEMIBOLD),
                    text(band.band.as_str()).size(11).font(MONO).color(p.faint),
                    Space::new().width(Length::Fill),
                    text(format!("{:.1}%", band.pct)).size(15).font(SEMIBOLD),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                bar(
                    p,
                    &[
                        (band.identical as f64, p.ok),
                        (band.equivalent as f64, p.ok2),
                        (band.review as f64, p.warn),
                    ],
                    (band.done + band.open) as f64,
                    8.0,
                ),
                text(format!(
                    "{} of {} · ≈{} left",
                    fmt_int(band.done as i64),
                    fmt_int((band.done + band.open) as i64),
                    money(band.est_usd)
                ))
                .size(11)
                .color(p.sub),
            ]
            .spacing(6)
            .into(),
            None => text("no size band").size(12).color(p.sub).into(),
        };

    let lane_count = |lane: Lane| {
        let n = state.live_cache.agents_in_lane(lane).len()
            + match lane {
                Lane::Compiler => state.live_work.loose_compiles.len(),
                Lane::Emulator => state.live_work.loose_emu.len(),
                Lane::Model => 0,
            };
        let c = if n > 0 { p.ink } else { p.faint };
        column![
            text(n.to_string()).size(18).font(SEMIBOLD).color(c),
            text(format!("{} {}", lane.icon(), lane.title()))
                .size(11)
                .color(p.sub),
        ]
        .spacing(0)
        .align_x(Alignment::Center)
        .width(Length::Fill)
    };
    let stalled = state.live_cache.stalled_agents.len();
    let live = column![
        row![
            lane_count(Lane::Model),
            lane_count(Lane::Compiler),
            lane_count(Lane::Emulator)
        ]
        .spacing(4),
        text(if stalled > 0 {
            format!("{stalled} quiet")
        } else {
            String::new()
        })
        .size(11)
        .color(p.warn)
        .width(Length::Fill)
        .align_x(Alignment::Center),
    ]
    .spacing(2);

    let spend = column![
        text(money(data.snapshot.calls.muse_usd))
            .size(18)
            .font(SEMIBOLD),
        text(format!(
            "{} calls",
            fmt_int(data.snapshot.calls.total_calls)
        ))
        .size(11)
        .color(p.sub),
    ]
    .spacing(0)
    .align_x(Alignment::End)
    .width(Length::Fill);

    container(
        row![
            container(project).width(Length::FillPortion(5)),
            vline(p),
            container(wave).width(Length::FillPortion(3)),
            vline(p),
            container(live).width(Length::Fixed(230.0)),
            vline(p),
            container(spend).width(Length::Fixed(110.0)),
        ]
        .spacing(18)
        .height(Length::Fixed(62.0))
        .align_y(Alignment::Center),
    )
    .padding([10, 16])
    .width(Length::Fill)
    .into()
}
