//! Shared SVG drawing primitives, text escaping, and formatting helpers.

use std::path::Path;

pub(crate) use rebyte_core::number_text::commas;

use super::style::*;

/// One decimal, rounded down, so only a finished count reads 100.0%.
pub(crate) fn percent(done: u64, total: u64) -> String {
    let tenths = done * 1000 / total.max(1);
    format!("{}.{}%", tenths / 10, tenths % 10)
}

/// Escapes XML special characters for safe SVG text nodes.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn escape(content: &str) -> String {
    content
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A text line; `halo` outlines it in the background colour so it reads over coloured cells.
pub(super) fn text(x: f64, y: f64, content: &str, size: u32, colour: &str, halo: bool) -> String {
    let outline = if halo {
        format!(r#" paint-order="stroke" stroke="{BACKGROUND}" stroke-width="3""#)
    } else {
        String::new()
    };
    format!(
        r#"<text x="{x:.1}" y="{y:.1}" font-size="{size}" fill="{colour}"{outline}>{}</text>"#,
        escape(content)
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn label(
    x: f64,
    y: f64,
    content: &str,
    size: f64,
    colour: &str,
    anchor: &str,
    weight: u32,
) -> String {
    let mut extra = String::new();
    if anchor != "start" {
        extra.push_str(&format!(r#" text-anchor="{anchor}""#));
    }
    if weight != 400 {
        extra.push_str(&format!(r#" font-weight="{weight}""#));
    }
    format!(
        r#"<text x="{x:.1}" y="{y:.1}" font-size="{size}" fill="{colour}"{extra}>{}</text>"#,
        escape(content)
    )
}

pub(super) fn write_svg(path: &Path, height: f64, body: &[String]) -> Result<(), String> {
    let mut picture = vec![
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{PICTURE_WIDTH}" height="{height:.0}" viewBox="0 0 {PICTURE_WIDTH} {height:.0}" font-family="Segoe UI, Helvetica, Arial, sans-serif">"#
        ),
        format!(r#"<rect width="100%" height="100%" fill="{BACKGROUND}"/>"#),
    ];
    picture.extend(body.iter().cloned());
    picture.push("</svg>".to_string());
    std::fs::write(path, picture.join("\n") + "\n")
        .map_err(|e| format!("writing {}: {e}", path.display()))
}

/// The path commands of a bar piece from x0 to x1, rounded where it meets an end of the track.
pub(super) fn segment(
    x0: f64,
    x1: f64,
    y: f64,
    height: f64,
    radius: f64,
    round_left: bool,
    round_right: bool,
) -> String {
    let left = if round_left {
        radius.min((x1 - x0) / 2.0)
    } else {
        0.0
    };
    let right = if round_right {
        radius.min((x1 - x0) / 2.0)
    } else {
        0.0
    };
    let mut d = vec![format!("M{x0:.2} {y:.2}"), format!("H{x1:.2}")];
    if right > 0.0 {
        d.push(format!(
            "A{right:.2} {right:.2} 0 0 1 {x1:.2} {y:.2}",
            y = y + right
        ));
        d.push(format!("V{y:.2}", y = y + height - right));
        d.push(format!(
            "A{right:.2} {right:.2} 0 0 1 {x:.2} {y:.2}",
            x = x1 - right,
            y = y + height
        ));
    } else {
        d.push(format!("V{y:.2}", y = y + height));
    }
    d.push(format!("H{x:.2}", x = x0 + left));
    if left > 0.0 {
        d.push(format!(
            "A{left:.2} {left:.2} 0 0 1 {x0:.2} {y:.2}",
            y = y + height - left
        ));
        d.push(format!("V{y:.2}", y = y + left));
        d.push(format!(
            "A{left:.2} {left:.2} 0 0 1 {x:.2} {y:.2}",
            x = x0 + left
        ));
    } else {
        d.push(format!("V{y:.2}"));
    }
    d.join(" ")
}

pub(super) fn rule(y: f64) -> String {
    format!(
        r#"<rect x="{LEFT_EDGE}" y="{y:.1}" width="{}" height="1" fill="{RULE}"/>"#,
        RIGHT_EDGE - LEFT_EDGE
    )
}

/// A bar of one area's buckets: the open functions stay the track colour.
pub(crate) fn bar(x: f64, y: f64, width: f64, buckets: &[u64; 5]) -> Vec<String> {
    let total: u64 = buckets.iter().sum();
    let radius = BAR_H / 2.0 - 1.0;
    let mut parts = vec![format!(
        r#"<rect x="{x:.1}" y="{y:.1}" width="{width}" height="{BAR_H}" rx="{radius}" fill="{OPEN_COLOUR}"/>"#
    )];
    let mut start = 0;
    for (count, colour) in buckets[..4].iter().zip(BUCKET_COLOURS[..4].iter()) {
        if *count > 0 {
            let x0 = x + width * start as f64 / total as f64;
            let x1 = x + width * (start + count) as f64 / total as f64;
            let d = segment(x0, x1, y, BAR_H, radius, start == 0, start + count == total);
            parts.push(format!(r#"<path d="{d}" fill="{colour}"/>"#));
        }
        start += count;
    }
    parts
}

/// A rounded box, filled green with a tick when ticked.
pub(super) fn tick_box(x: f64, y: f64, ticked: bool) -> Vec<String> {
    if !ticked {
        return vec![
            format!(
                r#"<rect x="{x:.1}" y="{y:.1}" width="{BOX_SIZE}" height="{BOX_SIZE}" rx="3" fill="{BOX_EDGE}"/>"#
            ),
            format!(
                r#"<rect x="{:.1}" y="{:.1}" width="{}" height="{}" rx="1.8" fill="{BACKGROUND}"/>"#,
                x + 1.5,
                y + 1.5,
                BOX_SIZE - 3.0,
                BOX_SIZE - 3.0,
            ),
        ];
    }
    let tick = [
        (3.0, 7.6),
        (4.4, 6.2),
        (6.1, 7.9),
        (9.8, 3.6),
        (11.2, 5.0),
        (6.1, 10.8),
    ];
    let points: Vec<String> = tick
        .iter()
        .map(|(px, py)| format!("{:.1},{:.1}", x + px, y + py))
        .collect();
    vec![
        format!(
            r#"<rect x="{x:.1}" y="{y:.1}" width="{BOX_SIZE}" height="{BOX_SIZE}" rx="3" fill="{ACCEPTED_COLOUR}"/>"#
        ),
        format!(
            r#"<polygon points="{}" fill="{BACKGROUND}"/>"#,
            points.join(" ")
        ),
    ]
}

pub(super) fn next_mark(x: f64, y: f64) -> Vec<String> {
    vec![
        format!(
            r#"<rect x="{x:.1}" y="{y:.1}" width="{NEXT_W}" height="15" rx="7.5" fill="{NEXT_EDGE}"/>"#
        ),
        format!(
            r#"<rect x="{:.1}" y="{:.1}" width="{}" height="13" rx="6.5" fill="{NEXT_FILL}"/>"#,
            x + 1.0,
            y + 1.0,
            NEXT_W - 2.0,
        ),
        label(
            x + NEXT_W / 2.0,
            y + 11.0,
            "next",
            10.5,
            NEXT_TEXT,
            "middle",
            600,
        ),
    ]
}

/// Colour swatches with their names, then the "next" mark with what it marks.
pub(super) fn legend(x: f64, y: f64, entries: &[(&str, &str)], next_note: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut x = x;
    for (colour, name) in entries {
        parts.push(format!(
            r#"<rect x="{x:.1}" y="{:.1}" width="12" height="12" rx="2.5" fill="{colour}"/>"#,
            y - 10.0
        ));
        parts.push(label(x + 18.0, y, name, 12.5, SOFT_TEXT, "start", 400));
        x += 18.0 + 6.3 * name.chars().count() as f64 + 24.0;
    }
    x += 16.0;
    parts.extend(next_mark(x, y - 11.0));
    parts.push(label(
        x + NEXT_W + 8.0,
        y,
        next_note,
        12.5,
        MUTED_COLOUR,
        "start",
        400,
    ));
    parts
}
