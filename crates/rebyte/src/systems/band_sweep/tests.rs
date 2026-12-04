//! Unit tests for band-sweep progress snapshots and table rendering.

use std::collections::BTreeSet;
use std::path::Path;

use super::progress_table::collect_snapshot_in;
use super::*;

const FIXTURE_BANDS: &str = r#"[
  {"id": "p1", "description": "Track P1 pilot area (uav, all < 1 kB)", "min_bytes": 0, "max_bytes": 1000, "all_engine": false, "areas": ["uav"]},
  {"id": "sub25", "description": "Tiny functions < 25 B", "min_bytes": 0, "max_bytes": 25, "all_engine": true, "areas": ["all-engine"]}
]"#;

fn write_fixture_manifest(root: &Path) {
    std::fs::create_dir_all(root).unwrap();
    crate::runtime::test_support::log_config(root, &[("size_bands.bands", FIXTURE_BANDS)]);
}

fn doc(area: &str, stem: &str, rows: &[(u64, u64, &str)]) -> rebyte_storage::UnitDoc {
    rebyte_storage::UnitDoc {
        area: area.to_string(),
        stem: stem.to_string(),
        class_name: stem.to_string(),
        rows: rows
            .iter()
            .map(|&(address, bytes, state)| rebyte_storage::FunctionRow {
                address,
                bytes,
                state: rebyte_storage::FunctionState::parse(state).expect("state"),
                source: if state == "open" {
                    String::new()
                } else {
                    format!("src/{area}/{stem}.cpp")
                },
                symbol: String::new(),
                flags: String::new(),
                waiver: Vec::new(),
                updated_at: 0,
            })
            .collect(),
    }
}

#[test]
fn snapshot_counts_bands_headers_and_overall() {
    let dir = tempfile::tempdir().unwrap();
    write_fixture_manifest(dir.path());
    let docs = vec![
        doc(
            "uav",
            "Drone",
            &[(0x140001000, 10, "open"), (0x140002000, 20, "identical")],
        ),
        doc(
            "render",
            "Thing",
            &[(0x140003000, 12, "open"), (0x140004000, 5000, "open")],
        ),
    ];
    let eng: BTreeSet<String> = ["render".to_string(), "uav".to_string()]
        .into_iter()
        .collect();
    let snap = collect_snapshot_in(&docs, dir.path(), dir.path(), &eng, &BTreeSet::new()).unwrap();
    assert_eq!(snap.overall_total, 4);
    assert_eq!(snap.overall_open, 3);
    assert_eq!(snap.overall_identical, 1);
    let p1 = snap.phases.iter().find(|bs| bs.id == "p1").unwrap();
    assert_eq!((p1.open, p1.done, p1.new_headers), (1, 1, 1));
    let sub25 = snap.phases.iter().find(|bs| bs.id == "sub25").unwrap();
    // Both areas' [0, 25) opens land here, each unit's missing header once.
    assert_eq!((sub25.open, sub25.new_headers), (2, 2));
    assert_eq!(snap.engine_areas, 2);
}

#[test]
fn skipped_functions_stay_out_of_bands_but_in_overall() {
    let dir = tempfile::tempdir().unwrap();
    write_fixture_manifest(dir.path());
    let docs = vec![doc("render", "Thing", &[(0x140001000, 10, "open")])];
    let eng: BTreeSet<String> = ["render".to_string()].into_iter().collect();
    let skipped: BTreeSet<u64> = [0x140001000].into_iter().collect();
    let snap = collect_snapshot_in(&docs, dir.path(), dir.path(), &eng, &skipped).unwrap();
    assert_eq!(snap.overall_total, 1);
    let sub25 = snap.phases.iter().find(|bs| bs.id == "sub25").unwrap();
    assert_eq!((sub25.open, sub25.done), (0, 0));
}

#[test]
fn table_marks_phases_totals_and_description_column() {
    let configured = crate::runtime::test_support::config(&[("size_bands.bands", FIXTURE_BANDS)])
        .size_bands
        .bands;
    let snap = Snapshot {
        checkout: "main".to_string(),
        phases: configured
            .iter()
            .map(|band| BandStats {
                id: band.id.clone(),
                band: format!("[{}, {})", band.min_bytes, band.max_bytes),
                desc: band.description.clone(),
                all_engine: band.all_engine,
                open: 7,
                done: 3,
                lo: band.min_bytes,
                hi: band.max_bytes,
                est_usd: 1.5,
                pct: 30.0,
                ..BandStats::default()
            })
            .collect(),
        engine_areas: 71,
        ..Snapshot::default()
    };
    let table = render_table(&snap);
    let lines: Vec<&str> = table.lines().collect();
    assert!(lines[0].starts_with("Active checkout: main | Engine sweep scope: 71 areas"));
    assert!(lines[2].contains("Phase") && lines[2].ends_with("Description"));
    assert_eq!(lines[3], "-".repeat(104));
    assert_eq!(lines.len(), 4 + configured.len() + 2);
    assert!(lines[4].starts_with("p1 "));
    assert!(lines[4].contains("Track P1 pilot area"));
    assert!(lines[lines.len() - 1].starts_with("P2 TOTAL"));
    assert!(lines[lines.len() - 1].contains("All 71 engine areas < 1,000 B"));
}

#[test]
fn parked_functions_count_as_parked_not_open_or_done() {
    let dir = tempfile::tempdir().unwrap();
    let docs = vec![doc(
        "uav",
        "Drone",
        &[
            (0x140001000, 10, "parked"),
            (0x140002000, 12, "open"),
            (0x140003000, 14, "open"),
            (0x140004000, 5000, "parked"),
        ],
    )];
    let eng: BTreeSet<String> = ["uav".to_string()].into_iter().collect();
    let wt_dir = dir.path().join(".worktrees").join("ai");
    write_fixture_manifest(&wt_dir);
    let snap = collect_snapshot_in(&docs, &wt_dir, dir.path(), &eng, &BTreeSet::new()).unwrap();
    assert_eq!(snap.checkout, "ai");
    assert_eq!(snap.overall_total, 4);
    assert_eq!(snap.overall_parked, 2);
    assert_eq!(snap.overall_open, 2);
    assert_eq!(snap.overall_identical, 0);
    assert_eq!(snap.overall_equivalent, 0);
    let p1 = snap.phases.iter().find(|bs| bs.id == "p1").unwrap();
    // Both open rows share one missing header (`uav/Drone`), counted once in `p1` and once in `sub25`.
    assert_eq!((p1.open, p1.done, p1.parked, p1.new_headers), (2, 0, 1, 1));
    let sub25 = snap.phases.iter().find(|bs| bs.id == "sub25").unwrap();
    assert_eq!(
        (sub25.open, sub25.done, sub25.parked, sub25.new_headers),
        (2, 0, 1, 1)
    );
}

#[test]
fn table_renders_dynamic_engine_area_count() {
    let snap = Snapshot {
        checkout: "ai".to_string(),
        engine_areas: 42,
        ..Snapshot::default()
    };
    let table = render_table(&snap);
    assert!(table.contains("Active checkout: ai | Engine sweep scope: 42 areas"));
    assert!(table.contains("All 42 engine areas < 1,000 B"));
}
