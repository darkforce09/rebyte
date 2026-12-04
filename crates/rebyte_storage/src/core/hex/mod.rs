//! Canonical hex address formatting and parsing, and the JSON address lists stored in `rebyte.db`.

use std::borrow::Cow;
use std::marker::PhantomData;

use crate::error::{Error, Result};

const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

/// Stack-formatted canonical lowercase hex address (`0x...`) with zero heap allocation.
pub(crate) struct HexAddrBuf {
    buf: [u8; 18],
    len: usize,
}

impl HexAddrBuf {
    /// Formats `addr` identically to `format!("{addr:#x}")`.
    pub(crate) fn format(addr: u64) -> Self {
        let mut buf = [0u8; 18];
        buf[0] = b'0';
        buf[1] = b'x';
        if addr == 0 {
            buf[2] = b'0';
            return Self { buf, len: 3 };
        }
        let leading_hex = (addr.leading_zeros() / 4) as usize;
        let digits = 16 - leading_hex;
        for (i, slot) in buf[2..2 + digits].iter_mut().enumerate() {
            let shift = (digits - 1 - i) * 4;
            *slot = HEX_DIGITS[((addr >> shift) & 0x0f) as usize];
        }
        Self {
            buf,
            len: 2 + digits,
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

/// Deserializes a JSON string as a zero-copy borrow when unescaped, falling back to owned `String`
/// only when JSON escape sequences are present.
pub(crate) struct BorrowedStr<'a>(Cow<'a, str>);

impl BorrowedStr<'_> {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de: 'a, 'a> serde::Deserialize<'de> for BorrowedStr<'a> {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct Visitor<'a>(PhantomData<&'a ()>);

        impl<'de: 'a, 'a> serde::de::Visitor<'de> for Visitor<'a> {
            type Value = BorrowedStr<'a>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a string")
            }

            fn visit_borrowed_str<E>(self, v: &'de str) -> std::result::Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(BorrowedStr(Cow::Borrowed(v)))
            }

            fn visit_str<E>(self, v: &str) -> std::result::Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(BorrowedStr(Cow::Owned(v.to_string())))
            }

            fn visit_string<E>(self, v: String) -> std::result::Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(BorrowedStr(Cow::Owned(v)))
            }
        }

        deserializer.deserialize_str(Visitor(PhantomData))
    }
}

/// Formats a virtual address in canonical lowercase hex (`0x14022e9e0`).
pub fn format_hex_addr(addr: u64) -> String {
    HexAddrBuf::format(addr).as_str().to_string()
}

/// Parses a `0x...` / `0X...` (or bare hex) string into `u64`.
pub fn parse_hex_u64(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let digits = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if digits.is_empty() {
        return None;
    }
    u64::from_str_radix(digits, 16).ok()
}

fn format_canonical_hex_json_array(sorted: &[u64]) -> String {
    let mut out = String::with_capacity(2 + sorted.len() * 14);
    out.push('[');
    for (idx, &addr) in sorted.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(HexAddrBuf::format(addr).as_str());
        out.push('"');
    }
    out.push(']');
    out
}

/// Encodes a deduplicated, sorted list of virtual addresses as a JSON string array.
pub(crate) fn encode_hex_list_json(addrs: &[u64]) -> String {
    if addrs.is_empty() {
        return "[]".to_string();
    }
    if addrs.windows(2).all(|w| w[0] < w[1]) {
        return format_canonical_hex_json_array(addrs);
    }
    let mut sorted = addrs.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    format_canonical_hex_json_array(&sorted)
}

/// Decodes a JSON array of hex address strings into a sorted, deduplicated `Vec<u64>`.
pub(crate) fn decode_hex_list_json(raw: &str) -> Result<Vec<u64>> {
    if raw == "[]" {
        return Ok(Vec::new());
    }
    let strings: Vec<BorrowedStr<'_>> =
        serde_json::from_str(raw).map_err(|source| Error::Json {
            context: "hex address list".to_string(),
            source,
        })?;
    let mut out = Vec::with_capacity(strings.len());
    for item in strings {
        let s = item.as_str();
        let addr = parse_hex_u64(s).ok_or_else(|| Error::InvalidFormat {
            path: None,
            message: format!("invalid hex address `{s}` in JSON array"),
        })?;
        out.push(addr);
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}
