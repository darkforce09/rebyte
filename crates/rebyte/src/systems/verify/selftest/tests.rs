//! Unit tests for planted-bug address parsing, snippet quoting, and anchor patching.

use super::*;

#[test]
fn addresses_parse_like_python_int_base_16() {
    assert_eq!(parse_address("0x1413ad140").unwrap(), 0x1413ad140);
    assert_eq!(parse_address("0X1413AD140").unwrap(), 0x1413ad140);
    assert_eq!(parse_address("1413ad140").unwrap(), 0x1413ad140);
    assert_eq!(parse_address("  0x10  ").unwrap(), 0x10);
    assert!(parse_address("not-hex").is_err());
    assert!(parse_address("").is_err());
}

#[test]
fn anchor_spanning_lines_is_found_in_a_crlf_checkout() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Thing.cpp");
    std::fs::write(
        &file,
        "// ---- 0x140001000\r\nint f() {\r\n  return 1;\r\n}\r\n",
    )
    .unwrap();
    let source = paths::read_text(&file).unwrap();
    let planted = apply_bug(&source, "", 0x140001000, "return 1;\n}", "return 2;\n}");
    assert_eq!(
        planted.unwrap().0,
        "// ---- 0x140001000\nint f() {\n  return 2;\n}\n"
    );
}

#[test]
fn repr_quotes_like_python() {
    assert_eq!(python_repr("x >= quad.sizeX"), "'x >= quad.sizeX'");
    assert_eq!(python_repr("a'b"), "\"a'b\"");
    assert_eq!(python_repr("say \"hi\""), "'say \"hi\"'");
    assert_eq!(python_repr("a\nb\tc"), "'a\\nb\\tc'");
    assert_eq!(python_repr("back\\slash"), "'back\\\\slash'");
}

#[test]
fn bugs_apply_inside_the_address_block_first() {
    let source = "// ---- 0x140001000\nint f() { return OLD; }\n// ---- 0x140002000\nint g() { return OLD; }\n";
    let (edited, header) = apply_bug(source, "header OLD", 0x140001000, "OLD", "NEW").unwrap();
    assert!(edited.contains("int f() { return NEW; }"));
    assert!(edited.contains("int g() { return OLD; }"));
    assert_eq!(header, "header OLD");
}

#[test]
fn bugs_fall_back_to_the_header() {
    let source = "// ---- 0x140001000\nint f() { return 1; }\n";
    let (edited, header) = apply_bug(source, "header OLD", 0x140001000, "OLD", "NEW").unwrap();
    assert_eq!(edited, source);
    assert_eq!(header, "header NEW");
}

#[test]
fn missing_anchors_are_stale() {
    let source = "// ---- 0x140001000\nint f() { return 1; }\n";
    assert!(apply_bug(source, "header", 0x140001000, "OLD", "NEW").is_none());
    assert!(apply_bug("no markers", "header", 0x140001000, "OLD", "NEW").is_none());
    // The text in another function's block does not count.
    let source = "// ---- 0x140001000\nint f() { return 1; }\n// ---- 0x140002000\nint g() { return OLD; }\n";
    assert!(apply_bug(source, "header", 0x140001000, "OLD", "NEW").is_none());
}
