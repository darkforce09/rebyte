//! Draws the squarified function-level treemap (`status-treemap.svg`).

use std::path::Path;

use super::checklist::{buckets_done, buckets_total};
use super::primitives::*;
use super::style::*;

/// One area of the treemap.
pub(crate) struct TreemapArea<'a> {
    pub(crate) name: &'a str,
    pub(crate) buckets: [u64; 5],
}

/// Squarified treemap (Bruls, Huizing, van Wijk): one rectangle per value, in order.
pub(crate) fn squarify(
    values: &[f64],
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> Vec<(f64, f64, f64, f64)> {
    let mut rects = Vec::new();
    if values.is_empty() || w <= 0.0 || h <= 0.0 {
        return rects;
    }
    let sum: f64 = values.iter().sum();
    if sum <= 0.0 || !sum.is_finite() {
        return rects;
    }
    let scale = w * h / sum;
    let areas: Vec<f64> = values.iter().map(|value| value * scale).collect();
    let (mut x, mut y, mut w, mut h) = (x, y, w, h);
    let mut row: Vec<f64> = Vec::new();
    let mut index = 0;
    while index < areas.len() {
        let side = w.min(h);
        if side <= 0.0 {
            break;
        }
        let mut extended = row.clone();
        extended.push(areas[index]);
        if row.is_empty() || worst(&extended, side) <= worst(&row, side) {
            row = extended;
            index += 1;
            continue;
        }
        (x, y, w, h) = lay_row(&row, x, y, w, h, &mut rects);
        row.clear();
    }
    if !row.is_empty() {
        lay_row(&row, x, y, w, h, &mut rects);
    }
    rects
}

pub(super) fn worst(row: &[f64], side: f64) -> f64 {
    if row.is_empty() || side <= 0.0 {
        return f64::INFINITY;
    }
    let total: f64 = row.iter().sum();
    if total <= 0.0 {
        return f64::INFINITY;
    }
    row.iter()
        .map(|&area| {
            if area <= 0.0 {
                f64::INFINITY
            } else {
                (side * side * area / (total * total)).max(total * total / (side * side * area))
            }
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn lay_row(
    row: &[f64],
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rects: &mut Vec<(f64, f64, f64, f64)>,
) -> (f64, f64, f64, f64) {
    let total: f64 = row.iter().sum();
    if total <= 0.0 || w <= 0.0 || h <= 0.0 {
        return (x, y, w, h);
    }
    if w >= h {
        let thickness = total / h;
        if thickness <= 0.0 {
            return (x, y, w, h);
        }
        let mut offset = y;
        for area in row {
            rects.push((x, offset, thickness, area / thickness));
            offset += area / thickness;
        }
        (x + thickness, y, w - thickness, h)
    } else {
        let thickness = total / w;
        if thickness <= 0.0 {
            return (x, y, w, h);
        }
        let mut offset = x;
        for area in row {
            rects.push((offset, y, area / thickness, thickness));
            offset += area / thickness;
        }
        (x, y + thickness, w, h - thickness)
    }
}

/// One area of the treemap: a grid of one cell per function, filled row by row in
/// bucket order, drawn as a few rectangles per bucket under one grid-line pattern.
pub(super) fn area_cells(
    name: &str,
    buckets: &[u64; 5],
    rect: (f64, f64, f64, f64),
    index: usize,
) -> Vec<String> {
    let (x, y, w, h) = rect;
    let total = buckets_total(buckets);
    if total == 0 || w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    let columns = (1u64).max((total as f64 * w / h).sqrt().round() as u64);
    let rows = total.div_ceil(columns);
    let (cell_w, cell_h) = (w / columns as f64, h / rows as f64);
    let mut parts = vec![format!(
        r#"<pattern id="g{index}" x="{x:.2}" y="{y:.2}" width="{cell_w:.3}" height="{cell_h:.3}" patternUnits="userSpaceOnUse"><path d="M {cell_w:.3} 0 V {cell_h:.3} H 0" fill="none" stroke="{BACKGROUND}" stroke-width="0.6"/></pattern>"#
    )];
    let mut start = 0;
    for (count, colour) in buckets.iter().zip(BUCKET_COLOURS.iter()) {
        let end = start + count;
        let mut cell = start;
        while cell < end {
            let (row, column) = (cell / columns, cell % columns);
            let mut run = (end - cell).min(columns - column);
            if column == 0 && end - cell >= columns {
                run = (end - cell) / columns * columns;
                let height = run as f64 / columns as f64 * cell_h;
                parts.push(format!(
                    r#"<rect x="{x:.2}" y="{:.2}" width="{w:.2}" height="{height:.2}" fill="{colour}"/>"#,
                    y + row as f64 * cell_h
                ));
            } else {
                parts.push(format!(
                    r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{cell_h:.2}" fill="{colour}"/>"#,
                    x + column as f64 * cell_w,
                    y + row as f64 * cell_h,
                    run as f64 * cell_w
                ));
            }
            cell += run;
        }
        start = end;
    }
    parts.push(format!(
        r#"<rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" fill="url(#g{index})"/>"#
    ));
    parts.push(format!(
        r#"<rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" fill="none" stroke="{BACKGROUND}" stroke-width="2"/>"#
    ));
    let done = buckets_done(buckets);
    if w > 70.0 && h > 30.0 {
        parts.push(text(x + 4.0, y + 14.0, name, 11, TEXT_COLOUR, true));
        parts.push(text(
            x + 4.0,
            y + 27.0,
            &format!("{} / {} functions", commas(done), commas(total)),
            10,
            TEXT_COLOUR,
            true,
        ));
    } else if w > 40.0 && h > 14.0 {
        parts.push(text(x + 3.0, y + 11.0, name, 9, TEXT_COLOUR, true));
    }
    parts
}

/// Renders the squarified function-level treemap SVG to `path`.
pub(crate) fn draw_treemap(path: &Path, rows: &[TreemapArea]) -> Result<(), String> {
    let mut sorted: Vec<&TreemapArea> = rows
        .iter()
        .filter(|row| buckets_total(&row.buckets) > 0)
        .collect();
    sorted.sort_by(|a, b| {
        buckets_total(&b.buckets)
            .cmp(&buckets_total(&a.buckets))
            .then(a.name.cmp(b.name))
    });
    let total: u64 = sorted.iter().map(|row| buckets_total(&row.buckets)).sum();
    let done: u64 = sorted.iter().map(|row| buckets_done(&row.buckets)).sum();
    let inner_w = PICTURE_WIDTH - 2.0 * MARGIN;
    let mut body = vec![text(
        MARGIN,
        MARGIN + 14.0,
        &format!(
            "Engine areas, one cell per function: {} / {} done",
            commas(done),
            commas(total)
        ),
        14,
        TEXT_COLOUR,
        false,
    )];
    let y = MARGIN + 22.0;
    let height = if total == 0 || inner_w <= 0.0 {
        0.0
    } else {
        total as f64 * CELL_AREA / inner_w
    };
    if total > 0 && height > 0.0 {
        let values: Vec<f64> = sorted
            .iter()
            .map(|row| buckets_total(&row.buckets) as f64)
            .collect();
        let rects = squarify(&values, MARGIN, y, inner_w, height);
        for (index, (row, rect)) in sorted.iter().zip(rects.iter()).enumerate() {
            body.extend(area_cells(row.name, &row.buckets, *rect, index));
        }
    }
    write_svg(path, y + height + MARGIN, &body)
}
