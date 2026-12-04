//! Unit tests for the model loop: feedback guards, compaction, and parallel merging.

use std::collections::{BTreeSet, HashMap};

use super::super::runners::merge_headers_three_way;
use super::super::*;
use crate::engines::llm::call_log::log_call;
use crate::engines::llm::model_reply;
use crate::engines::llm::providers::ModelReply;
use crate::systems::verify::emulation_check;
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;

fn test_unit(stem: &str, name: &str) -> recipe::UnitFile {
    recipe::UnitFile {
        area: "render".to_string(),
        stem: stem.to_string(),
        name: name.to_string(),
        ..recipe::UnitFile::default()
    }
}

#[test]
fn refuses_this_cast_and_helper_struct_but_not_named_fields() {
    let unit = test_unit("Light", "Light");
    assert!(!raw_offsets(&unit, "float f() { return *(float*)((char*)this + 0xa4); }").is_empty());
    assert!(!raw_offsets(&unit, "struct LightHelper : Light { void g(); };").is_empty());
    assert!(!raw_offsets(&unit, "class LightHelper : public Light { void g(); };").is_empty());
    assert!(!raw_offsets(&unit, "x = (intptr_t)this + (long long)this;").is_empty());
    assert!(!raw_offsets(&unit, "x = reinterpret_cast<int*>(this);").is_empty());
    assert_eq!(
        raw_offsets(&unit, "float Light::FUN_140001000() { return m_a4; }"),
        ""
    );
    assert_eq!(
        raw_offsets(&unit, "int f(char* p) { return *(int*)((char*)p + 8); }"),
        ""
    );
    assert_eq!(raw_offsets(&unit, "x = (int)this;"), "");
}

#[test]
fn free_units_have_no_this_to_guard() {
    let unit = test_unit("free_140001000", "free_140001000");
    assert_eq!(
        raw_offsets(&unit, "int f(char* p) { return *(int*)((char*)p + 8); }"),
        ""
    );
    assert_eq!(raw_offsets(&unit, "x = (char*)this;"), "");
}

#[test]
fn feedback_carries_build_errors_or_the_divergence_report() {
    let no_build = judge::FunctionCheck {
        verdict: "no-build".to_string(),
        text: Some("error C2065".to_string()),
        ..judge::FunctionCheck::default()
    };
    assert!(feedback_for(&no_build, 100).contains("error C2065"));
    let no_function = judge::FunctionCheck {
        verdict: "no-function".to_string(),
        ..judge::FunctionCheck::default()
    };
    assert!(feedback_for(&no_function, 100).contains("out of line"));
    let differs = judge::FunctionCheck {
        verdict: "differs".to_string(),
        bytes: Some(48),
        diff: vec!["-mov eax, 1".to_string()],
        report: Some(emulation_check::Report {
            verdict: "differs".to_string(),
            seed: 7,
            detail: vec!["rax differs".to_string()],
            runs: 12,
            skipped: 0,
            coverage: 1.0,
            missed: vec![],
            missed_total: 0,
            statuses: HashMap::new(),
            stopped: String::new(),
            seconds: 0.0,
            signature: String::new(),
            cached: false,
            divergence: None,
        }),
        ..judge::FunctionCheck::default()
    };
    let text = feedback_for(&differs, 50);
    assert!(
        text.contains("rax differs") && text.contains("-mov eax, 1"),
        "{text:?}"
    );
    assert!(text.contains("48") && text.contains("50"), "{text:?}");
    let mut long_diff: Vec<String> = (0..20).map(|i| format!("  mov eax, {i}")).collect();
    long_diff.push("- mov ecx, 1".to_string());
    long_diff.push("+ mov ecx, 2".to_string());
    long_diff.extend((0..80).map(|i| format!("  nop {i}")));
    let long_check = judge::FunctionCheck {
        diff: long_diff,
        ..differs.clone()
    };
    let capped = feedback_for(&long_check, 50);
    assert!(
        capped.contains("16 earlier matching lines omitted"),
        "{capped}"
    );
    assert!(capped.contains("- mov ecx, 1"), "{capped}");
    assert!(capped.contains("more diff lines omitted"), "{capped}");
    assert!(!capped.contains("nop 79"), "{capped}");
    let with_div = judge::FunctionCheck {
        verdict: "differs".to_string(),
        bytes: Some(48),
        diff: vec!["-mov eax, 1".to_string()],
        report: Some(emulation_check::Report {
            verdict: "differs".to_string(),
            seed: 7,
            detail: vec!["returns 0x0, the game returns 0x1".to_string()],
            runs: 12,
            skipped: 0,
            coverage: 1.0,
            missed: vec![],
            missed_total: 0,
            statuses: HashMap::new(),
            stopped: String::new(),
            seconds: 0.0,
            signature: String::new(),
            cached: false,
            divergence: Some(emulation_check::Divergence {
                inputs: vec!["rcx (this) = 0x400000001000 (this)".to_string()],
                memory_reads: vec!["this+0x18 (4B) = 0x3f800000 (1f)".to_string()],
                orig_calls: vec!["#1 0x140001000 (Foo::Bar)(this) -> 0x1".to_string()],
                recomp_calls: Vec::new(),
                first_difference: "return value: ours 0x0, game 0x1 (1)".to_string(),
                kind: emulation_check::DivergenceKind::Return,
                write_diffs: vec![
                    "this+0x20 (4B, after call #1): ours unwritten, game 0x00000001 (1)"
                        .to_string(),
                ],
                orig_slice: Vec::new(),
                recomp_slice: Vec::new(),
                region_checkpoints: Vec::new(),
            }),
        }),
        ..judge::FunctionCheck::default()
    };
    let rich = feedback_for(&with_div, 50);
    assert!(
        rich.contains("First difference:")
            && rich.contains("Failing run inputs:")
            && rich.contains("Memory read by the game:")
            && rich.contains("Game calls up to divergence:")
            && rich.contains("Differing memory writes"),
        "{rich:?}"
    );
}

#[test]
fn compiler_error_hints_diagnose_ghidra_types_and_duplicate_bodies() {
    let ghidra_err = judge::FunctionCheck {
        verdict: "no-build".to_string(),
        text: Some("error C2065: 'undefined8': undeclared identifier".to_string()),
        ..judge::FunctionCheck::default()
    };
    let fb = feedback_for(&ghidra_err, 64);
    assert!(fb.contains("unsigned long long"), "{fb}");
    assert!(fb.contains("CONCAT44"), "{fb}");

    let dup_err = judge::FunctionCheck {
        verdict: "no-build".to_string(),
        text: Some(
            "error C2084: function 'void FUN_140001000(void)' already has a body".to_string(),
        ),
        ..judge::FunctionCheck::default()
    };
    let fb_dup = feedback_for(&dup_err, 64);
    assert!(fb_dup.contains("Do NOT redefine functions"), "{fb_dup}");
}

#[test]
fn compact_unit_source_keeps_callees_and_recent_while_summarizing_older() {
    let mut big = String::from("#include \"render/Thing.h\"\nint helper_global = 0;");
    for i in 1..=25u64 {
        let addr = 0x140001000 + i * 0x100;
        big.push_str(&format!(
            "\n\n// ---- {addr:#x}\nint FUN_{addr:x}(int x) {{\n    // padding body line 1 for {addr:#x}\n    // padding body line 2 for {addr:#x}\n    return x + {i};\n}}"
        ));
    }
    assert!(big.len() > 3200);
    let callees = BTreeSet::from([0x140001300u64]);
    let compacted = compact_unit_source(&big, 0x140009000, &callees);
    assert!(compacted.len() < big.len());
    assert!(
        compacted.contains("// 22 earlier accepted functions in this file are omitted above"),
        "{compacted}"
    );
    assert!(!compacted.contains("FUN_140001100"));
    assert!(compacted.contains("int FUN_140001300(int x)"));
    assert!(compacted.contains("int FUN_140002800(int x)"));
    assert!(compacted.contains("int FUN_140002900(int x)"));
    assert!(!compacted.contains("int FUN_140001100(int x)"));

    // Small omitted sets (<= 12) still list omitted names explicitly.
    let mut medium = String::from("#include \"render/Thing.h\"\n");
    for i in 1..=12u64 {
        let addr = 0x140001000 + i * 0x100;
        medium.push_str(&format!(
            "\n\n// ---- {addr:#x}\nint FUN_{addr:x}(int x) {{\n    // long padding comment line A {addr:#x} 01234567890123456789012345678901234567890123456789\n    // long padding comment line B {addr:#x} 01234567890123456789012345678901234567890123456789\n    // long padding comment line C {addr:#x} 01234567890123456789012345678901234567890123456789\n    return x + {i};\n}}"
        ));
    }
    assert!(medium.len() > 3200);
    let med_compacted = compact_unit_source(&medium, 0x140009000, &BTreeSet::new());
    assert!(
        med_compacted.contains("// Already defined in this file (do NOT redefine): FUN_140001100"),
        "{med_compacted}"
    );
}

#[test]
fn compact_unit_source_preserves_referenced_extern_decls_from_omitted_sections() {
    let mut big = String::from("#include \"render/Thing.h\"\n");
    big.push_str(
        "\n\n// ---- 0x140001100\nextern void* DAT_1423abcd0;\nextern int DAT_149999999;\nint FUN_140001100() {\n    extern int DAT_1423abcd0_local;\n    return 1;\n}",
    );
    for i in 2..=25u64 {
        let addr = 0x140001000 + i * 0x100;
        big.push_str(&format!(
            "\n\n// ---- {addr:#x}\nint FUN_{addr:x}(int x) {{\n    // padding body line 1 for {addr:#x}\n    // padding body line 2 for {addr:#x}\n    return x + {i};\n}}"
        ));
    }
    let refs = BTreeSet::from(["DAT_1423abcd0".to_string()]);
    let compacted =
        compact_unit_source_preserving_decls(&big, 0x140009000, &BTreeSet::new(), &refs);
    assert!(
        compacted.contains("extern void* DAT_1423abcd0;"),
        "{compacted}"
    );
    assert!(
        !compacted.contains("extern int DAT_149999999;"),
        "unrelated extern should stay omitted: {compacted}"
    );
    assert!(
        !compacted.contains("DAT_1423abcd0_local"),
        "function-local extern should stay omitted: {compacted}"
    );
}

#[test]
fn resolve_header_edit_applies_patches() {
    let current = "#pragma once\nstruct Thing {\n  char pad_8[8];\n};\n";
    let patch = model_reply::HeaderEdit::Patch(
        "<<<<<<< SEARCH\n  char pad_8[8];\n=======\n  int m_8;\n  int m_c;\n>>>>>>> REPLACE"
            .to_string(),
    );
    let updated = resolve_header_edit(current, Some(&patch))
        .expect("valid patch")
        .expect("changed");
    assert!(updated.contains("int m_8;\n  int m_c;"));
    assert!(resolve_header_edit(current, None).unwrap().is_none());

    // Reject full // HEADER if it echoes the folded non-virtual omission marker.
    let bad_full = model_reply::HeaderEdit::Full(
        "#pragma once\nclass Foo {\n  // ... (400 other non-virtual FUN_... declarations omitted)\n};\n"
            .to_string(),
    );
    let err = resolve_header_edit(current, Some(&bad_full)).unwrap_err();
    assert!(err.contains("HEADER_PATCH"), "{err}");
}

#[test]
fn compact_header_for_target_folds_packed_and_multiline_non_virtual_decls() {
    // Packed single-line header like GameValue.h (~4 KB)
    let mut packed_line = String::from("  ");
    for i in 0..220u64 {
        let addr = 0x140500000 + i * 0x10;
        packed_line.push_str(&format!("void FUN_{addr:x}();"));
    }
    let hdr = format!(
        "#pragma once\nclass GameValue {{\npublic:\n  virtual void FUN_140100000();\n{packed_line}\n  int m_8;\n}};\n"
    );
    assert!(hdr.len() > 4000);
    let target = 0x140500500u64;
    let refs = BTreeSet::from(["FUN_140500200".to_string()]);
    let compacted = compact_header_for_target(&hdr, target, &refs);
    assert!(compacted.len() < 800, "len={}", compacted.len());
    assert!(compacted.contains("virtual void FUN_140100000();"));
    assert!(compacted.contains("void FUN_140500500();"), "target kept");
    assert!(compacted.contains("void FUN_140500200();"), "callee kept");
    assert!(compacted.contains("void FUN_140500db0();"), "anchor kept");
    assert!(compacted.contains("int m_8;"), "fields kept");
    assert!(compacted.contains(model_reply::OMITTED_NON_VIRTUAL_MARKER));

    // Packed line containing mixed friend/static/virtual declarations still folds non-virtual runs.
    let mut mixed_packed = String::from("  ");
    for i in 0..100u64 {
        let addr = 0x140600000 + i * 0x10;
        mixed_packed.push_str(&format!("void FUN_{addr:x}();"));
    }
    mixed_packed.push_str("friend void FUN_140609000(void* a);");
    mixed_packed.push_str("static void FUN_140609010(void* a);");
    mixed_packed.push_str("virtual void FUN_140609020();");
    for i in 100..220u64 {
        let addr = 0x140600000 + i * 0x10;
        mixed_packed.push_str(&format!("void FUN_{addr:x}();"));
    }
    let mixed_hdr =
        format!("#pragma once\nclass GameValue {{\npublic:\n{mixed_packed}\n  int m_8;\n}};\n");
    assert!(mixed_hdr.len() > 4500);
    let mixed_compacted = compact_header_for_target(&mixed_hdr, 0x140600500, &BTreeSet::new());
    assert!(
        mixed_compacted.len() < 900,
        "mixed packed line must still compact: len={}\n{mixed_compacted}",
        mixed_compacted.len()
    );
    assert!(mixed_compacted.contains("virtual void FUN_140609020();"));
    assert!(mixed_compacted.contains("void FUN_140600500();"));
    assert!(mixed_compacted.contains("int m_8;"));

    assert_eq!(
        find_target_header_declaration(&hdr, target).as_deref(),
        Some("void FUN_140500500();")
    );
}

#[test]
fn compact_class_layout_for_target_keeps_target_and_vtable_offsets_only() {
    let mut layout = String::from(
        "Inheritance:\n- Man\n\nvftable at 0x141a00000, for the sub-object at offset 0 (120 total slots):\n",
    );
    for slot in 0..120u64 {
        let va = 0x140700000 + slot * 0x10;
        layout.push_str(&format!(
            "  slot {slot} (+{:#x}): {va:#x} Man::FUN_{va:x}\n",
            slot * 8
        ));
    }
    assert!(layout.len() > 2400);
    // Target is slot 50 (0x140700320); disasm calls virtual offset +0x280 (slot 80 = 0x140700500).
    let listing = "mov rax, qword ptr [rcx]\ncall qword ptr [rax + 0x280]\n";
    let compacted = compact_class_layout_for_target(&layout, 0x140700320, "", listing);
    assert!(compacted.len() < 1600, "len={}", compacted.len());
    assert!(
        compacted.contains("slot 50 (+0x190): 0x140700320"),
        "target slot kept"
    );
    assert!(
        compacted.contains("slot 80 (+0x280): 0x140700500"),
        "called vtable offset kept"
    );
    assert!(
        !compacted.contains("slot 60 "),
        "unrelated owned slot omitted"
    );
}

#[test]
fn inject_noinline_handles_free_member_two_line_and_skips_existing() {
    let free_fn = "void FUN_1403c4c90(int x);\n\nvoid FUN_1403c51b0(long long* p, int n) {\n  FUN_1403c4c90(n);\n}\n";
    let out = inject_noinline(free_fn, 0x1403c51b0).unwrap();
    assert!(
        out.contains("__declspec(noinline) void FUN_1403c51b0(long long* p, int n) {"),
        "{out}"
    );
    assert!(inject_noinline(&out, 0x1403c51b0).is_none());

    let member = "Vector3*\nMan::FUN_140721030(Vector3* out) {\n  return out;\n}\n";
    let mout = inject_noinline(member, 0x140721030).unwrap();
    assert!(
        mout.starts_with("__declspec(noinline) Vector3*\nMan::FUN_140721030("),
        "{mout}"
    );
}

#[test]
fn sanitize_unit_code_strips_already_settled_sections() {
    let raw = "// ---- 0x140001000\nint FUN_140001000() { return 1; }\n\n// ---- 0x140002000\nint FUN_140002000() { return 2; }";
    let cleaned = sanitize_unit_code(raw, 0x140002000, &[0x140001000]);
    assert!(!cleaned.contains("FUN_140001000"));
    assert!(cleaned.contains("FUN_140002000"));
}

#[test]
fn stateless_retry_prompt_and_resolved_model_logging() {
    let retry = build_stateless_retry_prompt(
        &crate::engines::llm::catalog::GLOBAL.clips,
        "# Task\nWrite FUN_140001000",
        1,
        "int FUN_140001000() { return 0; }",
        "It does not build",
        &["try 1: no-build".to_string(), "try 2: differs".to_string()],
    );
    assert!(retry.contains("# Task\nWrite FUN_140001000"));
    assert!(retry.contains("# Previous Attempt (try 1)"));
    assert!(retry.contains("try 1: no-build -> try 2: differs"));
    assert!(retry.contains("int FUN_140001000() { return 0; }"));

    let reply = ModelReply {
        model: Some("gemma-4-31b-it".to_string()),
        ..ModelReply::default()
    };
    let rec = log_call(
        "Thing",
        0x140001000,
        32,
        "L1",
        1,
        "gemma-4-31b-it,gemma-4-26b-a4b-it",
        &reply,
    );
    assert_eq!(rec.model, "gemma-4-31b-it");
}

#[test]
fn compact_header_folds_dummy_vtable_slots_into_vtable_pad_macros() {
    let mut hdr = String::from("struct Object_MI0 {\n  virtual void FUN_1410cc200();\n");
    for i in 1..=62 {
        hdr.push_str(&format!("  virtual void v0_{i}();\n"));
    }
    hdr.push_str("  virtual void FUN_1410cc650(int x);\n};\n");
    let compacted = compact_header_for_prompt(&hdr);
    assert!(compacted.contains("virtual void FUN_1410cc200();"));
    assert!(compacted.contains("VTABLE_PAD_50(p0) VTABLE_PAD_10(p1)"));
    assert!(compacted.contains("virtual void v0_61();"));
    assert!(compacted.contains("virtual void v0_62();"));
    assert!(compacted.contains("virtual void FUN_1410cc650(int x);"));
    assert!(!compacted.contains("virtual void v0_20();"));
}

#[test]
fn dependency_waves_layer_callees_before_callers_and_break_cycles() {
    // Leaves: 1 and 2; 3 calls 1; 4 calls 2 and 3; 5 & 6 mutually call each other.
    let takes = vec![(1, 10), (2, 12), (3, 20), (4, 30), (5, 40), (6, 50)];
    let mut graph = HashMap::new();
    graph.insert(3, BTreeSet::from([1]));
    graph.insert(4, BTreeSet::from([2, 3]));
    graph.insert(5, BTreeSet::from([6]));
    graph.insert(6, BTreeSet::from([5]));
    let waves = dependency_layers(&takes, &graph);
    assert_eq!(waves[0], vec![(1, 10), (2, 12)]);
    assert_eq!(waves[1], vec![(3, 20)]);
    assert_eq!(waves[2], vec![(4, 30)]);
    // Cycle broken deterministically by picking 5 first, then 6 becomes unblocked.
    assert_eq!(waves[3], vec![(5, 40)]);
    assert_eq!(waves[4], vec![(6, 50)]);
}

#[test]
fn merge_headers_three_way_combines_disjoint_adjacent_and_identical_edits() {
    let base = "\
struct NetComp {
  int a;
  char pad[8];
};
struct NetworkManager {
  virtual void FUN_1();
  virtual void FUN_2();
  virtual void FUN_3();
};
";
    // Adjacent method signature edits + separate struct field edit merge cleanly.
    let curr = "\
struct NetComp {
  int a;
  int b;
  char pad[4];
};
struct NetworkManager {
  virtual int FUN_1();
  virtual void FUN_2();
  virtual void FUN_3();
};
";
    let inc = "\
struct NetComp {
  int a;
  char pad[8];
};
struct NetworkManager {
  virtual void FUN_1();
  virtual void FUN_2(int x);
  virtual void FUN_3();
};
";
    let merged = merge_headers_three_way(base, curr, inc).expect("clean merge");
    assert_eq!(
        merged,
        "\
struct NetComp {
  int a;
  int b;
  char pad[4];
};
struct NetworkManager {
  virtual int FUN_1();
  virtual void FUN_2(int x);
  virtual void FUN_3();
};
"
    );

    // Identical duplicate edits from two workers merge once.
    let dup = merge_headers_three_way(base, curr, curr).expect("identical merge");
    assert_eq!(dup, curr);

    // Conflicting edits to the same padding line return None.
    let conflict_inc = "\
struct NetComp {
  int a;
  float f;
  char pad[4];
};
struct NetworkManager {
  virtual void FUN_1();
  virtual void FUN_2();
  virtual void FUN_3();
};
";
    assert!(merge_headers_three_way(base, curr, conflict_inc).is_none());

    // Different pure insertions at the same anchor return None.
    let ins_a = base.replace("  int a;\n", "  int a;\n  int x;\n");
    let ins_b = base.replace("  int a;\n", "  int a;\n  int y;\n");
    assert!(merge_headers_three_way(base, &ins_a, &ins_b).is_none());
}

#[test]
fn compiler_error_hints_quote_existing_redeclarations_and_diagnose_common_errors() {
    let existing = "\
#include \"network/Msg.h\"
extern void* DAT_1423abcd0;
extern int FUN_140001100(void* ctx);
";
    let redecl_err =
        "Msg.cpp(42): error C2371: 'DAT_1423abcd0': redefinition; different basic types";
    let hints = compiler_error_hints_with_source(redecl_err, existing);
    assert!(hints.contains("extern void* DAT_1423abcd0;"), "{hints}");

    let void_err = "Msg.cpp(12): error C2182: 'DAT_1423abcd0': this use of 'void' is not valid";
    assert!(compiler_error_hints(void_err).contains("extern void* DAT_"));

    let ovr_err = "Msg.cpp(15): error C3668: 'Foo::FUN_140001000': method with override specifier 'override' did not override";
    assert!(compiler_error_hints(ovr_err).contains("C3668"));

    let assert_err = "Msg.h(99): error C2338: static_assert failed";
    assert!(compiler_error_hints(assert_err).contains("__builtin_offsetof"));

    let sig_err = "Msg.cpp(20): error C2511: 'void Foo::FUN_140001000(int)': overloaded member function not found";
    assert!(compiler_error_hints(sig_err).contains("C2556"));
}

#[test]
fn resolve_session_header_edit_carries_forward_patches_and_reverts() {
    use model_reply as prompts;
    let on_disk = "#pragma once\nstruct Foo {\n  char pad_0[0x10];\n  void FUN_140001000();\n};\n";
    // Turn 1: patch return type of FUN_140001000.
    let patch1 = prompts::HeaderEdit::Patch(
        "<<<<<<< SEARCH\n  void FUN_140001000();\n=======\n  int FUN_140001000();\n>>>>>>> REPLACE"
            .to_string(),
    );
    let active1 = resolve_session_header_edit(on_disk, None, Some(&patch1))
        .unwrap()
        .expect("patched header");
    assert!(active1.contains("int FUN_140001000();"));

    // Turn 2: model omits header edit -> active trial header carries forward!
    let carried = resolve_session_header_edit(on_disk, Some(&active1), None)
        .unwrap()
        .expect("carried header");
    assert_eq!(carried, active1);

    // Turn 3: incremental patch anchored on Turn 1's active header succeeds!
    let patch2 = prompts::HeaderEdit::Patch(
        "<<<<<<< SEARCH\n  int FUN_140001000();\n=======\n  int FUN_140001000(int x);\n>>>>>>> REPLACE"
            .to_string(),
    );
    let active2 = resolve_session_header_edit(on_disk, Some(&active1), Some(&patch2))
        .unwrap()
        .expect("incrementally patched");
    assert!(active2.contains("int FUN_140001000(int x);"));

    // Turn 4: fallback patch anchored on Turn 1's original on-disk header ALSO succeeds!
    let patch_orig = prompts::HeaderEdit::Patch(
        "<<<<<<< SEARCH\n  void FUN_140001000();\n=======\n  bool FUN_140001000();\n>>>>>>> REPLACE"
            .to_string(),
    );
    let active_orig = resolve_session_header_edit(on_disk, Some(&active2), Some(&patch_orig))
        .unwrap()
        .expect("fallback on-disk patch");
    assert!(active_orig.contains("bool FUN_140001000();"));

    // Turn 5: reverting back to original on-disk header clears active header (`Ok(None)`).
    let revert = prompts::HeaderEdit::Patch(
        "<<<<<<< SEARCH\n  bool FUN_140001000();\n=======\n  void FUN_140001000();\n>>>>>>> REPLACE"
            .to_string(),
    );
    assert_eq!(
        resolve_session_header_edit(on_disk, Some(&active_orig), Some(&revert)).unwrap(),
        None
    );
}

#[test]
fn compact_unit_source_preserves_bare_function_forward_decls() {
    let mut src = String::from("#include \"scripting/GameValue.h\"\n");
    src.push_str(
        "\n\n// ---- 0x140001000\nvoid* FUN_1404c2e70(void* a);\nlong long FUN_1408f7440(void* b);\nvoid* FUN_140999999(void* c);\nvoid FUN_140001000() {\n  FUN_1404c2e70(0);\n}\n",
    );
    // Pad enough sections so compaction activates (> 3200 bytes) and omits 0x140001000.
    for i in 1..=25u64 {
        let addr = 0x140001000 + i * 0x100;
        src.push_str(&format!(
            "\n\n// ---- {addr:#x}\nvoid FUN_{addr:x}() {{\n  // filler comment padding line {i} to exceed compaction threshold cleanly\n  volatile int v = {i};\n  (void)v;\n}}\n"
        ));
    }
    let refs = BTreeSet::from(["FUN_1404c2e70".to_string(), "FUN_1408f7440".to_string()]);
    let compacted =
        compact_unit_source_preserving_decls(&src, 0x1401cd300, &BTreeSet::new(), &refs);
    assert!(
        compacted.contains("void* FUN_1404c2e70(void* a);"),
        "expected bare forward decl preserved:\n{compacted}"
    );
    assert!(
        compacted.contains("long long FUN_1408f7440(void* b);"),
        "expected bare forward decl preserved:\n{compacted}"
    );
    assert!(
        !compacted.contains("FUN_140999999"),
        "unreferenced bare decl should stay omitted:\n{compacted}"
    );
}

#[test]
fn compiler_error_hints_quotes_bare_forward_decl_on_c2556() {
    let existing = "\
#include \"scripting/GameValue.h\"
void* FUN_1404c2e70(void* p);
void GameValue::FUN_140001000() {}
";
    let err = "GameValue.cpp(999): error C2556: '__int64 FUN_1404c2e70(void *)': overloaded function differs only by return type from 'void *FUN_1404c2e70(void *)'";
    let hints = compiler_error_hints_with_source(err, existing);
    assert!(hints.contains("void* FUN_1404c2e70(void* p);"), "{hints}");
}

#[test]
fn divergence_hints_match_sqrt_loop_and_float_patterns() {
    use emulation_check::{Divergence, Report};
    use judge::FunctionCheck;

    let make_res = |detail: Vec<&str>, div: Option<Divergence>| FunctionCheck {
        verdict: "differs".to_string(),
        report: Some(Report {
            verdict: "differs".to_string(),
            seed: 49,
            detail: detail.into_iter().map(str::to_string).collect(),
            runs: 10,
            skipped: 0,
            coverage: 1.0,
            missed: Vec::new(),
            missed_total: 0,
            statuses: std::collections::HashMap::new(),
            stopped: String::new(),
            seconds: 0.1,
            signature: String::new(),
            cached: false,
            divergence: div,
        }),
        ..FunctionCheck::default()
    };

    let mut sqrt_res = make_res(
        vec!["makes 1 calls, the game 0: ours [0x141a02638], game []"],
        None,
    );
    sqrt_res.diff = vec!["+ sqrtss xmm0, xmm0".to_string()];
    assert!(divergence_hints(&sqrt_res).contains("sqrtSS(x)"));
    let sqrt_sym_res = make_res(
        vec!["makes 1 calls, the game 0: ours [sqrtf], game []"],
        None,
    );
    assert!(divergence_hints(&sqrt_sym_res).contains("sqrtSS(x)"));

    let loop_res = make_res(
        vec!["the game's run ends ok , ours fault INSN_INVALID at 0x150000021"],
        None,
    );
    assert!(divergence_hints(&loop_res).contains("unsigned int"));

    let inf_res = make_res(
        vec!["returns 0x368efff8, the game returns 0x7f800000"],
        None,
    );
    assert!(divergence_hints(&inf_res).contains("Floating-point"));

    let plain_res = make_res(vec!["returns 0x2, the game returns 0x1"], None);
    assert!(divergence_hints(&plain_res).is_empty());
}

#[test]
fn yield_queue_and_explicit_unit_jobs_contract() {
    let free_unit = recipe::UnitFile {
        area: "core".to_string(),
        stem: "free_140001000".to_string(),
        name: "free_140001000".to_string(),
        rows: (0..8)
            .map(|i| recipe::UnitFunction {
                address: 0x140001000 + i * 0x20,
                bytes: 64,
                state: recipe::FunctionState::Open,
                ..recipe::UnitFunction::default()
            })
            .collect(),
    };
    let class_unit = recipe::UnitFile {
        area: "core".to_string(),
        stem: "Entity".to_string(),
        name: "Entity".to_string(),
        ..free_unit.clone()
    };
    // Default `--unit-jobs 1` never fans out silently inside `free_*` or class units.
    assert_eq!(
        super::super::state::effective_unit_jobs(&free_unit, 1, 8, 8),
        1
    );
    assert_eq!(
        super::super::state::effective_unit_jobs(&class_unit, 1, 8, 8),
        1
    );
    // Explicit `--unit-jobs M` is honored and clamped to eligible takes.
    assert_eq!(
        super::super::state::effective_unit_jobs(&free_unit, 4, 8, 8),
        4
    );
    assert_eq!(
        super::super::state::effective_unit_jobs(&free_unit, 6, 8, 3),
        3
    );

    let clusters = std::collections::HashMap::from([(0x140001000u64, 5usize)]);
    let fanout = std::collections::HashMap::new();
    let deps = std::collections::HashMap::new();
    assert_eq!(
        super::super::state::yield_queue::tier_for_unit_test(&free_unit, &clusters, &fanout, &deps),
        0
    );
}

#[test]
fn symbol_macro_guard_blocks_fun_macros_and_sanitize_strips_banners() {
    use super::super::fixers::{forbidden_symbol_macro, raw_offsets, sanitize_unit_code};
    let free_unit = recipe::UnitFile {
        area: "shared".to_string(),
        stem: "free_140033af0".to_string(),
        name: "free_140033af0".to_string(),
        rows: Vec::new(),
    };
    assert!(
        !forbidden_symbol_macro("#define FUN_140033d50 FUN_140034df0\n").is_empty(),
        "must reject #define FUN_14..."
    );
    assert!(
        !forbidden_symbol_macro("  #  undef FUN_140033d50\nvoid FUN_140033d50() {}").is_empty(),
        "must reject #undef FUN_14..."
    );
    assert!(
        !raw_offsets(&free_unit, "#undef FUN_140033d50\nvoid FUN_140033d50() {}").is_empty(),
        "raw_offsets must enforce symbol macro guard even on free units"
    );
    assert!(
        forbidden_symbol_macro(
            "// #define FUN_140033d50 comment\n#define HELPER_CONST 1\n#define FUN_140eeef70_V1(n) virtual void vs_##n();\n"
        )
        .is_empty(),
        "comments, normal macros, and suffixed helper macros stay allowed"
    );
    let cleaned = sanitize_unit_code(
        "// ---- 0x140033d50\n// ---- 0x140034df0\nvoid FUN_140033d50() {}",
        0x140033d50,
        &[0x140033af0],
    );
    assert_eq!(cleaned, "void FUN_140033d50() {}");
}
