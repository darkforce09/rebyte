//! Unit tests for `panels::shared::format` display formatting helpers.

use crate::panels::shared::format::{elapsed, fmt_int, money, short_model};

#[test]
fn elapsed_reads_naturally() {
    assert_eq!(elapsed(-5), "0 s");
    assert_eq!(elapsed(41), "41 s");
    assert_eq!(elapsed(190), "3 m 10 s");
    assert_eq!(elapsed(7500), "2 h 05 m");
}

#[test]
fn fmt_int_adds_commas_and_preserves_sign() {
    assert_eq!(fmt_int(0), "0");
    assert_eq!(fmt_int(999), "999");
    assert_eq!(fmt_int(1_234_567), "1,234,567");
    assert_eq!(fmt_int(-42_000), "-42,000");
}

#[test]
fn money_scales_precision_by_magnitude() {
    assert_eq!(money(0.0), "$0");
    assert_eq!(money(-1.0), "$0");
    assert_eq!(money(0.042), "$0.042");
    assert_eq!(money(12.34), "$12.34");
    assert_eq!(money(145.6), "$146");
}

#[test]
fn short_model_extracts_family_and_effort() {
    assert_eq!(short_model("muse-spark-1.3-contributor:low"), "muse low");
    assert_eq!(short_model("claude-sonnet-4"), "sonnet");
    assert_eq!(short_model("custom-model"), "custom-model");
}
