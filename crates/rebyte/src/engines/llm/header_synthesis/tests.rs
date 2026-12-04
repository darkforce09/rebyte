//! Unit tests for member signature parsing and deterministic C++ class header synthesis.

use std::collections::{BTreeMap, HashMap};

use super::*;
use rebyte_core::units as recipe;

fn test_unit(name: &str, addrs: &[u64]) -> recipe::UnitFile {
    recipe::UnitFile {
        area: "test".to_string(),
        stem: name.to_string(),
        name: name.to_string(),
        rows: addrs
            .iter()
            .map(|&a| recipe::UnitFunction::new(a, 32, recipe::FunctionState::Open))
            .collect(),
    }
}

#[test]
fn parses_ghidra_member_signatures_and_strips_this() {
    let pseudo = "// ---- Foo::FUN_140001000 | VA 0x140001000\n\nfloat __thiscall Foo::FUN_140001000(Foo *this, undefined4 param_2, undefined8 *param_3)\n{\n  return 0.0f;\n}\n";
    let (ret, params) = parse_member_signature(pseudo, 0x140001000);
    assert_eq!(ret, "float");
    assert_eq!(params, vec!["int", "void*"]);

    let ctor = "// ---- Foo::FUN_140002000 | ctor\nundefined8 * Foo::FUN_140002000(undefined8 *param_1)\n{\n  return param_1;\n}\n";
    let (ret, params) = parse_member_signature(ctor, 0x140002000);
    assert_eq!(ret, "void*");
    assert!(params.is_empty());
}

#[test]
fn synthesizes_single_vtable_header_with_exact_offsets() {
    let unit = test_unit("MyWidget", &[0x140001000, 0x140002000]);
    let vtables = vec![VtableSpec {
        this_offset: 0,
        slots: BTreeMap::from([
            (0, (0x140000100, "Base::dtor".to_string())),
            (12, (0x140001000, "MyWidget::FUN_140001000".to_string())),
        ]),
    }];
    let fields = BTreeMap::from([
        (0x10u64, vec!["float".to_string()]),
        (0x14u64, vec!["int".to_string()]),
        (0x20u64, vec!["undefined8 *".to_string()]),
    ]);
    let pseudos = HashMap::from([
        (
            0x140001000,
            "bool __thiscall MyWidget::FUN_140001000(MyWidget *this, int param_2)\n{\n}\n"
                .to_string(),
        ),
        (
            0x140002000,
            "void __thiscall MyWidget::FUN_140002000(MyWidget *this)\n{\n}\n".to_string(),
        ),
    ]);
    let hdr = synthesize_header(&unit, "MyWidget", &vtables, &fields, &pseudos).unwrap();
    assert!(hdr.contains("#include \"engine/engine.h\""), "{hdr}");
    assert!(hdr.contains("VTABLE_PAD_10(s0)"), "{hdr}");
    assert!(hdr.contains("virtual bool FUN_140001000(int p1);"), "{hdr}");
    assert!(hdr.contains("void FUN_140002000();"), "{hdr}");
    assert!(hdr.contains("char pad_8[8];"), "{hdr}");
    assert!(hdr.contains("float m_10;"), "{hdr}");
    assert!(hdr.contains("int m_14;"), "{hdr}");
    assert!(hdr.contains("char pad_18[8];"), "{hdr}");
    assert!(hdr.contains("void* m_20;"), "{hdr}");
    assert!(
        hdr.contains("static_assert(__builtin_offsetof(MyWidget, m_20) == 0x20, \"\");"),
        "{hdr}"
    );
}

#[test]
fn synthesizes_multiple_inheritance_header_with_base_size_asserts() {
    let unit = test_unit("DualObj", &[0x140003000, 0x140004000]);
    let vtables = vec![
        VtableSpec {
            this_offset: 0,
            slots: BTreeMap::from([(0, (0x140003000, "DualObj::FUN_140003000".to_string()))]),
        },
        VtableSpec {
            this_offset: 0x18,
            slots: BTreeMap::from([(1, (0x140004000, "DualObj::FUN_140004000".to_string()))]),
        },
    ];
    let fields = BTreeMap::from([
        (0x10u64, vec!["int".to_string()]),
        (0x28u64, vec!["float".to_string()]),
    ]);
    let hdr = synthesize_header(&unit, "DualObj", &vtables, &fields, &HashMap::new()).unwrap();
    assert!(hdr.contains("struct DualObj_Base0 {"), "{hdr}");
    assert!(hdr.contains("struct DualObj_Base18 {"), "{hdr}");
    assert!(
        hdr.contains("struct DualObj : public DualObj_Base0, public DualObj_Base18 {"),
        "{hdr}"
    );
    assert!(
        hdr.contains("static_assert(sizeof(DualObj_Base0) == 0x18, \"\");"),
        "{hdr}"
    );
    assert!(
        hdr.contains("static_assert(__builtin_offsetof(DualObj, m_10) == 0x10, \"\");"),
        "{hdr}"
    );
    assert!(
        hdr.contains("static_assert(__builtin_offsetof(DualObj, m_28) == 0x28, \"\");"),
        "{hdr}"
    );
    assert!(
        hdr.contains("virtual void FUN_140003000() override;"),
        "{hdr}"
    );
    assert!(
        hdr.contains("virtual void FUN_140004000() override;"),
        "{hdr}"
    );
}

#[test]
fn rejects_reserved_engine_type_names() {
    let unit = test_unit("AutoArray", &[0x140001000]);
    assert!(
        synthesize_header(&unit, "AutoArray", &[], &BTreeMap::new(), &HashMap::new()).is_none()
    );
}

#[test]
fn annotates_synthesized_fields_with_mined_serialization_comments() {
    let unit = test_unit("Tank", &[0x140001000]);
    let vtables = vec![VtableSpec {
        this_offset: 0,
        slots: BTreeMap::from([(0, (0x140001000, "Tank::FUN_140001000".to_string()))]),
    }];
    let fields = BTreeMap::from([(0x10u64, vec!["float".to_string()])]);
    let hints = BTreeMap::from([(0x10u64, "fuelCapacity (float)".to_string())]);
    let hdr =
        synthesize_header_with_fields(&unit, "Tank", &vtables, &fields, &HashMap::new(), &hints)
            .unwrap();
    assert!(
        hdr.contains("float m_10; // serialize: fuelCapacity (float)"),
        "{hdr}"
    );
}

#[test]
#[ignore = "requires local Ghidra export and pinned MSVC"]
fn live_synthesizes_and_compiles_real_unbuilt_classes() {
    use crate::engines::ghidra_data;
    use crate::engines::msvc;
    use rebyte_core::units as recipe;
    use rebyte_core::workspace as paths;

    let units = recipe::units(None).expect("load units");
    let root = paths::root().expect("root");
    let root_include = paths::engine_include_dir(&root);
    let dir = tempfile::tempdir().expect("tempdir");
    let mut tested = 0usize;
    let mut compiled = 0usize;
    let mut mi_compiled = 0usize;
    let mut failures: Vec<(String, String)> = Vec::new();
    for unit in &units {
        if unit.free() || unit.header_path(&root).exists() {
            continue;
        }
        if ghidra_data::identifier(&unit.name).is_empty() {
            continue;
        }
        let Ok(Some(hdr)) = synthesize_header_for_unit(unit) else {
            continue;
        };
        tested += 1;
        let inc_dir = dir.path().join(format!("u{tested}"));
        let hdr_path = inc_dir.join(&unit.area).join(format!("{}.h", unit.stem));
        std::fs::create_dir_all(hdr_path.parent().unwrap()).unwrap();
        std::fs::write(&hdr_path, &hdr).unwrap();
        let cpp_path = inc_dir.join(format!("{}.cpp", unit.stem));
        std::fs::write(
            &cpp_path,
            format!("#include \"{}/{}.h\"\n", unit.area, unit.stem),
        )
        .unwrap();
        let (obj, out) = msvc::compile_unit(
            &cpp_path,
            &[inc_dir, root_include.clone()],
            msvc::toolset::FLAGS,
            Some(&format!("_synth_smoke_{tested}")),
        )
        .expect("compile_unit");
        if obj.is_some() {
            compiled += 1;
            if hdr.contains("_Base") {
                mi_compiled += 1;
            }
        } else {
            let first_err = out
                .lines()
                .find(|l| l.contains("error"))
                .unwrap_or(&out)
                .to_string();
            failures.push((unit.name.clone(), first_err));
        }
        if tested >= 50 {
            break;
        }
    }
    eprintln!(
        "header_synth live smoke: {compiled}/{tested} compiled cleanly ({mi_compiled} multi-inheritance), {} failed",
        failures.len()
    );
    for (name, err) in failures.iter().take(10) {
        eprintln!("  FAIL {name}: {err}");
    }
    assert!(tested >= 20, "expected >= 20 unbuilt classes");
    assert!(
        compiled * 10 >= tested * 9,
        "expected >= 90% MSVC compile pass rate, got {compiled}/{tested}"
    );
}
