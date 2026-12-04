//! Unit tests for status manifest checks, state counting, and SVG picture generation.

use rebyte_core::project::{ConfigKey, ProjectConfig};
use rebyte_core::units::{self, FunctionState};
use rebyte_storage::ClaimRecord;

use crate::report::{ListedItem, build_lists, check_lists, count, write_pictures};

fn fixture_manifest() -> ProjectConfig {
    let mut config = ProjectConfig::default();
    for (name, text) in [
        ("project.name", r#"a3-cpp"#),
        (
            "project.display_title",
            r#"Arma 3 2.22.0.154103 reconstructed in C++"#,
        ),
        (
            "areas.layers",
            r#"[{"id": "base", "areas": ["shared", "containers"]}, {"id": "data", "areas": ["files"]}]"#,
        ),
        (
            "areas.libraries",
            r#"[{"name": "zlib", "method": "public source"}, {"name": "cpp-runtime", "method": "compiler objects"}]"#,
        ),
        ("report.subtitle", r#"counted by rebyte-report"#),
        (
            "report.libraries_footnote",
            r#"In place is computed from the unit states in rebyte.db."#,
        ),
    ] {
        let key = ConfigKey::parse(name).expect("config key");
        key.apply(&mut config, &key.encode_text(text).expect("config value"))
            .expect("apply config");
    }
    config
}

fn fixture_claims() -> Vec<ClaimRecord> {
    vec![
        ClaimRecord {
            owner: "Sam".to_string(),
            area: "shared".to_string(),
            min_bytes: 0,
            max_bytes: 999_999,
            status: "active".to_string(),
            note: "base".to_string(),
        },
        ClaimRecord {
            owner: "Sam".to_string(),
            area: "files".to_string(),
            min_bytes: 0,
            max_bytes: 999_999,
            status: "deferred".to_string(),
            note: "deferred".to_string(),
        },
        ClaimRecord {
            owner: "David".to_string(),
            area: "zlib".to_string(),
            min_bytes: 0,
            max_bytes: 999_999,
            status: "active".to_string(),
            note: "lib".to_string(),
        },
    ]
}

fn unit(area: &str, rows: &[(&str, u64)]) -> units::UnitFile {
    units::UnitFile {
        area: area.to_string(),
        stem: "Thing".to_string(),
        name: "Thing".to_string(),
        rows: rows
            .iter()
            .enumerate()
            .map(|(index, (state, bytes))| units::UnitFunction {
                address: 0x140001000 + index as u64 * 0x10,
                bytes: *bytes,
                state: FunctionState::parse(state).expect("valid test state"),
                ..units::UnitFunction::default()
            })
            .collect(),
    }
}

#[test]
fn build_lists_maps_layers_claims_and_methods_from_manifest() {
    let manifest = fixture_manifest();
    let claims = fixture_claims();
    let (areas, libraries) = build_lists(&manifest, &claims);
    let names: Vec<&str> = areas.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["shared", "containers", "files"]);
    assert_eq!(areas[0].claim, "Sam");
    assert_eq!(areas[0].layer, "base");
    assert_eq!(areas[1].claim, "");
    assert_eq!(areas[2].layer, "data");
    assert_eq!(areas[2].claim, "deferred");
    assert_eq!(libraries.len(), 2);
    assert_eq!(libraries[0].method, "public source");
    assert_eq!(libraries[0].claim, "David");
    assert_eq!(libraries[1].method, "compiler objects");
    assert_eq!(libraries[1].claim, "");
}

#[test]
fn counts_bucket_states_and_bytes() {
    let units = vec![unit(
        "shared",
        &[
            ("identical", 10),
            ("equivalent", 20),
            ("generated", 30),
            ("library", 40),
            ("review", 50),
            ("parked", 60),
            ("open", 70),
        ],
    )];
    let counts = count(&units);
    let shared = &counts["shared"];
    assert_eq!(shared.buckets(), [3, 1, 1, 1, 1], "{shared:?}");
    assert_eq!((shared.done(), shared.total()), (4, 7));
    assert!(!shared.finished());
    assert_eq!((shared.bytes_done, shared.bytes_total), (100, 280));
}

#[test]
fn lists_must_cover_the_units_on_the_right_list() {
    let units = vec![unit("shared", &[("open", 1)]), unit("zlib", &[("open", 1)])];
    let counts = count(&units);
    let mut manifest = ProjectConfig::default();
    let key = ConfigKey::AreasLayers;
    key.apply(
        &mut manifest,
        &key.encode_text(r#"[{"id": "base", "areas": ["shared"]}]"#)
            .unwrap(),
    )
    .unwrap();
    let mut problems = Vec::new();
    check_lists(&counts, &manifest, &mut problems);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("missing") && problems[0].contains("zlib"));
}

#[test]
fn pictures_draw_fixture_counts() {
    let units = vec![
        unit("shared", &[("equivalent", 10), ("open", 90)]),
        unit("zlib", &[("library", 5), ("library", 5)]),
    ];
    let counts = count(&units);
    let manifest = fixture_manifest();
    let (all_areas, all_libs) = build_lists(&manifest, &fixture_claims());
    let dir = tempfile::tempdir().unwrap();
    let areas: Vec<ListedItem> = all_areas
        .into_iter()
        .filter(|item| counts.contains_key(&item.name))
        .collect();
    let libraries: Vec<ListedItem> = all_libs
        .into_iter()
        .filter(|item| counts.contains_key(&item.name))
        .collect();
    write_pictures(dir.path(), &manifest, &counts, &areas, &libraries).unwrap();
    for picture in [
        "status-badges.svg",
        "status-checklist.svg",
        "status-libraries.svg",
        "status-treemap.svg",
    ] {
        assert!(dir.path().join(picture).is_file(), "{picture} missing");
    }
    let badges = std::fs::read_to_string(dir.path().join("status-badges.svg")).unwrap();
    assert!(badges.contains("3 / 4 done"), "{badges}");
    assert!(badges.contains("0 / 1 finished"), "{badges}");
    let checklist = std::fs::read_to_string(dir.path().join("status-checklist.svg")).unwrap();
    assert!(
        checklist.contains("shared") && checklist.contains("1 / 2"),
        "{checklist}"
    );
    assert!(checklist.contains(">Sam<"), "{checklist}");
    let libraries = std::fs::read_to_string(dir.path().join("status-libraries.svg")).unwrap();
    assert!(libraries.contains("1 of 1 in place"), "{libraries}");
    assert!(libraries.contains(">David<"), "{libraries}");
    let treemap = std::fs::read_to_string(dir.path().join("status-treemap.svg")).unwrap();
    assert!(
        treemap.contains("one cell per function: 1 / 2 done"),
        "{treemap}"
    );
}
