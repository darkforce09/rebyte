//! Offline unit tests for mandatory Kuna installation checks, pure-C `--assert` generation,
//! JSON output parsing, and COFF `.obj` structural diffing.

use std::path::Path;

use rebyte_storage::GhidraExtractedField;

use super::assertions::{KunaAssertionInput, KunaCalleeProto, build_assertions, pure_c_prototype};
use super::obj_diff::{diff_trial_obj_with, format_kuna_obj_diff};
use super::runner::{KunaBatchOutput, KunaFunctionOutput, KunaRunner, parse_kuna_json};
use super::semantic_diff::{BodyLine, body_lines, cut_at_landmarks, diff_lines, normalize_line};
use super::{KUNA_COMMIT, require_kuna_for};

struct MockRunner {
    out: KunaBatchOutput,
}

impl KunaRunner for MockRunner {
    fn decompile_pe64(
        &self,
        _exe_path: &Path,
        _addrs: &[u64],
        _assertions: Option<&super::assertions::KunaAssertions>,
    ) -> Result<KunaBatchOutput, crate::Error> {
        Ok(self.out.clone())
    }

    fn decompile_coff_obj(&self, _obj_path: &Path) -> Result<KunaBatchOutput, crate::Error> {
        Ok(self.out.clone())
    }
}

#[test]
fn require_kuna_enforces_binary_x86_sla_and_pinned_commit() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join(".repository_root"), "").unwrap();

    // Missing binary fails loudly with `rebyte setup` guidance.
    let err = require_kuna_for(root).unwrap_err().to_string();
    assert!(err.contains("rebyte setup"), "{err}");

    let bin = rebyte_core::workspace::kuna_bin_for(root);
    let specs_x86 = rebyte_core::workspace::kuna_specs_dir_for(root)
        .join("Ghidra")
        .join("Processors")
        .join("x86")
        .join("data")
        .join("languages");
    std::fs::create_dir_all(&specs_x86).unwrap();
    std::fs::write(&bin, b"stub").unwrap();
    // Missing `.sla` fails.
    assert!(require_kuna_for(root).is_err());

    std::fs::write(specs_x86.join("x86-64.sla"), b"sla").unwrap();
    // Missing/wrong commit fails.
    std::fs::write(
        rebyte_core::workspace::kuna_commit_path_for(root),
        "deadbeef\n",
    )
    .unwrap();
    assert!(require_kuna_for(root).is_err());

    std::fs::write(
        rebyte_core::workspace::kuna_commit_path_for(root),
        format!("{KUNA_COMMIT}\n"),
    )
    .unwrap();
    let install = require_kuna_for(root).expect("valid kuna install");
    assert_eq!(install.commit, KUNA_COMMIT);
}

#[test]
fn assertions_emit_pure_c_struct_callee_bounds_and_never_override_target_bounds() {
    let out = build_assertions(&KunaAssertionInput {
        class_name: Some("Editor3D::Attributes".to_string()),
        target_addrs: vec![0x1405ac8e0],
        fields: vec![
            GhidraExtractedField {
                class_name: "Editor3D::Attributes".to_string(),
                offset: 0x8,
                field_name: "health".to_string(),
                field_type: "float".to_string(),
                default_value: String::new(),
                origin: "archive".to_string(),
                source_va: 0x1405ac8e0,
            },
            GhidraExtractedField {
                class_name: "Editor3D::Attributes".to_string(),
                offset: 0x10,
                field_name: "owner".to_string(),
                field_type: "const Object*".to_string(),
                default_value: String::new(),
                origin: "archive".to_string(),
                source_va: 0x1405ac8e0,
            },
        ],
        callee_protos: vec![
            // Target address passed accidentally as callee MUST NOT emit `function` range!
            KunaCalleeProto {
                address: 0x1405ac8e0,
                bytes: 16,
                cpp_signature: "void Editor3D::Attributes::FUN_1405ac8e0(void* a)".to_string(),
                comment_hint: None,
            },
            // Non-target callee MUST emit `function <start>-<end>=FUN_...` BEFORE `prototype`.
            KunaCalleeProto {
                address: 0x14037f750,
                bytes: 0x40,
                cpp_signature: "int Foo::FUN_14037f750(const RString& name, float v) const"
                    .to_string(),
                comment_hint: None,
            },
        ],
    });
    assert!(out.text.contains("typedef struct Editor3D_Attributes {"));
    assert!(out.text.contains("float health;"));
    assert!(out.text.contains("void * owner;"));
    assert!(out.text.contains("type a0 Editor3D_Attributes *"));
    assert!(!out.text.contains("function 0x1405ac8e0-"), "{}", out.text);
    let fn_pos = out
        .text
        .find("function 0x14037f750-0x14037f790=FUN_14037f750")
        .expect("callee function bound");
    let proto_pos = out
        .text
        .find("prototype 0x14037f750 int FUN_14037f750(void *this_ptr, void * p0, float p1)")
        .expect("pure-C callee prototype");
    assert!(fn_pos < proto_pos);
    assert_eq!(out.sha256.len(), 64);

    assert_eq!(
        pure_c_prototype(0x140001000, "void* FUN_140001000(int n)").as_deref(),
        Some("void * FUN_140001000(int p0)")
    );
}

#[test]
fn parse_json_and_obj_diff_work_offline() {
    let raw = r#"{
        "functions": [{"address": 5370019376, "name": "FUN_14013fe30", "code": "void FUN_14013fe30() {\n  return;\n}"}],
        "assertions": [{"status": "applied"}, {"status": "rejected"}]
    }"#;
    let parsed = parse_kuna_json(raw).expect("parse json");
    assert_eq!(parsed.assertions_applied, 1);
    assert_eq!(parsed.assertions_rejected, 1);
    assert_eq!(parsed.functions.len(), 1);

    let orig = "typedef struct A A;\nstruct A {\n  int x;\n};\n\nint FUN_140001000(int x) {\n  if (x > 32)\n    return x + 1;\n  return 0;\n}\n";
    let ours = "int FUN_140001000(int x) {\n  if (x >= 32)\n    return x + 2;\n  return 0;\n}\n";
    let diff = format_kuna_obj_diff(orig, ours, 20).expect("structural diff");
    assert!(diff.contains("- if (x > 32)"), "{diff}");
    assert!(diff.contains("+ if (x >= 32)"), "{diff}");

    let mock = MockRunner {
        out: KunaBatchOutput {
            functions: vec![KunaFunctionOutput {
                address: 0,
                name: "Foo::FUN_140001000".to_string(),
                code: Some(ours.to_string()),
                error: None,
            }],
            assertions_applied: 0,
            assertions_rejected: 0,
        },
    };
    let mocked = diff_trial_obj_with(&mock, Path::new("fake.obj"), 0x140001000, orig)
        .expect("mock obj diff");
    assert!(mocked.contains("Structural Decompiler Diff"));
}

#[test]
fn normalize_line_equates_both_sides_synthetic_names() {
    let orig = "v13 = (unsigned int *)sub_140b81ad0(&a0[0x30],v34);";
    let recomp = "v9 = (unsigned int *)EPEItem::FUN_140b81ad0(&((char *)this)[0x30],v29);";
    assert_eq!(normalize_line(orig), "V = FN_140b81ad0(&A0[0x30],V);");
    assert_eq!(normalize_line(orig), normalize_line(recomp));
    assert_eq!(
        normalize_line("if (!(dat_141aab200 < v1 * v2)) goto label_1406aa9b4;"),
        "if (!(DAT < V * V)) goto LBL;"
    );
    // Multiplication of words is not a cast; calls keep their argument parentheses.
    assert_eq!(normalize_line("x = (v3 * v4);"), "x = (V * V);");
    assert_eq!(normalize_line("f(v1);"), "f(V);");
    assert_eq!(normalize_line("p = 0x141aab200;"), "p = SYM;");
}

fn lines(texts: &[&str]) -> Vec<BodyLine> {
    texts
        .iter()
        .map(|t| BodyLine {
            raw: (*t).to_string(),
            norm: normalize_line(t),
        })
        .collect()
}

#[test]
fn body_lines_skip_preamble_and_local_declarations() {
    let code = "typedef int x;\nvoid f(void *a0)\n{\n  int **v1; // rbx\n  float v4; // xmm0\n  v1 = sub_140000010(a0);\n}\n";
    let body: Vec<String> = body_lines(code).into_iter().map(|l| l.norm).collect();
    assert_eq!(
        body,
        vec!["void f(void *A0)", "{", "V = FN_140000010(A0);", "}"]
    );
}

#[test]
fn landmarks_cut_only_where_both_sides_call_them() {
    let orig = lines(&[
        "a();",
        "FUN_140000001();",
        "b();",
        "FUN_140000002();",
        "c();",
    ]);
    let recomp = lines(&["a();", "FUN_140000001();", "b();", "c();"]);
    let (kept, o, r) = cut_at_landmarks(&orig, &recomp, &[0x140000001, 0x140000002]);
    assert_eq!(kept, vec![0]);
    assert_eq!(o, vec![0..1, 1..5]);
    assert_eq!(r, vec![0..1, 1..4]);
}

#[test]
fn diff_lines_reports_similarity_and_hunks_with_context() {
    let orig = lines(&["a;", "b;", "c;", "d;", "e;", "f;"]);
    let recomp = lines(&["a;", "b;", "X;", "d;", "e;", "f;"]);
    let diff = diff_lines(&orig, &recomp, 1);
    assert_eq!(diff.matched, 5);
    assert!((diff.similarity_pct - 100.0 * 10.0 / 12.0).abs() < 1e-9);
    assert_eq!(diff.lines, vec!["  b;", "+ X;", "- c;", "  d;"]);
    assert!(diff_lines(&orig, &orig, 2).lines.is_empty());
}
