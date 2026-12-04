use std::collections::{BTreeMap, BTreeSet};

use rebyte_storage::{ClaimRecord, Database};

use crate::domain::units::{
    FREE, FunctionState, UnitFile, UnitFunction, blocked_areas_from_claims, engine_areas_filtered,
    from_unit_doc, skip_sweep_areas_for,
};
use crate::resources::project::{ProjectConfig, area_claim_owner, load_for_or_default};

use super::fixtures::log_config_fixture;

#[test]
fn unit_and_sqlite_round_trip_preserves_every_field() {
    let dir = tempfile::tempdir().unwrap();
    let mut unit = UnitFile {
        area: "render".to_string(),
        stem: "Thing".to_string(),
        name: "Thing<int>".to_string(),
        rows: vec![
            UnitFunction {
                address: 0x1413ac200,
                bytes: 236,
                state: FunctionState::Equivalent,
                source: "src/render/Thing.cpp".to_string(),
                waiver: vec![0x1413aca67, 0x1413aca6b],
                ..UnitFunction::default()
            },
            UnitFunction {
                address: 0x1413ab900,
                bytes: 158,
                state: FunctionState::Open,
                symbol: "??_GThing@@UEAAPEAXI@Z".to_string(),
                ..UnitFunction::default()
            },
        ],
    };
    unit.sort_rows();
    assert_eq!(
        (unit.name.as_str(), unit.area.as_str(), unit.stem.as_str()),
        ("Thing<int>", "render", "Thing")
    );
    let addresses: Vec<u64> = unit.rows.iter().map(|row| row.address).collect();
    assert_eq!(addresses, vec![0x1413ab900, 0x1413ac200]);
    assert_eq!(
        unit.row(0x1413ab900).unwrap().symbol,
        "??_GThing@@UEAAPEAXI@Z"
    );
    assert_eq!(
        unit.row(0x1413ac200).unwrap().waiver,
        vec![0x1413aca67, 0x1413aca6b]
    );
    assert!(unit.row(0x140000000).is_none());
    assert_eq!(
        unit.source_path(dir.path()),
        dir.path()
            .join("engine")
            .join("src")
            .join("render")
            .join("Thing.cpp")
    );
    assert_eq!(
        unit.header_path(dir.path()),
        dir.path()
            .join("engine")
            .join("include")
            .join("render")
            .join("Thing.h")
    );

    // Save into SQLite `rebyte.db` with `dirty_export = true` and read back cleanly.
    let db = Database::open_in_memory().unwrap();
    let mut edited = unit.clone();
    edited.row_mut(0x1413ab900).unwrap().state = FunctionState::Review;
    crate::units::save_unit_in_db(&edited, &db, "main", true).unwrap();
    assert_eq!(db.units().list_dirty("main").unwrap().len(), 1);
    let loaded = from_unit_doc(
        db.units()
            .load_doc("main", "render", "Thing")
            .unwrap()
            .unwrap(),
    );
    assert_eq!(
        loaded.row(0x1413ab900).unwrap().state,
        FunctionState::Review
    );
    assert_eq!(loaded.name, "Thing<int>");
    assert_eq!(
        loaded.row(0x1413ac200).unwrap().waiver,
        vec![0x1413aca67, 0x1413aca6b]
    );
}

#[test]
fn sort_rows_enables_binary_search_and_free_prefix_detection() {
    assert_eq!(UnitFunction::default().state, FunctionState::Open);
    let mut unit = UnitFile {
        area: "core".to_string(),
        stem: format!("{FREE}140001000"),
        name: format!("{FREE}140001000"),
        rows: vec![
            UnitFunction::new(0x140003000, 30, FunctionState::Identical),
            UnitFunction::new(0x140001000, 10, FunctionState::Open),
            UnitFunction::new(0x140002000, 20, FunctionState::Equivalent),
        ],
    };
    assert!(unit.free());
    unit.sort_rows();
    assert_eq!(unit.row(0x140001000).unwrap().bytes, 10);
    assert_eq!(unit.row(0x140002000).unwrap().bytes, 20);
    assert_eq!(unit.row(0x140003000).unwrap().bytes, 30);
    assert!(unit.row(0x140002500).is_none());

    unit.row_mut(0x140002000).unwrap().state = FunctionState::Parked;
    assert_eq!(unit.row(0x140002000).unwrap().state, FunctionState::Parked);
}

#[test]
fn db_find_distinguishes_area_class_and_case() {
    let loaded: Vec<UnitFile> = [("Building", 0x140001000), ("Church", 0x140002000)]
        .into_iter()
        .map(|(class, address)| UnitFile {
            area: "building".to_string(),
            stem: class.to_string(),
            name: class.to_string(),
            rows: vec![UnitFunction::new(address, 5, FunctionState::Open)],
        })
        .collect();
    let pair = |area: &str, stem: &str| (area.to_string(), stem.to_string());

    let db = Database::open_in_memory().unwrap();
    for unit in &loaded {
        crate::units::save_unit_in_db(unit, &db, "main", false).unwrap();
    }
    let doc_stems = |docs: Vec<rebyte_storage::UnitDoc>| -> Vec<(String, String)> {
        docs.into_iter().map(|d| (d.area, d.stem)).collect()
    };
    assert_eq!(
        doc_stems(db.units().find("main", "building").unwrap()),
        vec![pair("building", "Building"), pair("building", "Church")]
    );
    assert_eq!(
        doc_stems(db.units().find("main", "Building").unwrap()),
        vec![pair("building", "Building")]
    );
    assert!(db.units().find("main", "BUILDING").unwrap().is_empty());
    assert_eq!(
        doc_stems(
            db.units()
                .load_docs_for_areas("main", &["building"])
                .unwrap()
        ),
        vec![pair("building", "Building"), pair("building", "Church")]
    );
}

#[test]
fn sweep_scope_skips_libraries_and_deferred_from_project_manifest() {
    let dir = tempfile::tempdir().unwrap();
    // Without a configuration the project is a minimal empty ProjectConfig (no hardcoded game areas).
    assert!(skip_sweep_areas_for(dir.path()).is_empty());
    assert!(load_for_or_default(dir.path()).areas.libraries.is_empty());

    log_config_fixture(
        dir.path(),
        &[
            (
                "areas.libraries",
                r#"[{"name": "cpp-runtime", "method": "compiler objects"},
                    {"name": "freeimage", "method": "public source"}]"#,
            ),
            ("areas.deferred", r#"["battleye"]"#),
        ],
    );
    let skip = skip_sweep_areas_for(dir.path());
    assert!(skip.contains("battleye"));
    assert!(skip.contains("cpp-runtime"));
    assert!(skip.contains("freeimage"));
    let all = vec![
        "battleye".to_string(),
        "cpp-runtime".to_string(),
        "render".to_string(),
    ];
    let engine = engine_areas_filtered(&all, &skip, &BTreeMap::new());
    assert_eq!(engine, vec!["render".to_string()]);
}

#[test]
fn blocked_areas_from_claims_respects_owner_and_deferred() {
    let claim = |area: &str, max_bytes: u64, owner: &str, status: &str, note: &str| ClaimRecord {
        area: area.to_string(),
        min_bytes: 0,
        max_bytes,
        owner: owner.to_string(),
        status: status.to_string(),
        note: note.to_string(),
    };
    let claims = vec![
        claim("hovercraftx", 999_999, "Sam", "active", "area claim"),
        claim("camera", 999_999, "David", "active", "entity-families"),
        claim("battleye", 999_999, "Sam", "deferred", "anti-cheat"),
        claim("car", 50, "David", "active", "narrow band sweep"),
        claim("*", 25, "Sam", "active", "wildcard sweep"),
    ];
    assert_eq!(
        area_claim_owner(&claims, "hovercraftx").as_deref(),
        Some("Sam")
    );
    assert_eq!(
        area_claim_owner(&claims, "camera").as_deref(),
        Some("David")
    );
    assert_eq!(
        area_claim_owner(&claims, "battleye").as_deref(),
        Some("deferred")
    );
    assert_eq!(area_claim_owner(&claims, "car"), None);

    let sam = blocked_areas_from_claims(&claims, "Sam");
    let sam_set: BTreeSet<&str> = sam.keys().map(String::as_str).collect();
    assert_eq!(sam_set, ["battleye", "camera"].into_iter().collect());

    let david = blocked_areas_from_claims(&claims, "David");
    let david_set: BTreeSet<&str> = david.keys().map(String::as_str).collect();
    assert_eq!(david_set, ["battleye", "hovercraftx"].into_iter().collect());
}

#[test]
fn minimal_default_project_config_is_empty() {
    let empty = ProjectConfig::default();
    assert!(empty.areas.libraries.is_empty());
    assert!(empty.deferred_areas().is_empty());
    assert!(empty.areas.layers.is_empty());
    assert!(empty.size_bands.bands.is_empty());
    assert_eq!(empty.mem_alloc_hex_suffix(), None);
}
