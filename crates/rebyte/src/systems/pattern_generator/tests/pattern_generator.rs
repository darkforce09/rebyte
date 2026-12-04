//! Top-level tests and synthetic PE image fixture for `pattern_generator`.

use std::collections::{BTreeMap, HashMap};

use super::super::decoded_insn as decode;
use super::super::*;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::msvc;
use crate::systems::verify::unit_check as judge;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

pub(in crate::systems::pattern_generator) fn image_with_sections(
    text: &[u8],
    rdata: &[u8],
) -> OrigImage {
    let mut data = vec![0u8; 0x900];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&2u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let s1 = 0x80 + 24 + 0xf0;
    data[s1 + 8..s1 + 12].copy_from_slice(&0x200u32.to_le_bytes());
    data[s1 + 12..s1 + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    data[s1 + 16..s1 + 20].copy_from_slice(&0x200u32.to_le_bytes());
    data[s1 + 20..s1 + 24].copy_from_slice(&0x400u32.to_le_bytes());
    data[s1 + 36..s1 + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    data[0x400..0x400 + text.len()].copy_from_slice(text);
    let s2 = s1 + 40;
    data[s2 + 8..s2 + 12].copy_from_slice(&0x200u32.to_le_bytes());
    data[s2 + 12..s2 + 16].copy_from_slice(&0x2000u32.to_le_bytes());
    data[s2 + 16..s2 + 20].copy_from_slice(&0x200u32.to_le_bytes());
    data[s2 + 20..s2 + 24].copy_from_slice(&0x600u32.to_le_bytes());
    data[s2 + 36..s2 + 40].copy_from_slice(&0x4000_0040u32.to_le_bytes());
    data[0x600..0x600 + rdata.len()].copy_from_slice(rdata);
    OrigImage::from_bytes(data).expect("parse image")
}

#[test]
fn render_block_scopes_conflicting_externs() {
    let generated = GeneratedFn {
        pattern: "global-addr",
        decls: vec![ExternDecl {
            symbol: "DAT_140002000".to_string(),
            decl: "extern char DAT_140002000[];".to_string(),
        }],
        types: String::new(),
        body: "void* FUN_140001000() { return DAT_140002000; }".to_string(),
    };
    let clean = render_block(0x140001000, &generated, "#include \"a/b.h\"\n", "");
    assert!(!clean.contains("namespace l0_"), "{clean}");
    let conflict = render_block(0x140001000, &generated, "extern int DAT_140002000;\n", "");
    assert!(
        conflict.contains("namespace l0_140001000")
            && conflict.contains("l0_140001000::DAT_140002000"),
        "{conflict}"
    );
}

#[test]
fn decode_preserves_sib_scale_and_segment_register() {
    let base = IMAGE_BASE + 0x1000;
    // `mov rax, qword ptr [rax + rcx*4 + 8]` vs `mov rax, qword ptr [rax + rcx*1 + 8]`
    let scale4 = [0x48, 0x8b, 0x44, 0x88, 0x08, 0xc3];
    let scale1 = [0x48, 0x8b, 0x44, 0x08, 0x08, 0xc3];
    let img4 = image_with_sections(&scale4, &[]);
    let img1 = image_with_sections(&scale1, &[]);
    let d4 = decode::decode(&img4, base, scale4.len()).unwrap();
    let d1 = decode::decode(&img1, base, scale1.len()).unwrap();
    assert_ne!(d4[0].ops[1], d1[0].ops[1]);

    // `mov rax, qword ptr gs:[0x58]; ret` must record `segment: REG_GS`.
    let gs_read = [0x65, 0x48, 0x8b, 0x04, 0x25, 0x58, 0x00, 0x00, 0x00, 0xc3];
    let img_gs = image_with_sections(&gs_read, &[]);
    let d_gs = decode::decode(&img_gs, base, gs_read.len()).unwrap();
    assert!(matches!(
        d_gs[0].ops[1],
        decode::Op::Mem {
            segment: decode::REG_GS,
            disp: 0x58,
            ..
        }
    ));
}

#[test]
#[ignore]
fn live_generates_and_verifies_real_l0_shapes() {
    let image = OrigImage::load_cached(&paths::executable().expect("exe")).expect("load exe");
    let root = paths::root().expect("root");
    let units = recipe::units(None).expect("units");
    let mut by_pattern: BTreeMap<&'static str, Vec<(u64, u64, GeneratedFn)>> = BTreeMap::new();
    for unit in &units {
        if unit.area == "battleye" || unit.area == "cpp-runtime" {
            continue;
        }
        for row in &unit.rows {
            if row.state != recipe::FunctionState::Open || row.bytes > 256 {
                continue;
            }
            if let Some(generated) = recognize(&image, row.address, row.bytes as usize) {
                let bucket = by_pattern.entry(generated.pattern).or_default();
                if bucket.len() < 3 {
                    bucket.push((row.address, row.bytes, generated));
                }
            }
        }
    }
    let mut cpp = String::from("#include \"engine/engine.h\"\n");
    let mut synthetic_rows = Vec::new();
    let mut pattern_of: HashMap<u64, &'static str> = HashMap::new();
    for (pattern, items) in &by_pattern {
        for (addr, bytes, generated) in items {
            let block = render_block(*addr, generated, &cpp, "");
            cpp.push('\n');
            cpp.push_str(&block);
            cpp.push('\n');
            pattern_of.insert(*addr, *pattern);
            synthetic_rows.push(recipe::UnitFunction {
                address: *addr,
                bytes: *bytes,
                state: recipe::FunctionState::Open,
                source: "src/_l0_smoke/_l0_smoke.cpp".to_string(),
                symbol: String::new(),
                flags: String::new(),
                waiver: Vec::new(),
            });
        }
    }
    let scratch = paths::trials().expect("trials").join("_l0_live_smoke");
    std::fs::create_dir_all(&scratch).expect("mkdir");
    let cpp_path = scratch.join("_l0_smoke.cpp");
    std::fs::write(&cpp_path, &cpp).expect("write cpp");
    let include_dirs = [paths::engine_include_dir(&root)];
    let (obj_opt, log) = msvc::compile_unit(
        &cpp_path,
        &include_dirs,
        crate::engines::msvc::toolset::FLAGS,
        Some("_l0_live_smoke"),
    )
    .expect("compile");
    let obj_path = obj_opt.unwrap_or_else(|| panic!("L0 smoke failed to compile:\n{log}"));
    let coff = ObjectFile::load(&obj_path).expect("load coff");
    let unit = recipe::UnitFile {
        area: "_l0_smoke".to_string(),
        stem: "_l0_smoke".to_string(),
        name: "_l0_smoke".to_string(),
        rows: synthetic_rows.clone(),
    };
    let addrs: Vec<u64> = synthetic_rows.iter().map(|r| r.address).collect();
    let results = judge::judge_coff(&coff, &unit, Some(&addrs), 500).expect("judge");
    let mut passed = 0usize;
    let mut identical = 0usize;
    let mut differs = 0usize;
    for row in &synthetic_rows {
        let res = &results[&row.address];
        let pattern = pattern_of[&row.address];
        println!(
            "  {:28} {:#x} ({:3} B) -> {:12} (same={:?}/{:?})",
            pattern, row.address, row.bytes, res.verdict, res.same, res.bytes
        );
        if res.verdict == "identical" {
            identical += 1;
            passed += 1;
        } else if res.verdict == "equivalent" {
            passed += 1;
        } else if res.verdict != "not-covered" {
            differs += 1;
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    let _ = std::fs::remove_file(&obj_path);
    println!(
        "LIVE L0 SMOKE: {passed}/{} accepted ({identical} identical, {differs} differs)",
        synthetic_rows.len()
    );
    assert_eq!(
        differs, 0,
        "no L0 smoke function may differ or fail to build"
    );
    assert!(
        passed * 10 >= synthetic_rows.len() * 9,
        "expected >=90% accepted, got {passed}/{}",
        synthetic_rows.len()
    );
}

#[test]
fn a_rejected_candidate_names_its_reason() {
    use super::super::runner::verdict_reason;
    let check = |verdict: &str, notes: &[&str]| judge::FunctionCheck {
        verdict: verdict.to_string(),
        notes: notes.iter().map(|note| note.to_string()).collect(),
        ..judge::FunctionCheck::default()
    };
    assert_eq!(verdict_reason(None), "not judged");
    assert_eq!(verdict_reason(Some(&check("differs", &[]))), "differs");
    assert_eq!(
        verdict_reason(Some(&check("not-covered", &[]))),
        "not-covered"
    );
    assert_eq!(
        verdict_reason(Some(&check(
            "differs",
            &["same-TU C++ overload clash on FUN_140d873a0: a vs b"]
        ))),
        "overload clash"
    );
}

fn thunk_to(address: u64, target: u64) -> GeneratedFn {
    let callee = decode::fn_name(target);
    let name = decode::fn_name(address);
    GeneratedFn {
        pattern: "adjustor-thunk",
        decls: vec![ExternDecl {
            symbol: callee.clone(),
            decl: format!(
                "unsigned long long {callee}(char*, unsigned long long, unsigned long long, unsigned long long);"
            ),
        }],
        types: String::new(),
        body: format!(
            "unsigned long long {name}(char* self, unsigned long long a2, unsigned long long a3, unsigned long long a4) {{ return {callee}(self - 0x18, a2, a3, a4); }}"
        ),
    }
}

#[test]
fn a_function_defined_in_the_file_is_called_through_its_own_declaration() {
    let thunk = thunk_to(0x140001000, 0x140002000);
    let free = "#include \"a/b.h\"\n\n// ---- 0x140002000\nvoid* FUN_140002000(void* self, unsigned int flags)\n{\n  return self;\n}\n";
    let block = render_block(0x140001000, &thunk, free, "");
    assert!(
        block.contains(
            "return ((unsigned long long (*)(char*, unsigned long long, unsigned long long, unsigned long long))FUN_140002000)(self - 0x18, a2, a3, a4);"
        ),
        "{block}"
    );
    assert!(!block.contains("namespace"), "{block}");
    assert_eq!(block.matches("FUN_140002000").count(), 1, "{block}");

    // A member, a function inside a class body, a call and a declaration are no free definition.
    for other in [
        "void* B::FUN_140002000(unsigned int flags) { return this; }\n",
        "struct B { void* FUN_140002000(unsigned int flags) { return this; } };\n",
        "void f() { if (FUN_140002000(0, 1)) { g(); } }\n",
        "void* FUN_140002000(void* self, unsigned int flags);\n",
        "// void* FUN_140002000(void* self) {\n",
    ] {
        use super::super::runner::defines_free_function;
        assert!(!defines_free_function(other, "FUN_140002000"), "{other}");
        let scoped = render_block(0x140001000, &thunk, other, "");
        assert!(scoped.contains("namespace l0_140001000"), "{scoped}");
    }
}

#[test]
fn a_target_is_staged_before_the_hits_that_declare_it() {
    use super::super::runner::{targets_first, without_sections};
    let target = GeneratedFn {
        pattern: "scalar-deleting-dtor-call",
        decls: Vec::new(),
        types: String::new(),
        body: "void* FUN_140002000(void* self, unsigned int flags) { return self; }".to_string(),
    };
    let hits = vec![
        (0x140001000, 9, thunk_to(0x140001000, 0x140002000)),
        (0x14000100c, 9, thunk_to(0x14000100c, 0x140009000)),
        (0x140002000, 52, target),
    ];
    let order: Vec<u64> = targets_first(hits).iter().map(|hit| hit.0).collect();
    assert_eq!(order, [0x14000100c, 0x140002000, 0x140001000]);

    let source = "#include \"a/b.h\"\n\n// ---- 0x140001000\nint a;\n\n// ---- 0x140003000\nint b;\n\n// ---- 0x14000100c\nint c;\n";
    let dropped = std::collections::HashSet::from([0x140001000u64, 0x14000100c]);
    assert_eq!(
        without_sections(source, &dropped),
        "#include \"a/b.h\"\n\n// ---- 0x140003000\nint b;\n"
    );
}

#[test]
fn header_patch_replaces_stubs_inserts_missing_and_refuses_virtual_or_custom() {
    use super::super::runner::{extract_member_decl_from_body, patch_member_header_decl};

    let body = "__declspec(noinline) GameValue* GameValue::FUN_14017b810(void* a, void* b) const {\n  return this;\n}\n";
    let decl = extract_member_decl_from_body(body, "GameValue", 0x14017b810).expect("decl");
    assert_eq!(decl, "GameValue* FUN_14017b810(void* a, void* b) const;");

    // 1. Standalone stub replacement.
    let standalone = "#pragma once\nclass GameValue {\npublic:\n  void FUN_14017b810();\n};\n";
    let p1 = patch_member_header_decl(standalone, "GameValue", 0x14017b810, &decl).expect("p1");
    assert!(
        p1.contains("  GameValue* FUN_14017b810(void* a, void* b) const;\n"),
        "{p1}"
    );

    // 2. Packed single-line header (GameValue.h shape): replaces ONLY target stub.
    let packed = "#pragma once\nclass GameValue {\npublic:\n  void FUN_14014dd00();void FUN_14017b810();void FUN_14017b9c0();\n};\n";
    let p2 = patch_member_header_decl(packed, "GameValue", 0x14017b810, &decl).expect("p2");
    assert!(
        p2.contains(
            "void FUN_14014dd00();GameValue* FUN_14017b810(void* a, void* b) const;void FUN_14017b9c0();"
        ),
        "{p2}"
    );

    // 3. Missing decl inserts before `class GameValue`'s closing `};` (ignoring trailing helper struct).
    let missing = "#pragma once\nclass GameValue {\n  int m_0;\n};\nstruct Helper { int x; };\n";
    let p3 = patch_member_header_decl(missing, "GameValue", 0x14017b810, &decl).expect("p3");
    let cls_end = p3.find("};\nstruct Helper").expect("class end");
    let decl_pos = p3.find("GameValue* FUN_14017b810").expect("decl inserted");
    let pub_pos = p3.find("public:").expect("public added");
    assert!(pub_pos < decl_pos && decl_pos < cls_end, "{p3}");

    // 4. Refuses to clobber virtual, static, friend, or non-stub declarations.
    for protected in [
        "class GameValue {\npublic:\n  virtual void FUN_14017b810();\n};\n",
        "class GameValue {\npublic:\n  static void FUN_14017b810();\n};\n",
        "class GameValue {\npublic:\n  friend void FUN_14017b810();\n};\n",
        "class GameValue {\npublic:\n  int FUN_14017b810(int x);\n};\n",
    ] {
        assert!(
            patch_member_header_decl(protected, "GameValue", 0x14017b810, &decl).is_none(),
            "should refuse: {protected}"
        );
    }

    // render_block synthesizes undeclared `DAT_14...` for clones, skips `DAT_14...` already
    // declared via `extern` inside `body`, and never synthesizes `PTR_14...` (owned by `engine.h`).
    let clone_fn = GeneratedFn {
        pattern: "clone-t1",
        decls: Vec::new(),
        types: String::new(),
        body: "struct H { int a; };\nextern char DAT_142000000[];\nvoid* FUN_140009000() { return &DAT_142000000[0] + (long long)DAT_142000008 + (long long)PTR_1420c20c8; }".to_string(),
    };
    let rendered = render_block(0x140009000, &clone_fn, "", "");
    assert!(
        rendered.contains("extern void* DAT_142000008;"),
        "{rendered}"
    );
    assert!(
        !rendered.contains("extern void* DAT_142000000;"),
        "must not duplicate body extern: {rendered}"
    );
    assert!(
        !rendered.contains("extern void* PTR_1420c20c8;"),
        "must not synthesize PTR_ globals: {rendered}"
    );
}
