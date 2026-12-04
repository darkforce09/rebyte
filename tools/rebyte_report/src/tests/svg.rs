//! Unit tests for status SVG generation, bars, checklists, libraries, and treemap geometry.

use crate::svg::{
    ACCEPTED_COLOUR, ChecklistRow, LibraryRow, OPEN_COLOUR, TreemapArea, bar, commas,
    draw_checklist, draw_libraries, draw_treemap, escape, percent, squarify,
};

#[test]
fn numbers_format_like_the_ledger() {
    assert_eq!(commas(0), "0");
    assert_eq!(commas(999), "999");
    assert_eq!(commas(1000), "1,000");
    assert_eq!(commas(68_012), "68,012");
    assert_eq!(percent(0, 10), "0.0%");
    assert_eq!(percent(1, 3), "33.3%");
    assert_eq!(percent(999, 1000), "99.9%");
    assert_eq!(percent(1, 1), "100.0%");
    assert_eq!(escape("a&b<c>d"), "a&amp;b&lt;c&gt;d");
}

#[test]
fn bar_covers_the_done_share_and_leaves_open_as_track() {
    let parts = bar(100.0, 6.0, 100.0, &[1, 0, 0, 0, 1]);
    assert_eq!(parts.len(), 2);
    assert!(parts[1].contains("M100.00 6.00 H150.00"), "{parts:?}");
    let open = bar(100.0, 6.0, 100.0, &[0, 0, 0, 0, 5]);
    assert_eq!(open.len(), 1, "{open:?}");
}

fn checklist_fixture() -> Vec<ChecklistRow<'static>> {
    vec![
        ChecklistRow {
            name: "shared",
            layer: "base",
            claim: "Sam",
            buckets: [1, 0, 0, 0, 1],
            bytes_done: 10,
            bytes_total: 100,
        },
        ChecklistRow {
            name: "files",
            layer: "data",
            claim: "",
            buckets: [0, 0, 1, 0, 2],
            bytes_done: 0,
            bytes_total: 50,
        },
        ChecklistRow {
            name: "config",
            layer: "data",
            claim: "",
            buckets: [3, 0, 0, 0, 0],
            bytes_done: 30,
            bytes_total: 30,
        },
    ]
}

#[test]
fn checklist_marks_only_unfinished_unclaimed_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("status-checklist.svg");
    draw_checklist(&path, &checklist_fixture()).unwrap();
    let svg = std::fs::read_to_string(&path).unwrap();
    assert!(svg.contains("4 / 8 functions done"), "{svg}");
    assert!(svg.contains("1 of 3 areas finished"), "{svg}");
    // One "next" in the legend, one on `files`; `shared` is claimed, `config` done.
    assert_eq!(svg.matches(">next<").count(), 2, "{svg}");
    assert!(svg.contains("10.0%"), "{svg}");
    assert!(svg.ends_with("</svg>\n"), "{svg}");
}

#[test]
fn libraries_group_by_method_in_roadmap_order() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("status-libraries.svg");
    draw_libraries(
        &path,
        &[
            LibraryRow {
                name: "cpp-runtime",
                method: "compiler objects",
                claim: "",
                done: 0,
                total: 10,
            },
            LibraryRow {
                name: "zlib",
                method: "public source",
                claim: "David",
                done: 2,
                total: 2,
            },
        ],
        "",
    )
    .unwrap();
    let svg = std::fs::read_to_string(&path).unwrap();
    assert!(svg.contains("1 of 2 in place"), "{svg}");
    assert!(
        svg.find("Compiler objects ·").unwrap() < svg.find("Public source ·").unwrap(),
        "{svg}"
    );
    assert!(svg.contains("0 / 10"), "{svg}");
    assert_eq!(svg.matches(">next<").count(), 2, "{svg}");
}

#[test]
fn squarify_conserves_area() {
    let rects = squarify(&[6.0, 6.0, 4.0, 3.0, 2.0, 1.0], 0.0, 0.0, 100.0, 50.0);
    assert_eq!(rects.len(), 6);
    let area: f64 = rects.iter().map(|(_, _, w, h)| w * h).sum();
    assert!((area - 5000.0).abs() < 1e-6, "{area}");
}

#[test]
fn treemap_titles_and_sorts_largest_first() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("status-treemap.svg");
    draw_treemap(
        &path,
        &[
            TreemapArea {
                name: "tiny",
                buckets: [100, 0, 0, 0, 0],
            },
            TreemapArea {
                name: "big",
                buckets: [0, 0, 0, 0, 1000],
            },
        ],
    )
    .unwrap();
    let svg = std::fs::read_to_string(&path).unwrap();
    assert!(
        svg.contains("one cell per function: 100 / 1,100 done"),
        "{svg}"
    );
    // Largest first: `big`'s open cells come before `tiny`'s accepted ones.
    assert!(
        svg.find(OPEN_COLOUR).unwrap() < svg.find(ACCEPTED_COLOUR).unwrap(),
        "{svg}"
    );
}

#[test]
fn squarify_handles_zero_and_empty_inputs_without_nan() {
    assert!(squarify(&[], 0.0, 0.0, 100.0, 50.0).is_empty());
    assert!(squarify(&[0.0, 0.0], 0.0, 0.0, 100.0, 50.0).is_empty());
    assert!(squarify(&[5.0, 3.0], 0.0, 0.0, 0.0, 50.0).is_empty());
    assert!(squarify(&[5.0, 3.0], 0.0, 0.0, 100.0, 0.0).is_empty());
    let rects = squarify(&[10.0, 0.0], 0.0, 0.0, 100.0, 50.0);
    for (x, y, w, h) in rects {
        assert!(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite());
    }
}

#[test]
fn treemap_handles_zero_total_and_zero_bucket_areas() {
    let dir = tempfile::tempdir().unwrap();
    let empty_path = dir.path().join("empty.svg");
    draw_treemap(&empty_path, &[]).unwrap();
    let empty_svg = std::fs::read_to_string(&empty_path).unwrap();
    assert!(empty_svg.contains("0 / 0 done"), "{empty_svg}");
    assert!(!empty_svg.contains("NaN") && !empty_svg.contains("inf"));

    let zero_path = dir.path().join("zero.svg");
    draw_treemap(
        &zero_path,
        &[TreemapArea {
            name: "empty_area",
            buckets: [0, 0, 0, 0, 0],
        }],
    )
    .unwrap();
    let zero_svg = std::fs::read_to_string(&zero_path).unwrap();
    assert!(zero_svg.contains("0 / 0 done"), "{zero_svg}");
    assert!(!zero_svg.contains("NaN") && !zero_svg.contains("inf"));

    let mixed_path = dir.path().join("mixed.svg");
    draw_treemap(
        &mixed_path,
        &[
            TreemapArea {
                name: "empty_area",
                buckets: [0, 0, 0, 0, 0],
            },
            TreemapArea {
                name: "real_area",
                buckets: [2, 0, 0, 0, 3],
            },
        ],
    )
    .unwrap();
    let mixed_svg = std::fs::read_to_string(&mixed_path).unwrap();
    assert!(mixed_svg.contains("2 / 5 done"), "{mixed_svg}");
    assert!(!mixed_svg.contains("NaN") && !mixed_svg.contains("inf"));
}
