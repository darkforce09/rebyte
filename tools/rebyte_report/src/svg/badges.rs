//! Draws the summary badges header (`status-badges.svg`).

use std::path::Path;

use super::primitives::{text, write_svg};
use super::style::*;

/// Renders the summary badges SVG header at `path`.
pub(crate) fn draw_badges(
    path: &Path,
    title: &str,
    subtitle: &str,
    badges: &[(&str, String)],
) -> Result<(), String> {
    let mut body = Vec::new();
    let mut y = MARGIN + 18.0;
    body.push(text(MARGIN, y, title, 18, TEXT_COLOUR, false));
    y += 20.0;
    body.push(text(MARGIN, y, subtitle, 12, MUTED_COLOUR, false));
    y += 14.0;
    let mut x = MARGIN;
    for (name, value) in badges {
        let label_w = 6.5 * name.chars().count() as f64 + 16.0;
        let value_w = 6.5 * value.chars().count() as f64 + 16.0;
        if x + label_w + value_w > PICTURE_WIDTH - MARGIN {
            x = MARGIN;
            y += 28.0;
        }
        body.push(format!(
            r##"<rect x="{x:.1}" y="{y:.1}" width="{label_w}" height="22" fill="#30363d"/>"##
        ));
        body.push(format!(
            r##"<rect x="{:.1}" y="{y:.1}" width="{value_w}" height="22" fill="#238636"/>"##,
            x + label_w
        ));
        body.push(text(x + 8.0, y + 15.0, name, 12, TEXT_COLOUR, false));
        body.push(text(
            x + label_w + 8.0,
            y + 15.0,
            value,
            12,
            TEXT_COLOUR,
            false,
        ));
        x += label_w + value_w + 10.0;
    }
    write_svg(path, y + 22.0 + MARGIN, &body)
}
