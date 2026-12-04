//! Pure-Rust pseudo-C unrolled-loop collapser for large Kuna/Ghidra decompilations.
//!
//! Collapses `>= 4` consecutive structurally identical statement blocks whose numeric offsets or
//! indices advance by a constant non-zero stride, preserving iterations 1, 2, and the final
//! iteration verbatim plus an exact `UNROLLED_LOOP` stride summary comment.

/// Minimum consecutive structurally identical statement iterations required to collapse.
pub const PSEUDOC_MIN_UNROLL_REPEATS: usize = 4;
const MAX_BLOCK_LINES: usize = 6;

#[derive(Debug, Clone)]
struct LineShape {
    indent: String,
    template: String,
    nums: Vec<(bool, i64)>,
}

fn parse_line_shape(raw: &str) -> LineShape {
    let indent_len = raw.len() - raw.trim_start().len();
    let indent = raw[..indent_len].to_string();
    let body = raw[indent_len..].trim_end();
    let bytes = body.as_bytes();
    let mut template = String::with_capacity(body.len());
    let mut nums = Vec::new();
    let mut i = 0usize;
    let mut slot = 0usize;

    while i < bytes.len() {
        let prev_ident = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if !prev_ident
            && bytes[i] == b'0'
            && i + 2 < bytes.len()
            && matches!(bytes[i + 1], b'x' | b'X')
        {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j].is_ascii_hexdigit() {
                j += 1;
            }
            let after_ident =
                j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_');
            if j > i + 2
                && !after_ident
                && let Ok(v) = u64::from_str_radix(&body[i + 2..j], 16)
            {
                nums.push((true, v as i64));
                template.push_str(&format!("#H{slot}#"));
                slot += 1;
                i = j;
                continue;
            }
        }
        if !prev_ident && bytes[i].is_ascii_digit() {
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            let after_ident = j < bytes.len()
                && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_' || bytes[j] == b'.');
            if !after_ident && let Ok(v) = body[i..j].parse::<i64>() {
                nums.push((false, v));
                template.push_str(&format!("#D{slot}#"));
                slot += 1;
                i = j;
                continue;
            }
        }
        template.push(bytes[i] as char);
        i += 1;
    }

    LineShape {
        indent,
        template,
        nums,
    }
}

fn is_structural_candidate(shape: &LineShape) -> bool {
    let t = shape.template.trim();
    !t.is_empty()
        && !t.starts_with("//")
        && !t.starts_with("/*")
        && t != "{"
        && t != "}"
        && !t.starts_with('#')
}

fn match_pseudoc_unrolled(
    shapes: &[LineShape],
    start: usize,
    block_len: usize,
) -> Option<(usize, i64, i64)> {
    if start + block_len * PSEUDOC_MIN_UNROLL_REPEATS > shapes.len() {
        return None;
    }
    if !shapes[start..start + block_len]
        .iter()
        .all(is_structural_candidate)
    {
        return None;
    }

    let mut slot_specs: Vec<(bool, i64, i64)> = Vec::new();
    let mut primary: Option<(bool, i64, i64)> = None;
    for off in 0..block_len {
        let a = &shapes[start + off];
        let b = &shapes[start + block_len + off];
        if a.indent != b.indent || a.template != b.template || a.nums.len() != b.nums.len() {
            return None;
        }
        for (&(is_hex, v0), &(_, v1)) in a.nums.iter().zip(&b.nums) {
            let stride = v1.checked_sub(v0)?;
            slot_specs.push((is_hex, v0, stride));
            if stride != 0 {
                match primary {
                    None => primary = Some((is_hex, v0, stride)),
                    Some((was_hex, _, _)) if !was_hex && is_hex => {
                        primary = Some((is_hex, v0, stride));
                    }
                    _ => {}
                }
            }
        }
    }
    let (_, base_off, stride) = primary?;

    let mut repeats = 2usize;
    while start + (repeats + 1) * block_len <= shapes.len() {
        let mut slot_idx = 0usize;
        let mut ok = true;
        for off in 0..block_len {
            let a = &shapes[start + off];
            let cur = &shapes[start + repeats * block_len + off];
            if a.indent != cur.indent
                || a.template != cur.template
                || a.nums.len() != cur.nums.len()
            {
                ok = false;
                break;
            }
            for &(_, val) in &cur.nums {
                let (_, v0, st) = slot_specs[slot_idx];
                slot_idx += 1;
                if v0.checked_add(st.checked_mul(repeats as i64)?) != Some(val) {
                    ok = false;
                    break;
                }
            }
            if !ok {
                break;
            }
        }
        if !ok {
            break;
        }
        repeats += 1;
    }

    (repeats >= PSEUDOC_MIN_UNROLL_REPEATS).then_some((repeats, stride, base_off))
}

fn format_stride(v: i64) -> String {
    if v >= 0 {
        format!("+{v:#x}")
    } else {
        format!("-{:#x}", v.unsigned_abs())
    }
}

fn format_base(v: i64) -> String {
    if v >= 0 {
        format!("{v:#x}")
    } else {
        format!("-{:#x}", v.unsigned_abs())
    }
}

/// Collapses `>= 4` consecutive structurally identical unrolled statement blocks in `pseudo_c`,
/// keeping iterations 1, 2, and the final iteration verbatim plus an exact stride comment.
pub fn collapse_unrolled_pseudoc(pseudo_c: &str) -> String {
    let lines: Vec<&str> = pseudo_c.lines().collect();
    if lines.len() < PSEUDOC_MIN_UNROLL_REPEATS {
        return pseudo_c.to_string();
    }
    let shapes: Vec<LineShape> = lines.iter().map(|l| parse_line_shape(l)).collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut pos = 0usize;

    while pos < lines.len() {
        let mut best: Option<(usize, usize, i64, i64)> = None;
        for block_len in 1..=MAX_BLOCK_LINES {
            if let Some((repeats, stride, base_off)) =
                match_pseudoc_unrolled(&shapes, pos, block_len)
            {
                let span = repeats * block_len;
                let better = best.is_none_or(|(b_rep, b_len, _, _)| {
                    span > b_rep * b_len || (span == b_rep * b_len && block_len < b_len)
                });
                if better {
                    best = Some((repeats, block_len, stride, base_off));
                }
            }
        }
        if let Some((repeats, block_len, stride, base_off)) = best {
            // Keep iterations 1 and 2 verbatim.
            for line in &lines[pos..pos + 2 * block_len] {
                out.push((*line).to_string());
            }
            let indent = &shapes[pos].indent;
            out.push(format!(
                "{indent}// UNROLLED_LOOP x{repeats} (stride {}, base offset {}) — iterations 3..{} collapsed",
                format_stride(stride),
                format_base(base_off),
                repeats - 1
            ));
            // Keep the final iteration verbatim.
            let last_start = pos + (repeats - 1) * block_len;
            for line in &lines[last_start..pos + repeats * block_len] {
                out.push((*line).to_string());
            }
            pos += repeats * block_len;
        } else {
            out.push(lines[pos].to_string());
            pos += 1;
        }
    }
    out.join("\n")
}
