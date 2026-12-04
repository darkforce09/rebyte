use crate::resources::number_text::*;

#[test]
fn commas_groups_thousands() {
    assert_eq!(commas(0), "0");
    assert_eq!(commas(9), "9");
    assert_eq!(commas(999), "999");
    assert_eq!(commas(1_000), "1,000");
    assert_eq!(commas(68_013), "68,013");
    assert_eq!(commas(1_000_000), "1,000,000");
}

#[test]
fn float_repr_matches_python_repr() {
    assert_eq!(float_repr(0.0), "0.0");
    assert_eq!(float_repr(-0.0), "-0.0");
    assert_eq!(float_repr(1.0), "1.0");
    assert_eq!(float_repr(2.0), "2.0");
    assert_eq!(float_repr(3.5), "3.5");
    assert_eq!(float_repr(12.25), "12.25");
    assert_eq!(float_repr(f64::from(3.8879013f32)), "3.8879013061523438");
    assert_eq!(float_repr(1e16), "1e+16");
    assert_eq!(float_repr(1e-7), "1e-07");
    assert_eq!(float_repr(f64::INFINITY), "inf");
    assert_eq!(float_repr(f64::NEG_INFINITY), "-inf");
    assert_eq!(float_repr(f64::NAN), "nan");
}

#[test]
fn parse_hex_handles_prefixes_whitespace_and_underscores() {
    assert_eq!(parse_hex("0x14022e9e0"), Some(0x14022e9e0));
    assert_eq!(parse_hex("  0X140EEBC70 \n"), Some(0x140eebc70));
    assert_eq!(parse_hex("140fa4210"), Some(0x140fa4210));
    assert_eq!(parse_hex("0x1400_1000"), Some(0x1400_1000));
    assert_eq!(parse_hex(""), None);
    assert_eq!(parse_hex("   "), None);
    assert_eq!(parse_hex("0x"), None);
    assert_eq!(parse_hex("0x___"), None);
    assert_eq!(parse_hex("not-hex"), None);
}

#[test]
fn round_even_is_bankers() {
    assert_eq!(round_even(2.5, 0), 2.0);
    assert_eq!(round_even(3.5, 0), 4.0);
    assert_eq!(round_even(0.5, 0), 0.0);
    assert_eq!(round_even(-0.5, 0), -0.0);
    assert_eq!(round_even(2.675, 2), 2.67); // float repr is just under .675
    assert_eq!(round_even(9.995, 2), 9.99); // float repr is just under .995
    assert_eq!(round_even(9.996, 2), 10.0); // carry into the integer part
    assert_eq!(round_even(-0.001, 2), -0.0);
    assert!(round_even(-0.001, 2).is_sign_negative());
}

#[test]
fn round_even_handles_large_places_and_ties_without_panicking() {
    assert_eq!(round_even(2.5_f64.next_up(), 0), 3.0);
    assert_eq!(round_even(3.5_f64.next_down(), 0), 3.0);
    assert_eq!(round_even(1.25, 800), 1.25);
    assert_eq!(round_even(1.25, u32::MAX), 1.25);
    assert_eq!(round_even(std::f64::consts::PI, 800), std::f64::consts::PI);
    assert_eq!(
        round_even(std::f64::consts::PI, u32::MAX),
        std::f64::consts::PI
    );
    let subnormal = f64::from_bits(1);
    assert_eq!(round_even(subnormal, 0), 0.0);
    assert_eq!(round_even(subnormal, 1074), subnormal);
    assert_eq!(round_even(subnormal, u32::MAX), subnormal);
    assert_eq!(round_even(1e300, 0), 1e300);
    assert_eq!(round_even(0.0, 2), 0.0);
    assert!(round_even(-0.0, 2).is_sign_negative());
    assert!(round_even(f64::NAN, 2).is_nan());
    assert_eq!(round_even(f64::INFINITY, 2), f64::INFINITY);
    assert_eq!(round_even(f64::NEG_INFINITY, 2), f64::NEG_INFINITY);
}

#[test]
fn head_and_tail_handle_ascii_and_multibyte_utf8() {
    assert_eq!(head("", 0), "");
    assert_eq!(head("", 5), "");
    assert_eq!(tail("", 0), "");
    assert_eq!(tail("", 5), "");

    assert_eq!(head("abcdef", 0), "");
    assert_eq!(head("abcdef", 3), "abc");
    assert_eq!(head("abcdef", 6), "abcdef");
    assert_eq!(head("abcdef", 99), "abcdef");

    assert_eq!(tail("abcdef", 0), "");
    assert_eq!(tail("abcdef", 3), "def");
    assert_eq!(tail("abcdef", 6), "abcdef");
    assert_eq!(tail("abcdef", 99), "abcdef");

    let utf8 = "aé🦀語z";
    assert_eq!(head(utf8, 0), "");
    assert_eq!(head(utf8, 2), "aé");
    assert_eq!(head(utf8, 3), "aé🦀");
    assert_eq!(head(utf8, 5), utf8);
    assert_eq!(head(utf8, 10), utf8);

    assert_eq!(tail(utf8, 0), "");
    assert_eq!(tail(utf8, 2), "語z");
    assert_eq!(tail(utf8, 3), "🦀語z");
    assert_eq!(tail(utf8, 5), utf8);
    assert_eq!(tail(utf8, 10), utf8);
}
