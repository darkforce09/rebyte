//! Unit tests for pseudo-C unrolled-loop collapse.

use super::super::collapse_unrolled_pseudoc;

#[test]
fn collapse_unrolled_pseudoc_collapses_4x_and_8x_linear_blocks() {
    let mut lines = vec!["void FUN_140001000(int* a) {".to_string()];
    for i in 0..8 {
        lines.push(format!("    *(int*)(a + {:#x}) = {};", 0x10 + i * 4, i));
    }
    lines.push("}".to_string());
    let src = lines.join("\n");
    let collapsed = collapse_unrolled_pseudoc(&src);
    assert!(collapsed.contains("0x10) = 0;"), "{collapsed}");
    assert!(collapsed.contains("0x14) = 1;"), "{collapsed}");
    assert!(
        collapsed.contains("UNROLLED_LOOP x8 (stride +0x4, base offset 0x10)"),
        "{collapsed}"
    );
    assert!(collapsed.contains("0x2c) = 7;"), "{collapsed}");
    assert!(!collapsed.contains("0x1c) = 3;"), "{collapsed}");

    // 3 iterations stays untouched (threshold is >= 4).
    let short = "    a[0] = 1;\n    a[1] = 1;\n    a[2] = 1;";
    assert_eq!(collapse_unrolled_pseudoc(short), short);
}
