//! Unit tests for `verify` settlement, source block removal, and `--changed` path filtering.

use std::path::Path;

use super::settle::{head, option_number, settle_with_accept};
use super::source_block::code_only;
use super::*;
use crate::systems::verify::unit_check;
use rebyte_core::units as recipe;

#[test]
fn only_review_functions_settle_unasked() {
    assert_eq!(
        settle("review", "identical", false, false),
        Settle::Accept("identical")
    );
    assert_eq!(
        settle("review", "equivalent", false, false),
        Settle::Accept("equivalent")
    );
    assert_eq!(settle("review", "differs", false, false), Settle::Reopen);
    for verdict in ["not-covered", "no-build", "no-function", ""] {
        assert_eq!(
            settle("review", verdict, false, false),
            Settle::Keep,
            "{verdict}"
        );
    }
    for state in [
        "identical",
        "equivalent",
        "generated",
        "library",
        "open",
        "parked",
    ] {
        for verdict in [
            "identical",
            "equivalent",
            "not-covered",
            "differs",
            "no-build",
        ] {
            assert_eq!(
                settle(state, verdict, false, false),
                Settle::Keep,
                "{state} {verdict}"
            );
        }
    }
}

#[test]
fn a_check_that_ran_out_of_time_accepts_nothing() {
    assert_eq!(settle("review", "equivalent", true, false), Settle::Keep);
    // Identical bytes need no runs, and a difference found is a difference.
    assert_eq!(
        settle("review", "identical", true, false),
        Settle::Accept("identical")
    );
    assert_eq!(settle("review", "differs", true, false), Settle::Reopen);
}

#[test]
fn an_accepted_function_that_differs_reopens_only_when_named() {
    assert_eq!(settle("equivalent", "differs", false, true), Settle::Reopen);
    assert_eq!(settle("equivalent", "differs", false, false), Settle::Keep);
    // Naming one does nothing while it still passes or is not covered.
    for verdict in ["identical", "equivalent", "not-covered"] {
        assert_eq!(
            settle("equivalent", verdict, false, true),
            Settle::Keep,
            "{verdict}"
        );
    }
    // Byte-identical, generated and library functions are not `run`'s to rewrite.
    for state in ["identical", "generated", "library", "open"] {
        assert_eq!(
            settle(state, "differs", false, true),
            Settle::Keep,
            "{state}"
        );
    }
}

#[test]
fn a_named_function_of_a_unit_that_does_not_build_reopens() {
    for state in ["identical", "equivalent", "review"] {
        assert_eq!(
            settle(state, "no-build", false, true),
            Settle::Reopen,
            "{state}"
        );
        assert_eq!(
            settle(state, "no-build", false, false),
            Settle::Keep,
            "{state}"
        );
    }
    // Generated and library functions are not `run`'s to rewrite.
    for state in ["generated", "library", "open"] {
        assert_eq!(
            settle(state, "no-build", false, true),
            Settle::Keep,
            "{state}"
        );
    }
}

#[test]
fn a_named_no_function_row_reopens_cleanly() {
    for state in ["identical", "equivalent", "review"] {
        assert_eq!(
            settle(state, "no-function", false, true),
            Settle::Reopen,
            "{state}"
        );
        assert_eq!(
            settle(state, "no-function", false, false),
            Settle::Keep,
            "{state}"
        );
    }
    for state in ["generated", "library", "open", "parked"] {
        assert_eq!(
            settle(state, "no-function", false, true),
            Settle::Keep,
            "{state}"
        );
    }
}

#[test]
fn open_and_parked_functions_accept_only_when_named() {
    for state in ["open", "parked"] {
        assert_eq!(
            settle_with_accept(state, "identical", false, false, true),
            Settle::AcceptOpen("identical")
        );
        assert_eq!(
            settle_with_accept(state, "equivalent", false, false, true),
            Settle::AcceptOpen("equivalent")
        );
        assert_eq!(
            settle_with_accept(state, "not-covered", false, false, true),
            Settle::AcceptOpen("review")
        );
        assert_eq!(
            settle_with_accept(state, "equivalent", true, false, true),
            Settle::Keep
        );
        for verdict in ["differs", "no-build", "no-function", ""] {
            assert_eq!(
                settle_with_accept(state, verdict, false, false, true),
                Settle::Keep,
                "{state} {verdict}"
            );
        }
        assert_eq!(
            settle_with_accept(state, "equivalent", false, false, false),
            Settle::Keep
        );
    }
}

fn line(state: &str, verdict: &str, timed_out: bool) -> Line {
    Line {
        unit: "Thing".to_string(),
        address: 0x140001000,
        bytes: 300,
        state: state.to_string(),
        verdict: verdict.to_string(),
        detail: String::new(),
        holds: unit_check::holds(state, verdict),
        timed_out,
        settles: Settle::Keep,
    }
}

#[test]
fn only_a_function_broken_by_running_out_of_time_is_checked_again() {
    assert!(broken_by_time(&[
        line("equivalent", "equivalent", false),
        line("equivalent", "not-covered", true),
    ]));
    // Out of time but still holding its state, or broken with all runs done: no retry.
    assert!(!broken_by_time(&[line("review", "not-covered", true)]));
    assert!(!broken_by_time(&[line("equivalent", "equivalent", true)]));
    assert!(!broken_by_time(&[line("equivalent", "not-covered", false)]));
    assert!(!broken_by_time(&[line("equivalent", "differs", false)]));
    assert!(!broken_by_time(&[]));
}

const SOURCE: &str = "#include \"targets/Thing.h\"\n\n// ---- 0x140001000\nint FUN_140001000() { return 1; }\n\n// ---- 0x140002000\nint FUN_140002000()\n{\n  return 2;\n}\n\n// ---- 0x140003000\nint FUN_140003000() { return 3; }\n";

#[test]
fn a_block_leaves_the_source_and_the_rest_stays_as_run_wrote_it() {
    assert_eq!(
        without_block(SOURCE, 0x140002000).unwrap(),
        "#include \"targets/Thing.h\"\n\n// ---- 0x140001000\nint FUN_140001000() { return 1; }\n\n// ---- 0x140003000\nint FUN_140003000() { return 3; }\n"
    );
    assert_eq!(
        without_block(SOURCE, 0x140001000).unwrap(),
        "#include \"targets/Thing.h\"\n\n// ---- 0x140002000\nint FUN_140002000()\n{\n  return 2;\n}\n\n// ---- 0x140003000\nint FUN_140003000() { return 3; }\n"
    );
    assert_eq!(
        without_block(SOURCE, 0x140003000).unwrap(),
        "#include \"targets/Thing.h\"\n\n// ---- 0x140001000\nint FUN_140001000() { return 1; }\n\n// ---- 0x140002000\nint FUN_140002000()\n{\n  return 2;\n}\n"
    );
}

#[test]
fn the_last_block_leaves_only_the_include() {
    let only = "#include \"targets/free_1410258e0.h\"\n\n// ---- 0x1410258e0\nfloat FUN_1410258e0() { return 0.0f; }\n";
    assert_eq!(
        without_block(only, 0x1410258e0).unwrap(),
        "#include \"targets/free_1410258e0.h\"\n"
    );
}

#[test]
fn a_missing_marker_changes_nothing() {
    assert_eq!(without_block(SOURCE, 0x140004000), None);
    // A longer address that starts the same is another function.
    assert_eq!(without_block(SOURCE, 0x14000100), None);
    assert_eq!(without_block("", 0x140001000), None);
}

#[test]
fn a_marker_with_trailing_blanks_still_counts() {
    let text = "#include \"a/B.h\"\n\n// ---- 0x140001000  \nint FUN_140001000() { return 1; }\n";
    assert_eq!(
        without_block(text, 0x140001000).unwrap(),
        "#include \"a/B.h\"\n"
    );
}

const SHARED: &str = "#include \"car/free_140001000.h\"\n\n// ---- 0x140001000\n// ---- 0x140001000\nstruct FUN_140001000_Solver {\n  int e0; // 0x00 {\n};\n\nvoid FUN_140003000(FUN_140001000_Solver* s, unsigned int idx);\n\n// FUN_140001000(s, 1) moves one = entry.\nvoid FUN_140001000(FUN_140001000_Solver* s, unsigned int idx) {\n  if (idx == '}') {\n    FUN_140003000(s, idx); /* } */\n    return; // }\n  }\n  const char* text = \"}\";\n  s->e0 = text[0];\n}\n\n// ---- 0x140002000\nvoid FUN_140002000(FUN_140001000_Solver* s) {\n  FUN_140001000(s, 4);\n}\n";

#[test]
fn only_the_body_leaves_and_what_the_block_declares_stays() {
    assert_eq!(
        without_definition(SHARED, 0x140001000).unwrap(),
        (
            "#include \"car/free_140001000.h\"\n\n// ---- 0x140001000\n// ---- 0x140001000\nstruct FUN_140001000_Solver {\n  int e0; // 0x00 {\n};\n\nvoid FUN_140003000(FUN_140001000_Solver* s, unsigned int idx);\n\n// FUN_140001000(s, 1) moves one = entry.\nvoid FUN_140001000(FUN_140001000_Solver* s, unsigned int idx);\n\n// ---- 0x140002000\nvoid FUN_140002000(FUN_140001000_Solver* s) {\n  FUN_140001000(s, 4);\n}\n".to_string(),
            Reopened::Prototype
        )
    );
    // The last block's function, and one whose brace opens on its own line.
    assert_eq!(
        without_definition(SHARED, 0x140002000).unwrap(),
        (
            SHARED.replace(
                "void FUN_140002000(FUN_140001000_Solver* s) {\n  FUN_140001000(s, 4);\n}\n",
                "void FUN_140002000(FUN_140001000_Solver* s);\n"
            ),
            Reopened::Prototype
        )
    );
    assert_eq!(
        without_definition(SOURCE, 0x140002000).unwrap(),
        (
            SOURCE.replace(
                "int FUN_140002000()\n{\n  return 2;\n}\n",
                "int FUN_140002000();\n"
            ),
            Reopened::Prototype
        )
    );
}

const MEMBER: &str = "#include \"building/Thing.h\"\n\n// ---- 0x140001000\nstruct Buffer {\n  int count;\n};\n\nint FUN_140003000(Buffer* b);\n\n// Counts what the buffer holds: FUN_140001000() { is not code here.\nint Thing::FUN_140001000() {\n  Buffer b;\n  return FUN_140003000(&b);\n}\n\n// ---- 0x140002000\nint Thing::FUN_140002000() {\n  Buffer b;\n  return b.count;\n}\n";

#[test]
fn a_class_members_definition_leaves_whole_and_what_the_block_declares_stays() {
    // The class declares the member, so no prototype stays; its comment goes with it.
    assert_eq!(
        without_definition(MEMBER, 0x140001000).unwrap(),
        (
            "#include \"building/Thing.h\"\n\n// ---- 0x140001000\nstruct Buffer {\n  int count;\n};\n\nint FUN_140003000(Buffer* b);\n\n// ---- 0x140002000\nint Thing::FUN_140002000() {\n  Buffer b;\n  return b.count;\n}\n".to_string(),
            Reopened::Declarations
        )
    );
    // A definition that opens its block: the marker line stays.
    assert_eq!(
        without_definition(MEMBER, 0x140002000).unwrap(),
        (
            MEMBER.replace(
                "int Thing::FUN_140002000() {\n  Buffer b;\n  return b.count;\n}\n",
                ""
            ),
            Reopened::Declarations
        )
    );
    // What follows the definition in its block stays too.
    let text = "#include \"a/B.h\"\n\n// ---- 0x140001000\nint Outer::Thing::FUN_140001000(int a)\n{\n  return a;\n}\n\nstruct After {\n  int m;\n};\n";
    assert_eq!(
        without_definition(text, 0x140001000).unwrap(),
        (
            "#include \"a/B.h\"\n\n// ---- 0x140001000\n\nstruct After {\n  int m;\n};\n"
                .to_string(),
            Reopened::Declarations
        )
    );
}

#[test]
fn a_source_without_one_such_definition_has_none_to_take_out() {
    assert_eq!(without_definition(SOURCE, 0x140004000), None);
    for block in [
        // Declared only, or used only.
        "struct FUN_140001000_Solver { int e0; };\nint FUN_140001000();",
        "static int helper() { return FUN_140001000(); }",
        "int table[] = { FUN_140001000() };",
        "int first = FUN_140001000() ? Pair{1, 2}.a : 2;",
        // Not at the block's top level.
        "namespace {\nint FUN_140001000() { return 1; }\n}",
        // Two of them.
        "int FUN_140001000() { return 1; }\nint FUN_140001000(int a) { return a; }",
        "int Thing::FUN_140001000() { return 1; }\nint Thing::FUN_140001000(int a) { return a; }",
    ] {
        let text = format!("#include \"a/B.h\"\n\n// ---- 0x140001000\n{block}\n");
        assert_eq!(without_definition(&text, 0x140001000), None, "{block}");
    }
}

#[test]
fn comments_literals_and_directives_are_not_code() {
    let text = "#define OPEN { \\\n  {\nint a = 1'000; // {\nchar b = '{'; /* { */ const char* c = \"\\\"{\";\n";
    let code = String::from_utf8(code_only(text)).unwrap();
    assert_eq!(code.len(), text.len());
    assert_eq!(code.matches('\n').count(), text.matches('\n').count());
    assert!(!code.contains('{'), "{code}");
    assert!(code.contains("int a = 1'000;"), "{code}");
    assert!(
        code.contains("char b =") && code.contains("const char* c ="),
        "{code}"
    );
}

#[test]
fn head_keeps_the_start() {
    assert_eq!(head("abcdef", 3), "abc");
    assert_eq!(head("short", 160), "short");
}

#[test]
fn missing_numbers_print_as_dashes() {
    assert_eq!(option_number(None), "-");
    assert_eq!(option_number(Some(12)), "12");
}

#[test]
fn parse_porcelain_z_handles_renames_and_modified_paths() {
    let raw = b" M engine/src/car/Car.cpp\0R  engine/src/car/New.cpp\0engine/src/car/Old.cpp\0?? engine/src/uav/Foo.cpp\0";
    assert_eq!(
        parse_porcelain_z(raw),
        vec![
            "engine/src/car/Car.cpp".to_string(),
            "engine/src/car/New.cpp".to_string(),
            "engine/src/car/Old.cpp".to_string(),
            "engine/src/uav/Foo.cpp".to_string(),
        ]
    );
}

#[test]
fn filter_changed_units_tracks_direct_header_and_global_invalidations() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("engine/include/engine")).unwrap();
    std::fs::create_dir_all(root.join("engine/include/shared")).unwrap();
    std::fs::create_dir_all(root.join("engine/include/car")).unwrap();
    std::fs::create_dir_all(root.join("engine/src/shared")).unwrap();
    std::fs::create_dir_all(root.join("engine/src/car")).unwrap();
    std::fs::write(
        root.join("engine/include/engine/engine.h"),
        "struct E {};\n",
    )
    .unwrap();
    std::fs::write(
        root.join("engine/include/shared/Common.h"),
        "#include \"engine/engine.h\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("engine/include/car/Car.h"),
        "#include \"shared/Common.h\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("engine/src/shared/Common.cpp"),
        "#include \"shared/Common.h\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("engine/src/car/Car.cpp"),
        "#include \"car/Car.h\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("engine/src/car/Other.cpp"),
        "#include \"engine/engine.h\"\n",
    )
    .unwrap();

    let make_unit = |area: &str, stem: &str| recipe::UnitFile {
        area: area.to_string(),
        stem: stem.to_string(),
        name: stem.to_string(),
        rows: vec![recipe::UnitFunction {
            address: 0x140001000,
            bytes: 16,
            state: recipe::FunctionState::Identical,
            source: format!("src/{area}/{stem}.cpp"),
            ..recipe::UnitFunction::default()
        }],
    };
    let all = vec![
        make_unit("shared", "Common"),
        make_unit("car", "Car"),
        make_unit("car", "Other"),
    ];

    // Direct .cpp edit selects only that unit.
    let direct = filter_changed_units(all.clone(), &["engine/src/car/Other.cpp".to_string()], root);
    assert_eq!(direct.len(), 1);
    assert_eq!(direct[0].stem, "Other");

    // Shared header edit selects both Common and Car (which transitively includes Common.h), not Other.
    let mut by_hdr: Vec<String> = filter_changed_units(
        all.clone(),
        &["engine/include/shared/Common.h".to_string()],
        root,
    )
    .into_iter()
    .map(|u| u.stem)
    .collect();
    by_hdr.sort();
    assert_eq!(by_hdr, vec!["Car", "Common"]);

    // Engine header or checker edit conservatively selects all units.
    assert_eq!(
        filter_changed_units(
            all.clone(),
            &["engine/include/engine/engine.h".to_string()],
            root
        )
        .len(),
        3
    );
    assert_eq!(
        filter_changed_units(
            all.clone(),
            &["crates/rebyte/src/engines/emulator/core/vm.rs".to_string()],
            root
        )
        .len(),
        3
    );

    // Unrelated doc edit selects nothing.
    assert!(filter_changed_units(all, &["documentation/README.md".to_string()], root).is_empty());
}

#[test]
fn global_invalidation_prefixes_exist_on_disk() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root");
    for prefix in changed_units::GLOBAL_INVALIDATION_PREFIXES {
        assert!(
            root.join(prefix).is_dir(),
            "missing global invalidation directory prefix: {prefix}"
        );
    }
}

#[test]
fn filter_changed_units_skips_msvc_only_and_tracks_area_and_vendor_includes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    std::fs::create_dir_all(root.join("engine/include/car")).expect("mkdir inc car");
    std::fs::create_dir_all(root.join("engine/include/vendor")).expect("mkdir inc vendor");
    std::fs::create_dir_all(root.join("engine/src/car")).expect("mkdir src car");
    std::fs::create_dir_all(root.join("engine/src/vendor")).expect("mkdir src vendor");
    std::fs::write(
        root.join("engine/include/car/AreaLocal.h"),
        "struct L {};\n",
    )
    .expect("write AreaLocal.h");
    std::fs::write(root.join("engine/include/vendor/v.h"), "struct V {};\n").expect("write v.h");
    // Area-relative `#include "AreaLocal.h"` requires `engine/include/car` in include_dirs!
    std::fs::write(
        root.join("engine/src/car/UsesLocal.cpp"),
        "#include \"AreaLocal.h\"\n",
    )
    .expect("write UsesLocal.cpp");
    std::fs::write(root.join("engine/src/vendor/mod.c"), "#include \"v.h\"\n")
        .expect("write mod.c");

    let area_unit = recipe::UnitFile {
        area: "car".to_string(),
        stem: "UsesLocal".to_string(),
        name: "UsesLocal".to_string(),
        rows: vec![recipe::UnitFunction {
            address: 0x140001000,
            bytes: 16,
            state: recipe::FunctionState::Identical,
            source: "src/car/UsesLocal.cpp".to_string(),
            ..recipe::UnitFunction::default()
        }],
    };
    let vendor_unit = recipe::UnitFile {
        area: "car".to_string(),
        stem: "VendorWrap".to_string(),
        name: "VendorWrap".to_string(),
        rows: vec![recipe::UnitFunction {
            address: 0x140002000,
            bytes: 16,
            state: recipe::FunctionState::Library,
            source: "src/vendor/mod.c".to_string(),
            ..recipe::UnitFunction::default()
        }],
    };
    let msvc_unit = recipe::UnitFile {
        area: "crt".to_string(),
        stem: "CrtOnly".to_string(),
        name: "CrtOnly".to_string(),
        rows: vec![recipe::UnitFunction {
            address: 0x140003000,
            bytes: 16,
            state: recipe::FunctionState::Library,
            source: "msvc:libcmt.lib#42".to_string(),
            ..recipe::UnitFunction::default()
        }],
    };
    let all = vec![area_unit, vendor_unit, msvc_unit];

    let by_area_hdr = filter_changed_units(
        all.clone(),
        &["engine/include/car/AreaLocal.h".to_string()],
        root,
    );
    assert_eq!(
        by_area_hdr
            .iter()
            .map(|u| u.stem.as_str())
            .collect::<Vec<_>>(),
        vec!["UsesLocal"]
    );

    let by_vendor_hdr = filter_changed_units(all, &["engine/include/vendor/v.h".to_string()], root);
    assert_eq!(
        by_vendor_hdr
            .iter()
            .map(|u| u.stem.as_str())
            .collect::<Vec<_>>(),
        vec!["VendorWrap"]
    );
}

#[test]
fn replace_fp_fast_with_precise_and_float_audit_classification() {
    assert_eq!(
        replace_fp_fast_with_precise("/O2 /GS- /fp:fast"),
        "/O2 /GS- /fp:precise"
    );
    assert_eq!(
        replace_fp_fast_with_precise("/O2 /GS- -FP:FAST"),
        "/O2 /GS- /fp:precise"
    );
    assert_eq!(
        replace_fp_fast_with_precise("/O2 /GS-"),
        "/O2 /GS- /fp:precise"
    );
    assert_eq!(
        replace_fp_fast_with_precise("/O2 /fp:strict"),
        "/O2 /fp:strict"
    );

    assert_eq!(float_audit::classify_audit_row("equivalent", None), "pass");
    assert_eq!(float_audit::classify_audit_row("differs", None), "differs");
    assert_eq!(
        float_audit::classify_audit_row("differs", Some("equivalent")),
        "fp-fast-drift"
    );
    assert_eq!(
        float_audit::classify_audit_row("equivalent", Some("differs")),
        "precise-only-drift"
    );
    assert_eq!(
        float_audit::classify_audit_row("differs", Some("differs")),
        "both-differ"
    );

    let report = FloatAuditReport {
        audited: 2,
        fp_precise: true,
        fast_agreed: 1,
        fast_differs: 1,
        fast_other: 0,
        precise_agreed: 2,
        precise_differs: 0,
        precise_other: 0,
        fp_fast_dependent_drifts: 1,
        precise_only_drifts: 0,
        both_differ: 0,
        rows: vec![FloatAuditRow {
            unit: "Physics".to_string(),
            address: 0x140001000,
            bytes: 64,
            fast_verdict: "differs".to_string(),
            fast_seed: 0x7f54_0060,
            fast_detail: "1 ULP".to_string(),
            precise_verdict: Some("equivalent".to_string()),
            precise_seed: Some(0),
            precise_detail: Some("5000 runs".to_string()),
            classification: "fp-fast-drift".to_string(),
        }],
    };
    let text = report.format_text();
    assert!(text.contains("fp:fast-dependent drifts=1"), "{text}");
    let json = report.to_json().expect("json");
    let decoded: FloatAuditReport = serde_json::from_str(&json).expect("decode");
    assert_eq!(decoded, report);
}
