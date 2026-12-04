//! Numeric formatting, hex parsing, exact `round_even`, and UTF-8 `head`/`tail` helpers.

/// Formats an unsigned integer with ASCII thousands separators (`68012` -> `"68,012"`).
pub fn commas(value: u64) -> String {
    let digits = value.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (len - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Python `repr` of an `f64`: shortest round-trip, `.0` on integral values,
/// and `e±XX` (minimum two-digit signed) exponents.
pub fn float_repr(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "inf".to_string()
        } else {
            "-inf".to_string()
        };
    }
    let plain = format!("{value:?}");
    if let Some(split) = plain.find('e') {
        let (mantissa, exponent) = plain.split_at(split);
        let power: i32 = exponent[1..].parse().unwrap_or(0);
        return format!("{mantissa}e{power:+03}");
    }
    if plain.contains('.') {
        plain
    } else {
        format!("{plain}.0")
    }
}

/// Parses a hexadecimal `u64` with optional whitespace, `0x`/`0X` prefix,
/// and optional `_` digit separators.
pub fn parse_hex(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    let digits = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if digits.is_empty() {
        return None;
    }
    if digits.contains('_') {
        let clean: String = digits.chars().filter(|&c| c != '_').collect();
        if clean.is_empty() {
            return None;
        }
        u64::from_str_radix(&clean, 16).ok()
    } else {
        u64::from_str_radix(digits, 16).ok()
    }
}

/// Round-half-to-even on the exact decimal expansion (`round(x, places)` semantics).
///
/// Uses a small-precision fast path for the common non-tie case and only expands to the full
/// IEEE 754 `f64` exact fractional precision (`1074` digits) when resolving an apparent half-way tie.
pub fn round_even(x: f64, places: u32) -> f64 {
    const MAX_F64_FRAC_DIGITS: usize = 1074;
    if !x.is_finite() || x == 0.0 || x.fract() == 0.0 || places >= MAX_F64_FRAC_DIGITS as u32 {
        return x;
    }
    let places_usize = places as usize;
    let fast_prec = places_usize.saturating_add(20).min(MAX_F64_FRAC_DIGITS);
    let abs = x.abs();
    let neg = x.is_sign_negative();
    if let Some(rounded) = round_even_at_precision(
        abs,
        neg,
        places_usize,
        fast_prec,
        fast_prec == MAX_F64_FRAC_DIGITS,
    ) {
        return rounded;
    }
    round_even_at_precision(abs, neg, places_usize, MAX_F64_FRAC_DIGITS, true).unwrap_or(x)
}

fn round_even_at_precision(
    abs: f64,
    neg: bool,
    places: usize,
    prec: usize,
    exact: bool,
) -> Option<f64> {
    let expanded = format!("{abs:.prec$}");
    let dot = expanded.find('.').unwrap_or(expanded.len());
    let mut int_len = dot;
    let mut digits: Vec<u8> = Vec::with_capacity(expanded.len());
    for &b in expanded.as_bytes() {
        if b != b'.' {
            digits.push(b - b'0');
        }
    }
    let keep = int_len + places;
    let next = *digits.get(keep)?;
    let tail_nonzero = digits[keep + 1..].iter().any(|&d| d != 0);
    if !exact && next == 5 && !tail_nonzero {
        return None;
    }
    let last_kept = if keep == 0 { 0 } else { digits[keep - 1] };
    let round_up = if next > 5 {
        true
    } else if next < 5 {
        false
    } else {
        tail_nonzero || !last_kept.is_multiple_of(2)
    };
    digits.truncate(keep);
    if round_up {
        let mut i = keep;
        loop {
            if i == 0 {
                digits.insert(0, 1);
                int_len += 1;
                break;
            }
            i -= 1;
            if digits[i] < 9 {
                digits[i] += 1;
                break;
            }
            digits[i] = 0;
        }
    }
    let mut out = String::with_capacity(digits.len() + 2);
    if neg {
        out.push('-');
    }
    for (i, &d) in digits.iter().enumerate() {
        if i == int_len {
            out.push('.');
        }
        out.push((b'0' + d) as char);
    }
    out.parse::<f64>().ok()
}

/// Returns the prefix of `text` containing at most `keep` Unicode scalar values without allocating.
pub fn head(text: &str, keep: usize) -> &str {
    match text.char_indices().nth(keep) {
        Some((idx, _)) => &text[..idx],
        None => text,
    }
}

/// Returns the suffix of `text` containing at most `keep` Unicode scalar values without allocating.
pub fn tail(text: &str, keep: usize) -> &str {
    if keep == 0 {
        return "";
    }
    match text.char_indices().rev().nth(keep - 1) {
        Some((idx, _)) => &text[idx..],
        None => text,
    }
}
