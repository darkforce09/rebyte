//! Clap value parsers for hexadecimal addresses and positive integer flags.

/// Parses a hexadecimal orig address as written in unit files, with or without `0x`.
pub(super) fn parse_address(text: &str) -> Result<u64, String> {
    rebyte_core::number_text::parse_hex(text)
        .ok_or_else(|| format!("`{text}` is not a hexadecimal address"))
}

/// Parses a strictly positive (`>= 1`) `usize` CLI argument.
pub(super) fn parse_positive_usize(text: &str) -> Result<usize, String> {
    let n: usize = text
        .parse()
        .map_err(|_| format!("`{text}` is not a positive integer"))?;
    if n == 0 {
        return Err("must be at least 1".to_string());
    }
    Ok(n)
}
