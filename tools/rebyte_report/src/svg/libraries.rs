//! Draws the Track L libraries status image (`status-libraries.svg`).

use std::path::Path;

use super::checklist::NEXT_COUNT;
use super::primitives::*;
use super::style::*;

/// One row of the libraries picture, in the roadmap's order.
pub(crate) struct LibraryRow<'a> {
    pub(crate) name: &'a str,
    /// Library method (`compiler objects`, `public source`, or `no source`).
    pub(crate) method: &'a str,
    pub(crate) claim: &'a str,
    pub(crate) done: u64,
    pub(crate) total: u64,
}

/// (method, group title, what takes its place).
const METHOD_GROUPS: [(&str, &str, &str); 3] = [
    (
        "compiler objects",
        "Compiler objects · the compiler's own objects",
        "compiler objects",
    ),
    (
        "public source",
        "Public source · built with the game's compiler",
        "public source",
    ),
    (
        "no source",
        "No source · worked as an ordinary area",
        "ordinary area",
    ),
];

/// Renders the Track L libraries SVG to `path`.
pub(crate) fn draw_libraries(
    path: &Path,
    rows: &[LibraryRow],
    footnote: &str,
) -> Result<(), String> {
    use std::collections::BTreeSet;
    let in_place: BTreeSet<&str> = rows
        .iter()
        .filter(|row| row.done == row.total)
        .map(|row| row.name)
        .collect();
    let marked: BTreeSet<&str> = rows
        .iter()
        .filter(|row| !in_place.contains(row.name) && row.claim.is_empty())
        .take(NEXT_COUNT)
        .map(|row| row.name)
        .collect();

    let mut body = Vec::new();
    let mut y = 40.0;
    body.push(label(
        LEFT_EDGE,
        y,
        "Libraries",
        22.0,
        TEXT_COLOUR,
        "start",
        600,
    ));
    body.push(label(
        RIGHT_EDGE,
        y,
        &format!("{} of {} in place", in_place.len(), rows.len()),
        14.0,
        SOFT_TEXT,
        "end",
        400,
    ));
    y += 30.0;
    body.extend(legend(
        LEFT_EDGE,
        y,
        &[(ACCEPTED_COLOUR, "in place")],
        "the first three of the roadmap's list nobody has claimed",
    ));
    y += 30.0;
    for (x, name) in [
        (NAME_X, "library"),
        (USES_X, "what takes its place"),
        (STATE_X, "state"),
        (LIBRARY_CLAIM_X, "claimed by"),
    ] {
        body.push(label(x, y, name, 11.0, MUTED_COLOUR, "start", 400));
    }
    y += 8.0;
    body.push(rule(y));

    for (method, title, uses) in METHOD_GROUPS {
        let group: Vec<&LibraryRow> = rows.iter().filter(|row| row.method == method).collect();
        if group.is_empty() {
            continue;
        }
        let placed = group
            .iter()
            .filter(|row| in_place.contains(row.name))
            .count();
        y += 34.0;
        body.push(label(LEFT_EDGE, y, title, 15.0, TEXT_COLOUR, "start", 600));
        body.push(label(
            STATE_X,
            y,
            &format!("{placed} of {} in place", group.len()),
            12.5,
            MUTED_COLOUR,
            "start",
            400,
        ));
        y += 8.0;
        body.push(rule(y));
        y += 3.0;
        for row in group {
            let is_placed = in_place.contains(row.name);
            body.extend(tick_box(BOX_X, y + 4.0, is_placed));
            body.push(label(
                NAME_X,
                y + 15.5,
                row.name,
                13.0,
                if is_placed { MUTED_COLOUR } else { TEXT_COLOUR },
                "start",
                400,
            ));
            body.push(label(
                ARROW_X,
                y + 15.5,
                "→",
                12.5,
                MUTED_COLOUR,
                "start",
                400,
            ));
            body.push(label(
                USES_X,
                y + 15.5,
                uses,
                12.0,
                if is_placed { MUTED_COLOUR } else { SOFT_TEXT },
                "start",
                400,
            ));
            let (state, colour) = if is_placed {
                ("in place".to_string(), ACCEPTED_COLOUR)
            } else {
                (
                    format!("{} / {}", commas(row.done), commas(row.total)),
                    TEXT_COLOUR,
                )
            };
            body.push(label(STATE_X, y + 15.5, &state, 12.5, colour, "start", 400));
            if !row.claim.is_empty() {
                body.push(label(
                    LIBRARY_CLAIM_X,
                    y + 15.5,
                    row.claim,
                    12.5,
                    SOFT_TEXT,
                    "start",
                    400,
                ));
            } else if marked.contains(row.name) {
                body.extend(next_mark(LIBRARY_CLAIM_X, y + 3.5));
            }
            y += ROW_H;
        }
    }
    y += 30.0;
    let first_note = if footnote.is_empty() {
        "In place is computed from the unit states in rebyte.db: every function identical, equivalent, generated or library."
    } else {
        footnote
    };
    for note in [
        first_note,
        "Compiler objects matches the pinned compiler's objects; Public source builds with the game's compiler; No source works the area as an ordinary area.",
    ] {
        body.push(label(LEFT_EDGE, y, note, 12.0, MUTED_COLOUR, "start", 400));
        y += 17.0;
    }
    write_svg(path, y + 3.0, &body)
}
