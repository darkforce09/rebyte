//! Draws the layered engine-area checklist (`status-checklist.svg`).

use std::path::Path;

use super::primitives::*;
use super::style::*;

/// One row of the checklist, in the roadmap's order.
pub(crate) struct ChecklistRow<'a> {
    pub(crate) name: &'a str,
    pub(crate) layer: &'a str,
    /// Who claimed the area, "" when unclaimed (already shortened for display).
    pub(crate) claim: &'a str,
    pub(crate) buckets: [u64; 5],
    pub(crate) bytes_done: u64,
    pub(crate) bytes_total: u64,
}

/// How many unfinished, unclaimed rows carry the "next" mark.
pub(super) const NEXT_COUNT: usize = 3;

pub(super) fn buckets_done(buckets: &[u64; 5]) -> u64 {
    buckets[0] + buckets[1]
}

pub(super) fn buckets_total(buckets: &[u64; 5]) -> u64 {
    buckets.iter().sum()
}

pub(super) fn buckets_finished(buckets: &[u64; 5]) -> bool {
    buckets[2] == 0 && buckets[3] == 0 && buckets[4] == 0
}

/// Renders the engine-area checklist SVG to `path`.
pub(crate) fn draw_checklist(path: &Path, rows: &[ChecklistRow]) -> Result<(), String> {
    let finished: std::collections::BTreeSet<&str> = rows
        .iter()
        .filter(|row| buckets_finished(&row.buckets))
        .map(|row| row.name)
        .collect();
    let marked: std::collections::BTreeSet<&str> = rows
        .iter()
        .filter(|row| !finished.contains(row.name) && row.claim.is_empty())
        .take(NEXT_COUNT)
        .map(|row| row.name)
        .collect();
    let all_done: u64 = rows.iter().map(|row| buckets_done(&row.buckets)).sum();
    let all_total: u64 = rows.iter().map(|row| buckets_total(&row.buckets)).sum();

    let mut body = Vec::new();
    let mut y = 40.0;
    body.push(label(
        LEFT_EDGE,
        y,
        "Engine areas",
        22.0,
        TEXT_COLOUR,
        "start",
        600,
    ));
    body.push(label(
        RIGHT_EDGE,
        y,
        &format!(
            "{} / {} functions done · {} · {} of {} areas finished",
            commas(all_done),
            commas(all_total),
            percent(all_done, all_total),
            finished.len(),
            rows.len()
        ),
        14.0,
        SOFT_TEXT,
        "end",
        400,
    ));
    y += 30.0;
    body.extend(legend(
        LEFT_EDGE,
        y,
        &[
            (ACCEPTED_COLOUR, "accepted"),
            (LIBRARY_COLOUR, "library"),
            (REVIEW_COLOUR, "review"),
            (PARKED_COLOUR, "parked"),
            (OPEN_COLOUR, "open"),
        ],
        "the first three unfinished areas nobody has claimed",
    ));
    y += 30.0;
    for (x, name, anchor) in [
        (NAME_X, "area", "start"),
        (BAR_X, "progress", "start"),
        (COUNT_END, "functions done / total", "end"),
        (BYTES_END, "bytes done", "end"),
        (CLAIM_X, "claimed by", "start"),
    ] {
        body.push(label(x, y, name, 11.0, MUTED_COLOUR, anchor, 400));
    }
    y += 8.0;
    body.push(rule(y));

    let mut layers: Vec<&str> = Vec::new();
    for row in rows {
        if !layers.contains(&row.layer) {
            layers.push(row.layer);
        }
    }
    for layer in layers {
        let items: Vec<&ChecklistRow> = rows.iter().filter(|row| row.layer == layer).collect();
        let layer_done: u64 = items.iter().map(|row| buckets_done(&row.buckets)).sum();
        let layer_total: u64 = items.iter().map(|row| buckets_total(&row.buckets)).sum();
        let layer_finished = items
            .iter()
            .filter(|row| finished.contains(row.name))
            .count();
        y += 34.0;
        body.push(label(LEFT_EDGE, y, layer, 15.0, TEXT_COLOUR, "start", 600));
        body.push(label(
            COUNT_END,
            y,
            &format!("{} / {}", commas(layer_done), commas(layer_total)),
            13.0,
            TEXT_COLOUR,
            "end",
            600,
        ));
        body.push(label(
            PERCENT_END,
            y,
            &percent(layer_done, layer_total),
            13.0,
            TEXT_COLOUR,
            "end",
            600,
        ));
        body.push(label(
            BYTES_X,
            y,
            &format!(
                "{} of {} {} finished",
                layer_finished,
                items.len(),
                if items.len() == 1 { "area" } else { "areas" }
            ),
            12.5,
            MUTED_COLOUR,
            "start",
            400,
        ));
        y += 8.0;
        body.push(rule(y));
        y += 3.0;
        for row in items {
            let total = buckets_total(&row.buckets);
            let done = buckets_done(&row.buckets);
            let is_finished = finished.contains(row.name);
            body.extend(tick_box(BOX_X, y + 4.0, is_finished));
            body.push(label(
                NAME_X,
                y + 15.5,
                row.name,
                13.0,
                if is_finished {
                    MUTED_COLOUR
                } else {
                    TEXT_COLOUR
                },
                "start",
                400,
            ));
            if marked.contains(row.name) {
                body.extend(next_mark(NEXT_X, y + 3.5));
            }
            body.extend(bar(BAR_X, y + 6.0, BAR_W, &row.buckets));
            let number_colour = if is_finished { MUTED_COLOUR } else { SOFT_TEXT };
            body.push(label(
                COUNT_END,
                y + 15.5,
                &format!("{} / {}", commas(done), commas(total)),
                12.5,
                number_colour,
                "end",
                400,
            ));
            body.push(label(
                PERCENT_END,
                y + 15.5,
                &percent(done, total),
                12.5,
                if is_finished {
                    MUTED_COLOUR
                } else {
                    TEXT_COLOUR
                },
                "end",
                400,
            ));
            body.push(label(
                BYTES_END,
                y + 15.5,
                &percent(row.bytes_done, row.bytes_total),
                12.5,
                if is_finished {
                    MUTED_COLOUR
                } else {
                    TEXT_COLOUR
                },
                "end",
                400,
            ));
            if !row.claim.is_empty() {
                body.push(label(
                    CLAIM_X,
                    y + 15.5,
                    row.claim,
                    12.5,
                    number_colour,
                    "start",
                    400,
                ));
            }
            y += ROW_H;
        }
    }
    write_svg(path, y + 20.0, &body)
}
