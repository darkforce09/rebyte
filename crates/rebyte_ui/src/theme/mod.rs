//! Color palettes, per-state sticky area hues, and Iced widget style builders.

mod hues;
mod palette;
mod styles;

pub(crate) use hues::AreaHues;
#[cfg(test)]
pub(crate) use hues::{HUES_DARK, HUES_LIGHT, hue_index};
#[cfg(test)]
pub(crate) use palette::{DARK, LIGHT, OutcomeStyle};
pub(crate) use palette::{Pal, rgb, with_alpha};
pub(crate) use styles::{
    bar_strip, card, card_head, fill, hairline, link, now_card, ring, row_button, scroll, search,
    segment, segment_track, side_panel, tint_card, window,
};
