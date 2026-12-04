//! Middle column: the selection in depth, behind a segmented control.
//! Function: the selected function (or class / area summary), its live "now",
//! attempt stages, and tries. Agents: every working unit, clustered by area hue.
//! Size band: the active size-band checklist. Size bands: the full list of size bands.

mod agents;
mod attempt_stages;
mod class_and_area;
mod function;
mod now_card;
mod size_bands;

use crate::panels::shared::widgets::segmented;
use crate::state::{Data, Message, State, Tab};
use crate::theme::{self, Pal};
use iced::widget::{column, container, scrollable};
use iced::{Alignment, Element, Length};

pub(super) const TRIES_CAP: usize = 16;
pub(super) const DONE_CAP: usize = 30;
pub(super) const SIZE_BAND_AREA_CAP: usize = 14;

pub(crate) fn view<'a>(state: &'a State, data: &'a Data, p: Pal) -> Element<'a, Message> {
    let working = state.live_work.working_count();
    let tabs = segmented(
        p,
        vec![
            ("Function".to_string(), Tab::Function),
            (
                if working > 0 {
                    format!("Agents · {working}")
                } else {
                    "Agents".to_string()
                },
                Tab::Agents,
            ),
            ("Size band".to_string(), Tab::SizeBand),
            ("Size bands".to_string(), Tab::SizeBands),
        ],
        state.tab,
        Message::Tab,
    );
    let body = match state.tab {
        Tab::Function => function::function_tab(state, data, p),
        Tab::Agents => agents::agents_tab(state, data, p),
        Tab::SizeBand => size_bands::size_band_tab(state, data, p),
        Tab::SizeBands => size_bands::size_bands_tab(state, data, p),
    };
    column![
        container(container(tabs).max_width(520))
            .padding([12, 16])
            .width(Length::Fill)
            .align_x(Alignment::Center),
        scrollable(container(body).padding(iced::Padding {
            top: 0.0,
            right: 20.0,
            bottom: 20.0,
            left: 16.0
        }))
        .height(Length::Fill)
        .style(theme::scroll(p)),
    ]
    .into()
}
