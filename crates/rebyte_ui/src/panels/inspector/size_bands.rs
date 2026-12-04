//! Size-band inspector tabs showing per-band area progress and the full list of size bands.

use super::SIZE_BAND_AREA_CAP;
use crate::panels::shared::format::{fmt_int, money};
use crate::panels::shared::widgets::{
    MONO, SEMIBOLD, bar, card, dot, label, list_row, pill, plain_card, segmented, state_dot,
};
use crate::state::{Data, Message, State};
use crate::theme::{self, Pal};
use iced::widget::{Column, Space, button, column, container, row, text};
use iced::{Alignment, Element, Length};

pub(super) fn size_band_tab<'a>(state: &'a State, data: &'a Data, p: Pal) -> Element<'a, Message> {
    let bands = &state.project.size_bands.bands;
    let band_idx = state.size_band.min(bands.len().saturating_sub(1));
    let picker = segmented(
        p,
        bands
            .iter()
            .enumerate()
            .map(|(i, ph)| (ph.id.clone(), i))
            .collect(),
        band_idx,
        Message::SelectSizeBand,
    );
    let phase = bands.get(band_idx);
    let snap = phase.and_then(|ph| data.snapshot.phases.iter().find(|b| b.id == ph.id));
    let mut col = column![picker].spacing(12);
    if let (Some(phase), Some(band)) = (phase, snap) {
        col = col.push(plain_card(
            p,
            column![
                row![
                    text(phase.description.as_str()).size(13).font(SEMIBOLD),
                    Space::new().width(Length::Fill),
                    text(format!("{:.1}%", band.pct)).size(18).font(SEMIBOLD),
                ]
                .align_y(Alignment::Center),
                bar(
                    p,
                    &[
                        (band.identical as f64, p.ok),
                        (band.equivalent as f64, p.ok2),
                        (band.review as f64, p.warn)
                    ],
                    (band.done + band.open) as f64,
                    8.0
                ),
                text(format!(
                    "{} of {} functions · ≈{} to finish",
                    fmt_int(band.done as i64),
                    fmt_int((band.done + band.open) as i64),
                    money(band.est_usd)
                ))
                .size(12)
                .color(p.sub),
            ]
            .spacing(8),
        ));
    }
    let band_indices = &state.live_cache.band_areas;
    let hidden = band_indices.len().saturating_sub(SIZE_BAND_AREA_CAP);
    let shown = if state.size_band_show_all {
        band_indices.as_slice()
    } else {
        &band_indices[..band_indices.len().min(SIZE_BAND_AREA_CAP)]
    };
    let mut list = Column::new().spacing(1);
    for &idx in shown {
        let Some(area) = data.size_band_areas.get(idx) else {
            continue;
        };
        let total = area.done + area.open;
        let cost = data.costs.get(&area.area).copied().unwrap_or(0.0);
        let expanded = state.size_band_open.contains(&area.area);
        let live = state
            .live_cache
            .by_area
            .get(&area.area)
            .copied()
            .unwrap_or(0);
        let hue = state.area_hue(&area.area);
        list = list.push(list_row(
            p,
            row![
                text(if expanded { "▾" } else { "▸" })
                    .size(11)
                    .color(p.faint)
                    .width(12),
                dot(hue, 9.0),
                text(area.area.as_str()).size(12).width(120),
                container(bar(p, &[(area.done as f64, p.ok)], total as f64, 6.0))
                    .width(Length::Fill),
                text(format!(
                    "{} of {}",
                    fmt_int(area.done as i64),
                    fmt_int(total as i64)
                ))
                .size(11)
                .font(MONO)
                .color(p.sub)
                .width(110)
                .align_x(Alignment::End),
                text(money(cost))
                    .size(11)
                    .font(MONO)
                    .color(p.sub)
                    .width(60)
                    .align_x(Alignment::End),
                container(if live > 0 {
                    pill(format!("{live} live"), hue, theme::with_alpha(hue, 0.14))
                } else {
                    Space::new().into()
                })
                .width(56)
                .align_x(Alignment::End),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            false,
            Message::ToggleSizeBandArea(area.area.clone()),
        ));
        if expanded {
            match state.size_band_fns.get(&area.area) {
                Some((fns, total, open)) => {
                    for fun in fns {
                        list = list.push(
                            container(
                                row![
                                    state_dot(p, fun.state, 8.0),
                                    text(format!("{:#x}", fun.address))
                                        .size(11)
                                        .font(MONO)
                                        .width(110),
                                    text(format!("{} B", fun.bytes))
                                        .size(11)
                                        .color(p.sub)
                                        .width(50),
                                    text(fun.state.as_str()).size(11).color(p.state(fun.state)),
                                ]
                                .spacing(10)
                                .align_y(Alignment::Center),
                            )
                            .padding(iced::Padding::from([3, 8]).left(42.0)),
                        );
                    }
                    list = list.push(
                        container(
                            text(format!(
                                "{} decided shown of {} in band · {} open",
                                fns.len(),
                                fmt_int(*total),
                                fmt_int(*open)
                            ))
                            .size(11)
                            .color(p.faint),
                        )
                        .padding(iced::Padding::from([3, 8]).left(42.0)),
                    );
                }
                None => {
                    list = list.push(text("loading…").size(11).color(p.faint));
                }
            }
        }
    }
    if hidden > 0 {
        list = list.push(
            container(
                button(
                    text(if state.size_band_show_all {
                        "Show fewer areas".to_string()
                    } else {
                        format!("Show {hidden} more areas")
                    })
                    .size(12),
                )
                .padding([4, 8])
                .style(theme::link(p))
                .on_press(Message::ToggleSizeBandShowAll),
            )
            .padding([4, 0]),
        );
    }
    col.push(card(
        p,
        row![
            label(p, "AREAS IN BAND"),
            Space::new().width(Length::Fill),
            text("live first, then most done").size(10).color(p.faint)
        ],
        list,
    ))
    .into()
}

pub(super) fn size_bands_tab<'a>(state: &'a State, data: &'a Data, p: Pal) -> Element<'a, Message> {
    let bands = &state.project.size_bands.bands;
    let mut list = Column::new().spacing(1);
    for (i, band) in data.snapshot.phases.iter().enumerate() {
        let active = bands
            .get(state.size_band)
            .is_some_and(|ph| ph.id == band.id);
        list = list.push(list_row(
            p,
            row![
                text(band.id.as_str()).size(13).font(SEMIBOLD).width(72),
                text(band.band.as_str())
                    .size(11)
                    .font(MONO)
                    .color(p.sub)
                    .width(96),
                container(bar(
                    p,
                    &[
                        (band.identical as f64, p.ok),
                        (band.equivalent as f64, p.ok2),
                        (band.review as f64, p.warn)
                    ],
                    (band.done + band.open) as f64,
                    8.0
                ))
                .width(Length::Fill),
                text(format!("{:.1}%", band.pct))
                    .size(12)
                    .font(MONO)
                    .width(56)
                    .align_x(Alignment::End),
                text(format!(
                    "{} done · {} open",
                    fmt_int(band.done as i64),
                    fmt_int(band.open as i64)
                ))
                .size(11)
                .color(p.sub)
                .width(170)
                .align_x(Alignment::End),
                text(format!("≈{}", money(band.est_usd)))
                    .size(11)
                    .font(MONO)
                    .color(p.sub)
                    .width(56)
                    .align_x(Alignment::End),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .height(30),
            active,
            Message::SelectSizeBand(bands.iter().position(|ph| ph.id == band.id).unwrap_or(i)),
        ));
    }
    column![card(
        p,
        row![
            label(p, "SIZE BANDS"),
            Space::new().width(Length::Fill),
            text("click a band to inspect it").size(10).color(p.faint)
        ],
        list
    )]
    .into()
}
