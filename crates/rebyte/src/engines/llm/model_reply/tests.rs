//! Unit tests for fenced reply block extraction and header search/replace patching.

use super::*;

#[test]
fn unit_and_header_blocks() {
    let reply = "text\n```cpp\n// HEADER\n#pragma once\nstruct A {};\n```\nmore\n```cpp\n// UNIT\n#include \"x.h\"\nint FUN_140000000() { return 1; }\n```\n";
    let (header, unit) = blocks_of(reply);
    assert_eq!(header.as_deref(), Some("#pragma once\nstruct A {};"));
    assert_eq!(unit.as_deref(), Some("int FUN_140000000() { return 1; }"));
}

#[test]
fn a_single_unmarked_block_is_the_unit() {
    assert_eq!(
        blocks_of("```cpp\nint f() { return 2; }\n```"),
        (None, Some("int f() { return 2; }".to_string()))
    );
}

#[test]
fn unmarked_blocks_after_the_first_are_ignored() {
    let reply = "```cpp\nint a() { return 1; }\n```\n```cpp\nint b() { return 2; }\n```\n";
    let (_, unit) = blocks_of(reply);
    assert_eq!(unit.as_deref(), Some("int a() { return 1; }"));
}

#[test]
fn marked_unit_overwrites_an_unmarked_block() {
    let reply = "```cpp\nint a() { return 1; }\n```\n```cpp\n// UNIT\nint b() { return 2; }\n```\n";
    let (_, unit) = blocks_of(reply);
    assert_eq!(unit.as_deref(), Some("int b() { return 2; }"));
}

#[test]
fn resilient_fences_accept_crlf_trailing_spaces_and_outer_markers() {
    let crlf = "// HEADER\r\n```C++  \r\n#pragma once\r\nstruct X {};\r\n```\r\n// UNIT\r\n```c \r\nint FUN_140001000() { return 7; }\r\n```\r\n";
    let (header, unit) = blocks_of(crlf);
    assert_eq!(header.as_deref(), Some("#pragma once\nstruct X {};"));
    assert_eq!(unit.as_deref(), Some("int FUN_140001000() { return 7; }"));
}

#[test]
fn blocks_of_skips_preceding_tool_blocks() {
    let reply = "Checking:\n```tool\n{\"tool\": \"check\", \"runs\": 250}\n```\n```cpp\n// UNIT\nint FUN_140001000() { return 5; }\n```\n";
    let (header, unit) = blocks_of(reply);
    assert!(header.is_none());
    assert_eq!(unit.as_deref(), Some("int FUN_140001000() { return 5; }"));
}

#[test]
fn header_patch_parses_applies_multi_hunk_and_rejects_ambiguous() {
    let reply = r#"
```cpp
// HEADER_PATCH
<<<<<<< SEARCH
  char pad_10[0x10];
=======
  int m_10;
  char pad_14[0x0c];
>>>>>>> REPLACE
<<<<<<< SEARCH
  void FUN_140001000();
};
=======
  void FUN_140001000();
  int FUN_140001050();
};
>>>>>>> REPLACE
```
```cpp
// UNIT
int Foo::FUN_140001050() { return m_10; }
```
"#;
    let (edit, unit) = blocks_of_with_patch(reply);
    assert_eq!(
        unit.as_deref(),
        Some("int Foo::FUN_140001050() { return m_10; }")
    );
    let HeaderEdit::Patch(patch) = edit.expect("patch parsed") else {
        panic!("expected HeaderEdit::Patch");
    };
    let current = "\
#pragma once
struct Foo {
  int m_0;
  char pad_10[0x10];
  void FUN_140001000();
};
";
    let patched = apply_header_patch(current, &patch).expect("patch applies");
    assert!(patched.contains("int m_10;\n  char pad_14[0x0c];"));
    assert!(patched.contains("int FUN_140001050();"));
    assert!(patched.ends_with('\n'));

    // Ambiguous hunk is rejected cleanly.
    let dup_hdr = "struct A {\n  int x;\n};\nstruct B {\n  int x;\n};\n";
    let ambig_patch = "<<<<<<< SEARCH\n  int x;\n=======\n  float x;\n>>>>>>> REPLACE";
    let err = apply_header_patch(dup_hdr, ambig_patch).unwrap_err();
    assert!(err.contains("ambiguous"), "{err}");

    // Fallback to compacted header works when patch quotes VTABLE_PAD.
    let raw_hdr = "struct V {\n  virtual void v0_1();\n  int m_8;\n};\n";
    let compact_hdr = "struct V {\n  VTABLE_PAD_10(p0)\n  int m_8;\n};\n";
    let vpad_patch = "<<<<<<< SEARCH\n  VTABLE_PAD_10(p0)\n  int m_8;\n=======\n  VTABLE_PAD_10(p0)\n  float m_8;\n>>>>>>> REPLACE";
    let via_compact =
        apply_header_patch_with_fallback(raw_hdr, Some(compact_hdr), vpad_patch).unwrap();
    assert!(via_compact.contains("float m_8;"));

    // Diff fence tag with HEADER_PATCH works too.
    let diff_reply = "```diff\n// HEADER_PATCH\n<<<<<<< SEARCH\n  int m_8;\n=======\n  float m_8;\n>>>>>>> REPLACE\n```\n```cpp\n// UNIT\nfloat f() { return 0.0f; }\n```";
    let (diff_edit, diff_unit) = blocks_of_with_patch(diff_reply);
    assert!(matches!(diff_edit, Some(HeaderEdit::Patch(_))));
    assert_eq!(diff_unit.as_deref(), Some("float f() { return 0.0f; }"));

    // Packed single-line header (GameValue.h shape) patches cleanly via single-statement fallback.
    let packed_hdr = "#pragma once\nclass GameValue {\npublic:\n  void FUN_14014dd00();void FUN_140588d00();void FUN_1417b1c20();\n};\n";
    let packed_patch = "<<<<<<< SEARCH\n  void FUN_140588d00();\n=======\n  GameValue* FUN_140588d00(GameValue* other);\n>>>>>>> REPLACE";
    let packed_out = apply_header_patch(packed_hdr, packed_patch).expect("packed patch applies");
    assert!(
        packed_out.contains(
            "void FUN_14014dd00();GameValue* FUN_140588d00(GameValue* other);void FUN_1417b1c20();"
        ),
        "{packed_out}"
    );

    // Empty // HEADER_PATCH block before a valid // UNIT block is ignored instead of failing.
    let empty_patch_reply =
        "```cpp\n// HEADER_PATCH\n```\n```cpp\n// UNIT\nvoid FUN_140447050() {}\n```";
    let (empty_edit, empty_unit) = blocks_of_with_patch(empty_patch_reply);
    assert!(empty_edit.is_none());
    assert_eq!(empty_unit.as_deref(), Some("void FUN_140447050() {}"));
}

fn test_class_unit(name: &str) -> rebyte_core::units::UnitFile {
    rebyte_core::units::UnitFile {
        area: "render".to_string(),
        stem: name.to_string(),
        name: name.to_string(),
        ..rebyte_core::units::UnitFile::default()
    }
}

#[test]
fn raw_offsets_handles_utf8_comments_strings_and_hardened_bypasses() {
    let unit = test_class_unit("Light");

    // Multi-byte UTF-8 and comments/strings must never panic or trigger false positives.
    assert_eq!(
        raw_offsets(
            &unit,
            "// café (char*)this reinterpret_cast<uint8_t*>(this)\n\
             /* naïve struct LightHelper : public Light {} */\n\
             const char* msg = \"(uint8_t*)this (size_t)(this)\";\n\
             int n = 1'000; char c = 'x';\n\
             *(void**)this = &DAT_140001000;\n\
             *(const void**)this = &DAT_140002000;\n\
             int x = (int)this;\n\
             return m_10;"
        ),
        ""
    );

    // Byte-pointer cast variants.
    for bad in [
        "return *(int*)((uint8_t*)this + 0x10);",
        "return *(int*)((const uint8_t*)this + 0x10);",
        "return *(int*)((uint8_t const*)this + 0x10);",
        "return *(int*)((int8_t*)this + 0x10);",
        "return *(int*)((signed char*)this + 0x10);",
        "return *(int*)((byte*)this + 0x10);",
        "return *(int*)((BYTE*)this + 0x10);",
        "return *(int*)((std::byte*)this + 0x10);",
        "return *(int*)((char* const)this + 0x10);",
    ] {
        assert!(
            !raw_offsets(&unit, bad).is_empty(),
            "expected refusal for: {bad}"
        );
    }

    // Integer cast variants (including multi-space spellings).
    for bad in [
        "auto p = (size_t)this + 8;",
        "auto p = (std::size_t)this + 8;",
        "auto p = (ptrdiff_t)this + 8;",
        "auto p = (std::uintptr_t)this + 8;",
        "auto p = (std::intptr_t)this + 8;",
        "auto p = (uint64_t)this + 8;",
        "auto p = (int64_t)this + 8;",
        "auto p = (std::uint64_t)this + 8;",
        "auto p = (std::int64_t)this + 8;",
        "auto p = (ULONG_PTR)this + 8;",
        "auto p = (UINT_PTR)this + 8;",
        "auto p = (INT_PTR)this + 8;",
        "auto p = (DWORD_PTR)this + 8;",
        "auto p = (DWORD64)this + 8;",
        "auto p = (QWORD)this + 8;",
        "auto p = (unsigned  long  long)this + 8;",
    ] {
        assert!(
            !raw_offsets(&unit, bad).is_empty(),
            "expected refusal for: {bad}"
        );
    }

    // Balanced parentheses around `this` and UTF-8 adjacent to a real bypass.
    for bad in [
        "return *(int*)((char*)(this) + 8);",
        "return *(int*)((char*)((this)) + 8);",
        "return *(int*)((uint8_t*)(this) + 8);",
        "auto p = (size_t)(this) + 8;",
        "auto p = reinterpret_cast<char*>((this)) + 8;",
        "/* café */ int é = 0; return *(int*)((uint8_t*)(this) + 8);",
    ] {
        assert!(
            !raw_offsets(&unit, bad).is_empty(),
            "expected refusal for: {bad}"
        );
    }
}

#[test]
fn inject_noinline_ignores_comments_siblings_and_string_braces() {
    let with_comment_and_sibling = "\
// Note: __declspec(noinline) was used on a sibling\n\
__declspec(noinline) void FUN_140001000() {\n\
  const char* brace = \"{\"; // }\n\
}\n\
void MY_FUN_140002000() {}\n\
void FUN_140002000(int x) {\n\
  FUN_140001000();\n\
}\n";
    let injected = inject_noinline(with_comment_and_sibling, 0x140002000)
        .expect("target should still receive __declspec(noinline)");
    assert!(
        injected.contains("__declspec(noinline) void FUN_140002000(int x) {"),
        "{injected}"
    );
    assert!(
        !injected.contains("__declspec(noinline) void MY_FUN_140002000"),
        "{injected}"
    );
    assert!(inject_noinline(&injected, 0x140002000).is_none());

    let already_prev_line = "__declspec(noinline)\nint\nFoo::FUN_140003000() { return 1; }\n";
    assert!(inject_noinline(already_prev_line, 0x140003000).is_none());
}

#[test]
fn header_fields_splits_padding_and_adds_methods_and_asserts() {
    let hdr = "#pragma once\nstruct Entity {\n  void* vftable;\n  char pad_8[0x20];\n};\n";
    let reply = "```cpp\n// HEADER_FIELDS\nFIELD Entity 0x10 float m_10;\nFIELD Entity 0x18 void* m_18;\nMETHOD Entity float FUN_140001000();\n```\n```cpp\n// UNIT\nfloat Entity::FUN_140001000() { return m_10; }\n```\n";
    let (edit, unit) = blocks_of_with_patch(reply);
    assert!(matches!(edit, Some(HeaderEdit::Fields(_))));
    assert_eq!(
        unit.as_deref(),
        Some("float Entity::FUN_140001000() { return m_10; }")
    );
    let updated = resolve_header_edit(hdr, edit.as_ref())
        .expect("header fields resolve")
        .expect("changed");
    assert!(updated.contains("char pad_8[0x8];"), "{updated}");
    assert!(updated.contains("float m_10;"), "{updated}");
    assert!(updated.contains("char pad_14[0x4];"), "{updated}");
    assert!(updated.contains("void* m_18;"), "{updated}");
    assert!(updated.contains("char pad_20[0x8];"), "{updated}");
    assert!(updated.contains("float FUN_140001000();"), "{updated}");
    assert!(
        updated.contains("static_assert(__builtin_offsetof(Entity, m_10) == 0x10"),
        "{updated}"
    );
}

#[test]
fn header_patch_fuzzy_whitespace_fallback_matches_pointer_spacing() {
    let hdr = "struct Foo {\n  int * m_ptr;\n  float m_val;\n};\n";
    let patch = "<<<<<<< SEARCH\n  int* m_ptr;\n=======\n  void* m_ptr;\n>>>>>>> REPLACE";
    let out = apply_header_patch(hdr, patch).expect("fuzzy patch");
    assert!(out.contains("void* m_ptr;"), "{out}");
}

#[test]
fn auto_repair_sanitizes_ghidra_types_and_fixes_no_build_mechanically() {
    let dirty = "static undefined8 Foo::FUN_140001000(uint n, undefined4* p) override {\n  // undefined8 in comment stays\n  return (ulonglong)n + *p;\n}\n";
    let clean = pre_compile_sanitize(dirty, 0x140001000);
    assert!(!clean.starts_with("static "), "{clean}");
    assert!(!clean.contains("override"), "{clean}");
    assert!(
        clean.contains("unsigned long long Foo::FUN_140001000(unsigned int n, unsigned int* p)"),
        "{clean}"
    );
    assert!(clean.contains("// undefined8 in comment stays"), "{clean}");

    let raw_src = "extern int DAT_141000000;\n";
    let candidate = "extern void* DAT_141000000;\nvoid FUN_140001000(uint8_t* p) { void* x = DAT_142000000; new (p) int(1); }\n";
    let msvc = concat!(
        "unit.cpp(2): error C2065: 'uint8_t': undeclared identifier\n",
        "unit.cpp(2): error C2065: 'DAT_142000000': undeclared identifier\n",
        "unit.cpp(1): error C2371: 'DAT_141000000': redefinition; different basic types\n",
        "unit.cpp(2): error C2660: 'operator new': function does not take 2 arguments\n",
    );
    let rep = repair_no_build(candidate, None, raw_src, msvc, 0x140001000).expect("repair");
    assert!(
        rep.code.contains("typedef unsigned char uint8_t;"),
        "{}",
        rep.code
    );
    assert!(
        rep.code.contains("extern void* DAT_142000000;"),
        "{}",
        rep.code
    );
    assert!(
        rep.code
            .contains("operator new(unsigned long long, void* p)"),
        "{}",
        rep.code
    );
    assert!(
        !rep.code.contains("extern void* DAT_141000000;"),
        "{}",
        rep.code
    );

    // C3829: misplaced [[noreturn]] stripped cleanly.
    let noreturn_src = "void FUN_140001000 [[noreturn]] () { for (;;) {} }\n";
    let c3829 =
        "unit.cpp(1): error C3829: attribute 'noreturn' cannot be applied to a declaration\n";
    let rep_nr = repair_no_build(noreturn_src, None, "", c3829, 0x140001000).expect("c3829 repair");
    assert!(!rep_nr.code.contains("[[noreturn]]"), "{}", rep_nr.code);

    // Rule 7 (C2065): opaque struct used exclusively by pointer gets `struct <Ident>;`,
    // while value types (`RStringOwned str;`), `sizeof(...)`, and ALL_CAPS macros are skipped.
    let opaque_src = concat!(
        "extern void FUN_1408f74d0(void* a, Param2_1408f74d0* b, const FUN_1402d0d00_Obj* c);\n",
        "void FUN_1408faab0(void* a, void* b, void* c) {\n",
        "  RStringOwned str;\n",
        "  int sz = sizeof(SizedObj) + MAX_ITEMS;\n",
        "  FUN_1408f74d0(a, (Param2_1408f74d0*)b, (const FUN_1402d0d00_Obj*)c);\n",
        "}\n",
    );
    let c2065_errs = concat!(
        "unit.cpp(1): error C2065: 'Param2_1408f74d0': undeclared identifier\n",
        "unit.cpp(1): error C2065: 'FUN_1402d0d00_Obj': undeclared identifier\n",
        "unit.cpp(3): error C2065: 'RStringOwned': undeclared identifier\n",
        "unit.cpp(4): error C2065: 'SizedObj': undeclared identifier\n",
        "unit.cpp(4): error C2065: 'MAX_ITEMS': undeclared identifier\n",
    );
    let rep_op =
        repair_no_build(opaque_src, None, "", c2065_errs, 0x1408faab0).expect("c2065 opaque");
    assert!(
        rep_op.code.contains("struct Param2_1408f74d0;"),
        "{}",
        rep_op.code
    );
    assert!(
        rep_op.code.contains("struct FUN_1402d0d00_Obj;"),
        "{}",
        rep_op.code
    );
    assert!(
        !rep_op.code.contains("struct RStringOwned;"),
        "{}",
        rep_op.code
    );
    assert!(!rep_op.code.contains("struct SizedObj;"), "{}", rep_op.code);
    assert!(
        !rep_op.code.contains("struct MAX_ITEMS;"),
        "{}",
        rep_op.code
    );

    // Rule 8 (C3640): local virtual struct hoisted directly above enclosing function (after externs).
    let local_virt = concat!(
        "extern void FUN_140000100(void*);\n",
        "int GameValue::FUN_1404dac70(void* p) {\n",
        "  struct TypeObj {\n",
        "    virtual void s0();\n",
        "    virtual int GetType();\n",
        "  };\n",
        "  return ((TypeObj*)p)->GetType();\n",
        "}\n",
    );
    let c3640_err = "GameValue.cpp(4): error C3640: 'GameValue::FUN_1404dac70::TypeObj::s0': a referenced or virtual member function of a local class must be defined\n";
    let rep_c3640 =
        repair_no_build(local_virt, None, "", c3640_err, 0x1404dac70).expect("c3640 hoist");
    let ext_pos = rep_c3640.code.find("extern void FUN_140000100").unwrap();
    let struct_pos = rep_c3640.code.find("struct TypeObj {").unwrap();
    let fn_pos = rep_c3640.code.find("int GameValue::FUN_1404dac70").unwrap();
    assert!(
        ext_pos < struct_pos && struct_pos < fn_pos,
        "{}",
        rep_c3640.code
    );
    // Does not hoist when raw_source already defines `struct TypeObj`.
    assert!(
        repair_no_build(
            local_virt,
            None,
            "struct TypeObj { int x; };\n",
            c3640_err,
            0x1404dac70
        )
        .is_none()
    );
}

#[test]
fn unfenced_fun_unit_fallback_recovers_plain_cpp_and_ignores_prose() {
    let plain = "Here is the reconstructed function:\n\nint Foo::FUN_14012ab30(int x) {\n  if (x > 0) {\n    return x + 1;\n  }\n  return 0;\n}\n\nLet me know if you need changes.\n";
    let (edit, unit) = blocks_of_with_patch(plain);
    assert!(edit.is_none());
    let code = unit.expect("unfenced FUN_14... recovered");
    assert!(
        code.starts_with("int Foo::FUN_14012ab30(int x) {"),
        "{code}"
    );
    assert!(code.ends_with('}'), "{code}");
    assert!(!code.contains("Let me know"), "{code}");

    let prose_only = "I think FUN_14012ab30 probably computes a hash, but I need more context.";
    let (edit2, unit2) = blocks_of_with_patch(prose_only);
    assert!(edit2.is_none());
    assert!(unit2.is_none());
}

#[test]
fn extern_guard_flags_arity_mismatch_as_hard_clash_and_reconciles_same_arity_drift() {
    use std::collections::HashMap;

    use crate::engines::binary::object_file::{
        CODE, ObjectFile, Section, Symbol, primary_fun_address,
    };

    assert_eq!(
        primary_fun_address("?FUN_14029bf40@@YAXPEAX@Z"),
        Some(0x14029bf40)
    );
    assert_eq!(primary_fun_address("FUN_14029bf40"), Some(0x14029bf40));
    assert_eq!(
        primary_fun_address("?FUN_14029bf40_helper@@YAXPEAX@Z"),
        None
    );
    assert_eq!(primary_fun_address("??_7Foo@@6B@"), None);

    let make_coff = |ext_sym: &str, def_sym: &str| {
        ObjectFile::new(
            vec![Section {
                name: ".text$mn".to_string(),
                data: vec![0xc3],
                flags: CODE,
                relocs: Vec::new(),
            }],
            vec![
                Some(Symbol {
                    name: ext_sym.to_string(),
                    value: 0,
                    section: 0,
                    kind: 0x20,
                    storage: 2,
                }),
                Some(Symbol {
                    name: def_sym.to_string(),
                    value: 0,
                    section: 1,
                    kind: 0x20,
                    storage: 2,
                }),
            ],
        )
    };

    // 1. Exact Batch #262 failure (`free_140299140.cpp`): earlier `extern` declares 1 param,
    //    new definition takes 2 params -> HardClash (would create silent C++ overload).
    let ext_1 = "?FUN_14029bf40@@YAXPEAX@Z";
    let def_2 = "?FUN_14029bf40@@YAXPEAXH@Z";
    let coff_arity = make_coff(ext_1, def_2);
    assert_eq!(coff_arity.conflicting_fun_overloads().len(), 1);
    let undec_arity = HashMap::from([
        (
            ext_1.to_string(),
            "void __cdecl FUN_14029bf40(void * __ptr64)".to_string(),
        ),
        (
            def_2.to_string(),
            "void __cdecl FUN_14029bf40(void * __ptr64,int)".to_string(),
        ),
    ]);
    let src_arity = concat!(
        "extern void FUN_14029bf40(void* a);\n",
        "void FUN_140299140(void* p) { FUN_14029bf40(p); }\n",
        "void FUN_14029bf40(void* a, int flags) { if (flags) *(int*)a = 1; }\n",
    );
    let clash = inspect_same_tu_extern_clash(&coff_arity, src_arity, 0x14029bf40, &undec_arity);
    assert!(
        matches!(
            clash,
            Some(ExternClash::HardClash {
                address: 0x14029bf40,
                ..
            })
        ),
        "expected HardClash, got {clash:?}"
    );

    // 2. Same-arity pointer drift (`void*` vs `int*`): Reconcilable so scratch re-verification can
    //    update the stale `extern` and re-verify every calling sibling.
    let def_int_ptr = "?FUN_14029bf40@@YAXPEAH@Z";
    let coff_same_arity = make_coff(ext_1, def_int_ptr);
    let undec_same_arity = HashMap::from([
        (
            ext_1.to_string(),
            "void __cdecl FUN_14029bf40(void * __ptr64)".to_string(),
        ),
        (
            def_int_ptr.to_string(),
            "void __cdecl FUN_14029bf40(int * __ptr64)".to_string(),
        ),
    ]);
    let src_same_arity = concat!(
        "extern void FUN_14029bf40(void* a);\n",
        "void FUN_140299140(void* p) { FUN_14029bf40(p); }\n",
        "void FUN_14029bf40(int* a) { *a = 1; }\n",
    );
    let clash2 = inspect_same_tu_extern_clash(
        &coff_same_arity,
        src_same_arity,
        0x14029bf40,
        &undec_same_arity,
    );
    let ExternClash::Reconcilable {
        stale_extern,
        replacement_extern,
        ..
    } = clash2.expect("expected Reconcilable")
    else {
        panic!("expected Reconcilable");
    };
    let rewritten =
        rewrite_stale_extern(src_same_arity, &stale_extern, &replacement_extern).expect("rewrite");
    assert!(
        rewritten.contains("extern void FUN_14029bf40(int* a);"),
        "{rewritten}"
    );
    assert!(
        !rewritten.contains("extern void FUN_14029bf40(void* a);"),
        "{rewritten}"
    );

    // 3. Matching signature (single symbol in COFF) produces no clash.
    let coff_clean = ObjectFile::new(
        vec![Section {
            name: ".text$mn".to_string(),
            data: vec![0xc3],
            flags: CODE,
            relocs: Vec::new(),
        }],
        vec![Some(Symbol {
            name: ext_1.to_string(),
            value: 0,
            section: 1,
            kind: 0x20,
            storage: 2,
        })],
    );
    assert!(
        inspect_same_tu_extern_clash(&coff_clean, src_same_arity, 0x14029bf40, &undec_same_arity)
            .is_none()
    );

    // 4. Purely external (`section == 0` only) declarations of an out-of-TU callee in separate
    //    L0 namespaces (`l0_140044850::FUN_140132760` vs `l0_140044980::FUN_140132760`) must NOT
    //    trigger a false-positive same-TU overload clash.
    let coff_l0_externs = ObjectFile::new(
        vec![Section {
            name: ".text$mn".to_string(),
            data: vec![0xc3],
            flags: CODE,
            relocs: Vec::new(),
        }],
        vec![
            Some(Symbol {
                name: "?FUN_140132760@l0_140044850@@YAPEAHPEA_JPEAHPEAX@Z".to_string(),
                value: 0,
                section: 0,
                kind: 0x20,
                storage: 2,
            }),
            Some(Symbol {
                name: "?FUN_140132760@l0_140044980@@YAPEAHPEA_JPEAHPEAX@Z".to_string(),
                value: 0,
                section: 0,
                kind: 0x20,
                storage: 2,
            }),
            Some(Symbol {
                name: "?FUN_140043590@@YAXXZ".to_string(),
                value: 0,
                section: 1,
                kind: 0x20,
                storage: 2,
            }),
        ],
    );
    assert!(coff_l0_externs.conflicting_fun_overloads().is_empty());
    assert!(
        inspect_same_tu_extern_clash(&coff_l0_externs, "", 0x140043590, &HashMap::new()).is_none()
    );

    // 5. Pre-existing sibling-vs-sibling clash (`FUN_140149160` in `free_1401482c0.cpp`) must NOT
    //    be blamed on an unrelated candidate (`0x1401482c0`) whose section never references it,
    //    while a candidate that DOES reference/redeclare `FUN_140149160` is still caught.
    let coff_sibling_clash = make_coff(
        "?FUN_140149160@@YAXPEAUArray_140149c90@@H@Z",
        "?FUN_140149160@@YAXPEAUArr138@@H@Z",
    );
    let tu_unrelated = concat!(
        "// ---- 0x140149160\n",
        "void FUN_140149160(Arr138* a, int n) {}\n",
        "// ---- 0x1401482c0\n",
        "void FUN_1401482c0(int x) { (void)x; }\n",
    );
    assert!(
        inspect_same_tu_extern_clash(
            &coff_sibling_clash,
            tu_unrelated,
            0x1401482c0,
            &HashMap::new()
        )
        .is_none()
    );
    let tu_mentions = concat!(
        "// ---- 0x140149160\n",
        "void FUN_140149160(Arr138* a, int n) {}\n",
        "// ---- 0x1401482c0\n",
        "extern void FUN_140149160(Array_140149c90* a, int n);\n",
        "void FUN_1401482c0(Array_140149c90* a) { FUN_140149160(a, 1); }\n",
    );
    assert!(matches!(
        inspect_same_tu_extern_clash(
            &coff_sibling_clash,
            tu_mentions,
            0x1401482c0,
            &HashMap::new()
        ),
        Some(ExternClash::HardClash {
            address: 0x140149160,
            ..
        })
    ));

    // 6. Same-arity callee clash with demangled signatures aligns ONLY the candidate's stale
    //    `extern` to match the existing TU sibling definition (0-token fix).
    let undec_sibling = HashMap::from([
        (
            "?FUN_140149160@@YAXPEAUArray_140149c90@@H@Z".to_string(),
            "void __cdecl FUN_140149160(struct Array_140149c90 * __ptr64,int)".to_string(),
        ),
        (
            "?FUN_140149160@@YAXPEAUArr138@@H@Z".to_string(),
            "void __cdecl FUN_140149160(struct Arr138 * __ptr64,int)".to_string(),
        ),
    ]);
    let callee_clash = inspect_same_tu_extern_clash(
        &coff_sibling_clash,
        tu_mentions,
        0x1401482c0,
        &undec_sibling,
    )
    .expect("expected Reconcilable callee clash");
    assert!(matches!(
        callee_clash,
        ExternClash::Reconcilable {
            address: 0x140149160,
            ..
        }
    ));
    assert!(!is_unfixable_target_hard_clash(
        &callee_clash,
        tu_mentions,
        0x1401482c0
    ));
    let cand_only = concat!(
        "extern void FUN_140149160(Array_140149c90* a, int n);\n",
        "void FUN_1401482c0(Array_140149c90* a) { FUN_140149160(a, 1); }\n",
    );
    let (rec_src, rec_code) =
        apply_reconcile(tu_mentions, cand_only, 0x1401482c0, &callee_clash).expect("reconcile");
    assert!(
        rec_src.contains("extern void FUN_140149160(Arr138* a, int n);"),
        "{rec_src}"
    );
    assert!(
        rec_code
            .as_deref()
            .is_some_and(|c| c.contains("extern void FUN_140149160(Arr138* a, int n);")),
        "{rec_code:?}"
    );

    // 7. Unfixable target HardClash: earlier accepted section declares bare prototype
    //    `void FUN_1403078e0(void* arr);` with wrong arity/calling convention -> fast-abort.
    let tu_target_hard = concat!(
        "// ---- 0x140300000\n",
        "void FUN_1403078e0(void* arr);\n",
        "void FUN_140300000(void* p) { FUN_1403078e0(p); }\n",
        "// ---- 0x1403078e0\n",
        "void FUN_1403078e0(void* arr, int cap) { (void)arr; (void)cap; }\n",
    );
    let target_hard = ExternClash::HardClash {
        address: 0x1403078e0,
        message: "clash".to_string(),
    };
    assert!(is_unfixable_target_hard_clash(
        &target_hard,
        tu_target_hard,
        0x1403078e0
    ));
    // Clash confined to the target's own section is NOT unfixable.
    let tu_self_only = concat!(
        "// ---- 0x140300000\n",
        "void FUN_140300000() {}\n",
        "// ---- 0x1403078e0\n",
        "extern void FUN_1403078e0(void* arr);\n",
        "void FUN_1403078e0(void* arr, int cap) { (void)arr; (void)cap; }\n",
    );
    assert!(!is_unfixable_target_hard_clash(
        &target_hard,
        tu_self_only,
        0x1403078e0
    ));
}

#[test]
fn hole_placeholder_guard_rejects_code_markers_and_ignores_comments_and_strings() {
    assert!(contains_hole_placeholder(
        "void FUN_140001000() {\n  HOLE_0x120();\n}\n"
    ));
    assert!(contains_hole_placeholder(
        "void FUN_140001000() {\n  REBYTE_HOLE(0x240);\n}\n"
    ));
    assert_eq!(
        find_hole_placeholder("void f() { int x = HOLE_REGION_3; }").as_deref(),
        Some("HOLE_REGION_3")
    );
    let refusal = hole_placeholder_refusal("void f() { HOLE_0x80(); }");
    assert!(
        refusal.contains("Law 2") && refusal.contains("HOLE_0x80"),
        "{refusal}"
    );

    // Comments, strings, and identifiers where HOLE_ is not a prefix are allowed.
    let clean = "\
// HOLE_0x120 left in a doc comment only
/* REBYTE_HOLE(0x200) inside block comment */
const char* msg = \"HOLE_0x300\";
void FUN_140001000() {
    int my_HOLE_0x400 = 1;
    (void)my_HOLE_0x400;
}
";
    assert!(!contains_hole_placeholder(clean));
    assert!(hole_placeholder_refusal(clean).is_empty());

    // Skeleton marker scanner finds unique ordered markers for Phase B filling.
    let draft = "\
void FUN_140001000() {
    /* HOLE_0x40 */
    HOLE_0x120();
    REBYTE_HOLE(0x240);
    HOLE_0x120();
}
";
    assert_eq!(
        find_skeleton_hole_markers(draft),
        vec![
            "HOLE_0x40".to_string(),
            "HOLE_0x120".to_string(),
            "REBYTE_HOLE(0x240)".to_string(),
        ]
    );
}
