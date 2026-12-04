use super::*;

#[test]
fn format_g_matches_c_printf() {
    assert_eq!(format_g(200.0, 15), "200");
    assert_eq!(format_g(0.5, 7), "0.5");
    assert_eq!(format_g(0.1, 7), "0.1");
    assert_eq!(format_g(-200.0, 7), "-200");
    assert_eq!(format_g(1.0e-5, 7), "1e-05");
    assert_eq!(format_g(12345678.0, 7), "1.234568e+07");
    assert_eq!(format_g(f64::from(0.1f32), 7), "0.1");
    assert_eq!(format_g(0.0, 7), "0");
}

#[test]
fn floats_show_value_and_bits() {
    assert_eq!(show_value(&Value::F32(0x3f00_0000)), "0.5f(3f000000)");
    assert_eq!(
        show_value(&Value::F64(0x4069_0000_0000_0000)),
        "200(4069000000000000)"
    );
    assert_eq!(show_value(&Value::Hex(0x2a)), "2a");
}

#[test]
fn command_line_hooks_need_hex_offsets() {
    assert!(parse_hooks(&["NColor=rcx>0x18".to_string()]).is_ok());
    assert!(parse_hooks(&["NColor=rcx>24".to_string()]).is_err());
}
