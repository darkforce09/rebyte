//! Checked integer and floating-point literal rewriting for constant-varying clones.

use std::collections::{HashMap, HashSet};

fn format_f32_literal(val: f32) -> String {
    let mut s = format!("{val:?}");
    if !s.contains('.') && !s.contains('e') && !s.contains('E') {
        s.push_str(".0");
    }
    s.push('f');
    s
}

fn format_f64_literal(val: f64) -> String {
    let mut s = format!("{val:?}");
    if !s.contains('.') && !s.contains('e') && !s.contains('E') {
        s.push_str(".0");
    }
    s
}

fn format_int_replacement(was_hex: bool, suffix: &str, target: i64) -> String {
    if was_hex {
        if target < 0 {
            if suffix.to_ascii_lowercase().contains('u') {
                format!("0x{:x}{suffix}", target as u64)
            } else {
                format!("-0x{:x}{suffix}", target.unsigned_abs())
            }
        } else {
            format!("0x{:x}{suffix}", target as u64)
        }
    } else if target < 0 && suffix.to_ascii_lowercase().contains('u') {
        format!("{}{suffix}", target as u64)
    } else {
        format!("{target}{suffix}")
    }
}

fn is_unary_minus_context(prev_non_ws: Option<u8>) -> bool {
    match prev_non_ws {
        None => true,
        Some(b) => matches!(
            b,
            b'(' | b'['
                | b'{'
                | b','
                | b';'
                | b':'
                | b'='
                | b'<'
                | b'>'
                | b'!'
                | b'&'
                | b'|'
                | b'^'
                | b'+'
                | b'-'
                | b'*'
                | b'/'
                | b'%'
                | b'?'
                | b'~'
        ),
    }
}

/// Replaces matching constant-varying integer and floating-point literals in C++ code outside
/// comments, strings, char literals, and identifiers. Returns `None` if any required
/// differing exemplar literal did not appear unambiguously in `code`.
pub(super) fn replace_t2_literals_checked(
    code: &str,
    imm_diffs: &HashMap<i64, i64>,
    f32_diffs: &HashMap<u32, f32>,
    f64_diffs: &HashMap<u64, f64>,
) -> Option<String> {
    let bytes = code.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + 64);
    let mut matched_imms: HashSet<i64> = HashSet::new();
    let mut matched_f32: HashSet<u32> = HashSet::new();
    let mut matched_f64: HashSet<u64> = HashSet::new();
    let mut i = 0usize;
    let mut prev_non_ws: Option<u8> = None;

    while i < len {
        // Line comment `// ...`
        if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            out.push_str(&code[start..i]);
            continue;
        }
        // Block comment `/* ... */`
        if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            out.push_str(&code[start..i]);
            continue;
        }
        // String or char literal
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push_str(&code[start..i]);
            prev_non_ws = Some(quote);
            continue;
        }
        // Identifier: consume whole word so digits in `m_30`, `FUN_14...`, `L0_...` are never touched.
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            out.push_str(&code[start..i]);
            prev_non_ws = Some(bytes[i - 1]);
            continue;
        }
        // Optional unary minus before a numeric literal
        let neg = bytes[i] == b'-'
            && i + 1 < len
            && bytes[i + 1].is_ascii_digit()
            && is_unary_minus_context(prev_non_ws);
        if neg || bytes[i].is_ascii_digit() {
            let start = i;
            if neg {
                i += 1;
            }
            let num_start = i;
            if bytes[i] == b'0' && i + 1 < len && matches!(bytes[i + 1], b'x' | b'X') {
                i += 2;
                while i < len && bytes[i].is_ascii_hexdigit() {
                    i += 1;
                }
                let digits_end = i;
                while i < len && matches!(bytes[i], b'u' | b'U' | b'l' | b'L') {
                    i += 1;
                }
                let raw_tok = &code[start..i];
                let hex_digits = &code[num_start + 2..digits_end];
                let suffix = &code[digits_end..i];
                if let Ok(uval) = u64::from_str_radix(hex_digits, 16) {
                    let signed = if neg {
                        (uval as i64).wrapping_neg()
                    } else {
                        uval as i64
                    };
                    let key_hit = if imm_diffs.contains_key(&signed) {
                        Some(signed)
                    } else if !neg && uval <= u32::MAX as u64 {
                        let sext = (uval as u32 as i32) as i64;
                        imm_diffs.contains_key(&sext).then_some(sext)
                    } else {
                        None
                    };
                    if let Some(key) = key_hit {
                        let target = imm_diffs[&key];
                        matched_imms.insert(key);
                        out.push_str(&format_int_replacement(true, suffix, target));
                        prev_non_ws = Some(b'0');
                        continue;
                    }
                }
                out.push_str(raw_tok);
                prev_non_ws = Some(b'0');
                continue;
            }
            // Decimal int or float
            while i < len && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let mut is_float = false;
            if i < len && bytes[i] == b'.' {
                is_float = true;
                i += 1;
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < len && matches!(bytes[i], b'e' | b'E') {
                is_float = true;
                i += 1;
                if i < len && matches!(bytes[i], b'+' | b'-') {
                    i += 1;
                }
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let num_end = i;
            if is_float {
                let is_f32_suffix = i < len && matches!(bytes[i], b'f' | b'F');
                if is_f32_suffix {
                    i += 1;
                }
                let raw_tok = &code[start..i];
                let core = &code[start..num_end];
                if is_f32_suffix
                    && let Ok(v) = core.parse::<f32>()
                    && let Some(&target) = f32_diffs.get(&v.to_bits())
                {
                    matched_f32.insert(v.to_bits());
                    out.push_str(&format_f32_literal(target));
                    prev_non_ws = Some(b'0');
                    continue;
                }
                if !is_f32_suffix && let Ok(v) = core.parse::<f64>() {
                    if let Some(&target) = f64_diffs.get(&v.to_bits()) {
                        matched_f64.insert(v.to_bits());
                        out.push_str(&format_f64_literal(target));
                        prev_non_ws = Some(b'0');
                        continue;
                    }
                    let vf = v as f32;
                    if let Some(&target) = f32_diffs.get(&vf.to_bits()) {
                        matched_f32.insert(vf.to_bits());
                        out.push_str(&format_f32_literal(target));
                        prev_non_ws = Some(b'0');
                        continue;
                    }
                }
                out.push_str(raw_tok);
                prev_non_ws = Some(b'0');
                continue;
            }
            // Integer literal with optional u/U/l/L suffix
            while i < len && matches!(bytes[i], b'u' | b'U' | b'l' | b'L') {
                i += 1;
            }
            let raw_tok = &code[start..i];
            let core = &code[start..num_end];
            let suffix = &code[num_end..i];
            if let Ok(signed) = core.parse::<i64>() {
                let key_hit = if imm_diffs.contains_key(&signed) {
                    Some(signed)
                } else if !neg && signed >= 0 && signed <= u32::MAX as i64 {
                    let sext = (signed as u32 as i32) as i64;
                    imm_diffs.contains_key(&sext).then_some(sext)
                } else {
                    None
                };
                if let Some(key) = key_hit {
                    let target = imm_diffs[&key];
                    matched_imms.insert(key);
                    out.push_str(&format_int_replacement(false, suffix, target));
                    prev_non_ws = Some(b'0');
                    continue;
                }
            } else if !neg
                && let Ok(uval) = core.parse::<u64>()
                && imm_diffs.contains_key(&(uval as i64))
            {
                let key = uval as i64;
                let target = imm_diffs[&key];
                matched_imms.insert(key);
                out.push_str(&format_int_replacement(false, suffix, target));
                prev_non_ws = Some(b'0');
                continue;
            }
            out.push_str(raw_tok);
            prev_non_ws = Some(b'0');
            continue;
        }
        let Some(ch) = code[i..].chars().next() else {
            break;
        };
        out.push(ch);
        if !bytes[i].is_ascii_whitespace() {
            prev_non_ws = Some(bytes[i]);
        }
        i += ch.len_utf8();
    }

    if matched_imms.len() != imm_diffs.len()
        || matched_f32.len() != f32_diffs.len()
        || matched_f64.len() != f64_diffs.len()
    {
        return None;
    }
    Some(out)
}
