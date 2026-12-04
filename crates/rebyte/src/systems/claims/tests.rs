//! Unit tests for area/byte-band claims, overlap rules, and inventory rendering.

use std::collections::BTreeSet;

use super::*;
use rebyte_core::units;

fn claim(owner: &str, area: &str, lo: u64, hi: u64, status: &str, note: &str) -> ClaimRow {
    ClaimRow {
        owner: owner.to_string(),
        area: area.to_string(),
        min_bytes: lo,
        max_bytes: hi,
        status: status.to_string(),
        note: note.to_string(),
    }
}

/// The `test_machine_readable_area_and_byte_band_claims` rows, with an
/// explicit engine set so the test never touches the live tree.
fn python_rows() -> Vec<ClaimRow> {
    vec![
        claim("Sam", "all-engine", 0, 25, "active", "sub25"),
        claim("David", "camera", 25, 1000, "active", "cam"),
        claim("deferred", "battleye", 0, 999999, "deferred", ""),
    ]
}

/// Makes this test thread's active project defer `battleye` and treat `botan`, `clipper2` and
/// `cpp-runtime` as libraries.
fn use_fixture_project() {
    rebyte_core::project::set_thread_active(Some(crate::runtime::test_support::config(&[
        ("areas.deferred", r#"["battleye"]"#),
        (
            "areas.libraries",
            r#"[{"name": "botan", "method": "public source"},
                {"name": "clipper2", "method": "public source"},
                {"name": "cpp-runtime", "method": "compiler objects"}]"#,
        ),
    ])));
}

fn engine_of(areas: &[&str]) -> BTreeSet<String> {
    use_fixture_project();
    engine_set(&areas.iter().map(ToString::to_string).collect::<Vec<_>>())
}

#[test]
fn blocker_matrix_matches_python_claims_test() {
    let rows = python_rows();
    let engine = engine_of(&["battleye", "camera", "car", "cpp-runtime"]);
    // Sam can work camera [0, 25), blocked on camera [25, 1000).
    assert_eq!(blocker_for_rows("camera", 12, "Sam", &rows, &engine), "");
    assert!(blocker_for_rows("camera", 48, "Sam", &rows, &engine).contains("David"));
    // David is blocked on camera [0, 25), free on camera [25, 1000) and car.
    assert!(blocker_for_rows("camera", 12, "David", &rows, &engine).contains("Sam"));
    assert_eq!(blocker_for_rows("camera", 48, "David", &rows, &engine), "");
    assert_eq!(blocker_for_rows("car", 100, "David", &rows, &engine), "");
    // Overlapping claim check catches clash on [0, 50), allows [25, 1000) on car.
    assert!(!conflicts_for_rows("David", "car", 0, 50, &rows, &engine).is_empty());
    assert!(conflicts_for_rows("David", "car", 25, 1000, &rows, &engine).is_empty());
}

#[test]
fn deferred_claims_block_everyone_with_deferred() {
    let rows = vec![claim("deferred", "battleye", 0, 999999, "deferred", "")];
    let engine = engine_of(&["battleye", "camera"]);
    assert_eq!(
        claim_owner_of_rows("battleye", 10, &rows, &engine),
        "deferred"
    );
    assert_eq!(
        blocker_for_rows("battleye", 10, "Sam", &rows, &engine),
        "deferred"
    );
    // A deferred-status row owned by a person still reports deferred.
    let rows = vec![claim("Sam", "camera", 0, 25, "deferred", "parked")];
    assert_eq!(
        claim_owner_of_rows("camera", 10, &rows, &engine),
        "deferred"
    );
    // ... and still conflicts with that same owner's new claim.
    assert_eq!(
        conflicts_for_rows("Sam", "camera", 0, 25, &rows, &engine).len(),
        1
    );
}

#[test]
fn wildcard_covers_engine_areas_only() {
    let rows = vec![claim("Sam", "all-engine", 0, 25, "active", "sub25")];
    let engine = engine_of(&["battleye", "camera", "cpp-runtime"]);
    assert_eq!(claim_owner_of_rows("camera", 10, &rows, &engine), "Sam");
    assert_eq!(claim_owner_of_rows("battleye", 10, &rows, &engine), "");
    assert_eq!(claim_owner_of_rows("cpp-runtime", 10, &rows, &engine), "");
    // Specific claims beat the wildcard, in file order.
    let rows = vec![
        claim("Sam", "all-engine", 0, 1000, "active", "sweep"),
        claim("David", "camera", 0, 1000, "active", "cam"),
    ];
    assert_eq!(claim_owner_of_rows("camera", 10, &rows, &engine), "David");
}

#[test]
fn conflicts_treat_wildcard_both_ways() {
    let rows = vec![claim("David", "camera", 0, 1000, "active", "cam")];
    let engine = engine_of(&["camera", "car"]);
    // An all-engine claim clashes with an engine area's claim and vice versa.
    assert_eq!(
        conflicts_for_rows("Sam", "all-engine", 0, 1000, &rows, &engine).len(),
        1
    );
    let rows = vec![claim("Sam", "all-engine", 0, 1000, "active", "sweep")];
    assert_eq!(
        conflicts_for_rows("David", "camera", 0, 1000, &rows, &engine).len(),
        1
    );
    // Same owner, active: no conflict with self.
    assert!(conflicts_for_rows("Sam", "car", 0, 1000, &rows, &engine).is_empty());
    // Non-overlapping bands never conflict.
    assert!(conflicts_for_rows("David", "camera", 1000, 2000, &rows, &engine).is_empty());
}

#[test]
fn same_area_other_bands_warns_only_on_active_overlap_free_bands() {
    let rows = vec![
        claim("David", "camera", 25, 1000, "active", "cam"),
        claim("David", "car", 0, 1000, "active", "car"),
        claim("Sam", "camera", 1000, 2000, "active", "mine"),
        claim("deferred", "camera", 2000, 3000, "deferred", ""),
    ];
    let engine = engine_of(&["camera", "car"]);
    let warnings = same_area_other_bands_rows("Sam", "camera", 0, 25, &rows, &engine);
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].area, "camera");
    assert_eq!(warnings[0].min_bytes, 25);
    // Overlapping bands are conflicts, not warnings.
    assert!(same_area_other_bands_rows("Sam", "camera", 0, 50, &rows, &engine).is_empty());
}

#[test]
fn claims_full_area_and_deferred_rows_cover_areas() {
    let rows = vec![
        claim("David", "camera", 0, 999_999, "active", "entity-families"),
        claim("Sam", "car", 0, 999_999, "deferred", "vendor"),
    ];
    let engine = engine_of(&["camera", "car"]);
    assert_eq!(claim_owner_of_rows("camera", 10, &rows, &engine), "David");
    assert_eq!(claim_owner_of_rows("car", 10, &rows, &engine), "deferred");
    assert_eq!(
        blocker_for_rows("car", 10, "Sam", &rows, &engine),
        "deferred"
    );
    assert_eq!(
        blocker_for_rows("camera", 10, "Sam", &rows, &engine),
        "claimed by David"
    );
}

#[test]
fn inventory_counts_match_python_on_synthetic_units() {
    let unit = |area: &str, name: &str, rows: Vec<units::UnitFunction>| units::UnitFile {
        area: area.to_string(),
        stem: name.to_string(),
        name: name.to_string(),
        rows,
    };
    let units = vec![
        // camera: open+claimed, open+unclaimed, done+claimed, out-of-band open.
        unit(
            "camera",
            "Cam",
            vec![
                units::UnitFunction::new(0x140001000, 10, units::FunctionState::Open),
                units::UnitFunction::new(0x140002000, 50, units::FunctionState::Open),
                units::UnitFunction::new(0x140003000, 60, units::FunctionState::Identical),
                units::UnitFunction::new(0x140004000, 5000, units::FunctionState::Open),
            ],
        ),
        // cpp-runtime is a library area: counted but never "unclaimed engine".
        unit(
            "cpp-runtime",
            "Lib",
            vec![units::UnitFunction::new(
                0x140005000,
                10,
                units::FunctionState::Open,
            )],
        ),
    ];
    let areas = vec!["camera".to_string(), "cpp-runtime".to_string()];
    let engine: BTreeSet<String> = ["camera".to_string()].into_iter().collect();
    let libraries: BTreeSet<String> = ["cpp-runtime".to_string()].into_iter().collect();
    let deferred = BTreeSet::new();
    let rows = vec![claim("Sam", "all-engine", 0, 25, "active", "sub25")];
    let inv = inventory_at(&InventoryInputs {
        units: &units,
        areas: &areas,
        lo: 0,
        hi: 1000,
        rows: &rows,
        engine: &engine,
        libraries: &libraries,
        deferred: &deferred,
        owner: "Sam",
    })
    .unwrap();
    assert_eq!(inv.owner, "Sam");
    assert_eq!(inv.band, [0, 1000]);
    let camera = inv
        .areas
        .iter()
        .find(|entry| entry.area == "camera")
        .unwrap();
    assert_eq!(camera.category, "engine");
    assert_eq!(camera.unclaimed_open, 1);
    assert_eq!(camera.claimed_open, 1);
    assert_eq!(camera.done, 1);
    assert_eq!(camera.total_in_band, 3);
    assert_eq!(camera.holders, vec!["Sam".to_string()]);
    assert_eq!(camera.claimed_bands, vec!["Sam[0,25)".to_string()]);
    let lib = inv
        .areas
        .iter()
        .find(|entry| entry.area == "cpp-runtime")
        .unwrap();
    assert_eq!(lib.category, "library");
    assert_eq!(lib.unclaimed_open, 1);
    assert_eq!(inv.unclaimed_engine_areas, 1);
    assert_eq!(inv.unclaimed_engine_functions, 1);
    // A fully covered band leaves nothing unclaimed.
    let rows = vec![claim("Sam", "all-engine", 0, 1000, "active", "all")];
    let inv = inventory_at(&InventoryInputs {
        units: &units,
        areas: &areas,
        lo: 0,
        hi: 1000,
        rows: &rows,
        engine: &engine,
        libraries: &libraries,
        deferred: &deferred,
        owner: "Sam",
    })
    .unwrap();
    assert_eq!(inv.unclaimed_engine_areas, 0);
    assert_eq!(inv.unclaimed_engine_functions, 0);
}

#[test]
fn table_render_matches_python_layout() {
    let inv = Inventory {
        owner: "Sam".to_string(),
        band: [0, 1000],
        claims: vec![claim("Sam", "all-engine", 0, 25, "active", "sub25")],
        unclaimed_engine_areas: 1,
        unclaimed_engine_functions: 1234,
        areas: vec![
            AreaEntry {
                area: "camera".to_string(),
                category: "engine".to_string(),
                unclaimed_open: 1234,
                claimed_open: 0,
                done: 5,
                total_in_band: 1239,
                holders: Vec::new(),
                claimed_bands: Vec::new(),
            },
            AreaEntry {
                area: "car".to_string(),
                category: "engine".to_string(),
                unclaimed_open: 0,
                claimed_open: 0,
                done: 7,
                total_in_band: 7,
                holders: vec!["David".to_string()],
                claimed_bands: vec!["David[0, 1000)".to_string()],
            },
        ],
    };
    use_fixture_project();
    let table = render_inventory(&inv, false, None);
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(
        lines[0],
        "Machine owner: Sam | Inspecting band: [0, 1000) B"
    );
    assert_eq!(lines[1], "");
    assert_eq!(lines[2], "=== 1. CLAIMED RANGES ===");
    assert_eq!(
        lines[3],
        "Owner       Area              Band (B)        Status      Note"
    );
    assert_eq!(lines[4], "-".repeat(76));
    assert_eq!(
        lines[5],
        "Sam         all-engine        [0, 25)         active      sub25"
    );
    assert_eq!(lines[6], "");
    assert_eq!(
        lines[7],
        "=== 2. UNCLAIMED ENGINE AREAS IN [0, 1000) B (1 areas, 1,234 unclaimed open functions) ==="
    );
    assert!(lines[10].starts_with("camera"));
    assert!(lines[10].contains("1,234"));
    assert_eq!(lines[11], "");
    assert!(
        lines[12].starts_with("Fully claimed / done engine areas in [0, 1000) B (1): car (David)")
    );
    assert_eq!(
        lines[13],
        "Skipped Track L1/L2 library areas (3): botan, clipper2, cpp-runtime"
    );
    assert!(table.ends_with('\n'));

    let free = render_inventory(&inv, true, None);
    assert!(free.starts_with("=== UNCLAIMED ENGINE AREAS IN [0, 1000) B"));
    assert!(!free.contains("CLAIMED RANGES"));
    assert!(!free.contains("Fully claimed"));
}

#[test]
fn free_json_filters_areas_but_keeps_global_totals() {
    let inv = Inventory {
        owner: String::new(),
        band: [0, 25],
        claims: Vec::new(),
        unclaimed_engine_areas: 1,
        unclaimed_engine_functions: 2,
        areas: vec![
            AreaEntry {
                area: "camera".to_string(),
                category: "engine".to_string(),
                unclaimed_open: 2,
                claimed_open: 0,
                done: 0,
                total_in_band: 2,
                holders: Vec::new(),
                claimed_bands: Vec::new(),
            },
            AreaEntry {
                area: "cpp-runtime".to_string(),
                category: "library".to_string(),
                unclaimed_open: 9,
                claimed_open: 0,
                done: 0,
                total_in_band: 9,
                holders: Vec::new(),
                claimed_bands: Vec::new(),
            },
        ],
    };
    let value: serde_json::Value =
        serde_json::from_str(&inventory_json(&inv, true).unwrap()).unwrap();
    assert_eq!(value["unclaimed_engine_areas"], 1);
    assert_eq!(value["unclaimed_engine_functions"], 2);
    assert_eq!(value["areas"].as_array().unwrap().len(), 1);
    assert_eq!(value["areas"][0]["area"], "camera");
    let value: serde_json::Value =
        serde_json::from_str(&inventory_json(&inv, false).unwrap()).unwrap();
    assert_eq!(value["areas"].as_array().unwrap().len(), 2);
}
