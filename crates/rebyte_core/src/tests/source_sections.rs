use crate::domain::source_sections::{
    default_source_has_function, has_defined_section, parse_cpp_sections,
    strip_leading_section_headers, upsert_cpp_section,
};

#[test]
fn parse_cpp_sections_handles_lf_and_crlf() {
    let lf = "\
#include \"Thing.h\"

// ---- 0x140001000
void Foo() {
    return;
}

// ---- 0x1400020a0
int Bar() {
    return 1;
}
";
    let crlf = lf.replace('\n', "\r\n");
    let expected = vec![
        (0x140001000, "void Foo() {\n    return;\n}".to_string()),
        (0x1400020a0, "int Bar() {\n    return 1;\n}".to_string()),
    ];
    assert_eq!(parse_cpp_sections(lf), expected);
    assert_eq!(parse_cpp_sections(&crlf), expected);
}

#[test]
fn parse_cpp_sections_skips_empty_and_malformed_sections() {
    let text = "\
// ---- 0x140001000

// ---- 0x140002000
   \t
// ---- 0xnothex
int Ignored() { return 0; }
// ---- 0x140003000
int Kept() { return 3; }
// ---- 0x140004000
   
";
    assert_eq!(
        parse_cpp_sections(text),
        vec![(0x140003000, "int Kept() { return 3; }".to_string())]
    );
}

#[test]
fn has_defined_section_handles_present_empty_absent_and_prefix_collision() {
    let text = "\
#include \"Thing.h\"
// ---- 0x140001000
   
// ---- 0x140002000\r
void Real() {}\r
// ---- 0x140003000
// ---- 0xnothex
void Orphan() {}
// ---- 0x140004000
   \t  
";
    // Present non-empty section (including CRLF).
    assert!(has_defined_section(text, 0x140002000));
    // Empty sections before next valid header, before malformed header, and at EOF.
    assert!(!has_defined_section(text, 0x140001000));
    assert!(!has_defined_section(text, 0x140003000));
    assert!(!has_defined_section(text, 0x140004000));
    // Absent address.
    assert!(!has_defined_section(text, 0x149999999));
    // Prefix collision: `0x14000200` is a prefix of `0x140002000` and must not match.
    assert!(!has_defined_section(text, 0x14000200));
    assert!(!has_defined_section(text, 0x1400020000));
}

#[test]
fn strip_leading_section_headers_removes_stacked_banners() {
    let code = "\n// ---- 0x140033d50\n// ---- 0x140034df0\nvoid FUN_140033d50() {}\n";
    assert_eq!(
        strip_leading_section_headers(code),
        "void FUN_140033d50() {}"
    );
    assert_eq!(strip_leading_section_headers("// ---- 0x140001000"), "");
}

#[test]
fn upsert_cpp_section_appends_replaces_and_deduplicates() {
    let base = "#include \"shared/free_140001000.h\"\n\n// ---- 0x140001000\nvoid FUN_140001000() { return; }\n";
    // Appends when absent, stripping any redundant leading banner in `code`.
    let appended = upsert_cpp_section(
        base,
        0x140002000,
        "// ---- 0x140002000\nint FUN_140002000() { return 2; }",
    );
    assert_eq!(
        appended,
        "#include \"shared/free_140001000.h\"\n\n// ---- 0x140001000\nvoid FUN_140001000() { return; }\n\n// ---- 0x140002000\nint FUN_140002000() { return 2; }\n"
    );

    // Replaces existing section in place and removes duplicate occurrences.
    let dup = "\
#include \"shared/free_140001000.h\"

// ---- 0x140001000
void FUN_140001000() { /* old 1 */ }

// ---- 0x140002000
int FUN_140002000() { return 2; }

// ---- 0x140001000
void FUN_140001000() { /* old 2 */ }
";
    let replaced = upsert_cpp_section(dup, 0x140001000, "void FUN_140001000() { /* new */ }");
    assert_eq!(
        replaced,
        "#include \"shared/free_140001000.h\"\n\n// ---- 0x140001000\nvoid FUN_140001000() { /* new */ }\n\n// ---- 0x140002000\nint FUN_140002000() { return 2; }\n"
    );
}

#[test]
fn default_source_has_function_distinguishes_stubs_sections_and_markerless_code() {
    // Empty and #include/comment-only stubs define no function.
    assert!(!default_source_has_function("", 0x140001000));
    assert!(!default_source_has_function(
        "#include \"unreached/free_141a95df0.h\"\n",
        0x141a95df0
    ));
    assert!(!default_source_has_function(
        "// auto stub\n#include \"a/B.h\"\n\n",
        0x140001000
    ));

    // Marker-bearing files require a non-empty section for the exact address.
    let multi = "\
#include \"shared/free_140001000.h\"

// ---- 0x140001000
void FUN_140001000() {}

// ---- 0x140002000
";
    assert!(default_source_has_function(multi, 0x140001000));
    assert!(!default_source_has_function(multi, 0x140002000));
    assert!(!default_source_has_function(multi, 0x140003000));

    // Markerless files with actual C++ code stay treated as present (preserving stale detection
    // on handwritten files and minimal test fixtures).
    assert!(default_source_has_function(
        "#include \"a/B.h\"\nint FUN_140001000() { return 1; }\n",
        0x140001000
    ));
}
