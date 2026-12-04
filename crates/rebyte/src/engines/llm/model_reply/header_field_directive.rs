//! Deterministic `// HEADER_FIELDS` directive applier that splits `pad_*` byte arrays at exact
//! hex offsets and inserts member declarations without asking models to do hex arithmetic.

use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Directive {
    Field {
        class_name: String,
        offset: u64,
        ty: String,
        name: String,
        array_len: Option<u64>,
    },
    Method {
        class_name: String,
        decl: String,
    },
}

/// Applies a `// HEADER_FIELDS` directive block to `current_header`.
///
/// Supported directives (one per non-empty, non-comment line):
/// - `FIELD <Class> 0x<hex_offset> <type> <name>;` (arrays like `int m_10[4];` supported)
/// - `METHOD <Class> <member_signature>;`
pub fn apply_header_fields(current_header: &str, directives_text: &str) -> Result<String, String> {
    let directives = parse_directives(directives_text)?;
    if directives.is_empty() {
        return Err("`// HEADER_FIELDS` contained no FIELD or METHOD directives".to_string());
    }
    let mut working = current_header.replace("\r\n", "\n").replace('\r', "\n");
    let had_trailing_nl = working.ends_with('\n');
    for directive in directives {
        working = match directive {
            Directive::Field {
                class_name,
                offset,
                ty,
                name,
                array_len,
            } => apply_field_directive(&working, &class_name, offset, &ty, &name, array_len)?,
            Directive::Method { class_name, decl } => {
                apply_method_directive(&working, &class_name, &decl)?
            }
        };
    }
    if had_trailing_nl && !working.ends_with('\n') && !working.is_empty() {
        working.push('\n');
    }
    Ok(working)
}

fn parse_directives(text: &str) -> Result<Vec<Directive>, String> {
    let mut out = Vec::new();
    for (idx, raw_line) in text.lines().enumerate() {
        let line = strip_line_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("FIELD ") {
            out.push(parse_field_line(rest.trim(), idx + 1)?);
        } else if let Some(rest) = line.strip_prefix("METHOD ") {
            out.push(parse_method_line(rest.trim(), idx + 1)?);
        } else {
            return Err(format!(
                "`// HEADER_FIELDS` line {} must start with `FIELD ` or `METHOD `: `{line}`",
                idx + 1
            ));
        }
    }
    Ok(out)
}

fn strip_line_comment(line: &str) -> &str {
    match line.find("//") {
        Some(pos) => &line[..pos],
        None => line,
    }
}

fn parse_field_line(rest: &str, line_no: usize) -> Result<Directive, String> {
    let body = rest.trim_end_matches(';').trim();
    let mut parts = body.splitn(3, char::is_whitespace);
    let class_name = parts
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("`// HEADER_FIELDS` line {line_no}: missing class name"))?
        .to_string();
    let off_tok = parts
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("`// HEADER_FIELDS` line {line_no}: missing hex offset"))?;
    let offset = parse_hex_or_dec(off_tok)
        .ok_or_else(|| format!("`// HEADER_FIELDS` line {line_no}: invalid offset `{off_tok}`"))?;
    let decl = parts
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("`// HEADER_FIELDS` line {line_no}: missing `<type> <name>`"))?;
    let (ty, name, array_len) = split_type_and_name(decl).ok_or_else(|| {
        format!("`// HEADER_FIELDS` line {line_no}: could not parse `<type> <name>` from `{decl}`")
    })?;
    Ok(Directive::Field {
        class_name,
        offset,
        ty,
        name,
        array_len,
    })
}

fn parse_method_line(rest: &str, line_no: usize) -> Result<Directive, String> {
    let (class_name, sig) = rest
        .split_once(char::is_whitespace)
        .ok_or_else(|| format!("`// HEADER_FIELDS` line {line_no}: missing method signature"))?;
    let sig = sig.trim();
    if class_name.is_empty() || sig.is_empty() {
        return Err(format!(
            "`// HEADER_FIELDS` line {line_no}: incomplete METHOD directive"
        ));
    }
    let decl = if sig.ends_with(';') {
        sig.to_string()
    } else {
        format!("{sig};")
    };
    Ok(Directive::Method {
        class_name: class_name.to_string(),
        decl,
    })
}

fn split_type_and_name(decl: &str) -> Option<(String, String, Option<u64>)> {
    let trimmed = decl.trim().trim_end_matches(';').trim();
    let (without_arr, array_len) = if trimmed.ends_with(']') {
        let open = trimmed.rfind('[')?;
        let count_str = trimmed[open + 1..trimmed.len() - 1].trim();
        let count = parse_hex_or_dec(count_str)?;
        if count == 0 {
            return None;
        }
        (trimmed[..open].trim(), Some(count))
    } else {
        (trimmed, None)
    };
    let name_start = without_arr
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .map(|i| i + 1)
        .unwrap_or(0);
    let name = without_arr[name_start..].trim();
    let ty = without_arr[..name_start].trim();
    if name.is_empty()
        || ty.is_empty()
        || !name.bytes().next()?.is_ascii_alphabetic() && !name.starts_with('_')
    {
        return None;
    }
    Some((ty.to_string(), name.to_string(), array_len))
}

fn parse_hex_or_dec(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u64>().ok()
    }
}

/// Computes the exact MSVC x64 byte size of primitive/pointer types supported by `FIELD`.
pub fn msvc_x64_type_size(ty: &str, array_len: Option<u64>) -> Option<u64> {
    let norm = ty.split_whitespace().collect::<Vec<_>>().join(" ");
    let base_size: u64 = if norm.contains('*') {
        8
    } else {
        let stripped = norm
            .replace("const ", "")
            .replace(" const", "")
            .replace("volatile ", "")
            .replace(" volatile", "");
        match stripped.trim() {
            "bool" | "char" | "signed char" | "unsigned char" | "uint8_t" | "int8_t" => 1,
            "short" | "signed short" | "unsigned short" | "short int" | "unsigned short int"
            | "uint16_t" | "int16_t" | "wchar_t" => 2,
            "int" | "signed" | "signed int" | "unsigned" | "unsigned int" | "long"
            | "signed long" | "unsigned long" | "long int" | "unsigned long int" | "float"
            | "uint32_t" | "int32_t" | "DWORD" => 4,
            "double"
            | "long long"
            | "signed long long"
            | "unsigned long long"
            | "long long int"
            | "unsigned long long int"
            | "uint64_t"
            | "int64_t"
            | "size_t"
            | "uintptr_t"
            | "intptr_t"
            | "ptrdiff_t"
            | "__int64"
            | "unsigned __int64" => 8,
            _ => return None,
        }
    };
    Some(base_size.saturating_mul(array_len.unwrap_or(1)))
}

struct ClassSpan {
    body_start_line: usize,
    close_line: usize,
}

fn find_class_span(lines: &[&str], class_name: &str) -> Option<ClassSpan> {
    let mut start_line = None;
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = strip_line_comment(line).trim();
        let after_kw = trimmed
            .strip_prefix("struct ")
            .or_else(|| trimmed.strip_prefix("class "));
        let Some(rest) = after_kw else {
            continue;
        };
        let rest = rest.trim_start();
        if !rest.starts_with(class_name) {
            continue;
        }
        let next = rest.as_bytes().get(class_name.len()).copied();
        let boundary = next.is_none_or(|b| matches!(b, b' ' | b'\t' | b':' | b'{' | b';'));
        if !boundary || trimmed.ends_with(';') && !trimmed.contains('{') {
            continue;
        }
        start_line = Some(idx);
        break;
    }
    let start = start_line?;
    let mut depth = 0i32;
    let mut seen_open = false;
    let mut body_start = start;
    for (idx, line) in lines.iter().enumerate().skip(start) {
        let clean = strip_line_comment(line);
        for b in clean.bytes() {
            if b == b'{' {
                if !seen_open {
                    seen_open = true;
                    body_start = idx;
                }
                depth += 1;
            } else if b == b'}' {
                depth -= 1;
                if seen_open && depth == 0 {
                    return Some(ClassSpan {
                        body_start_line: body_start,
                        close_line: idx,
                    });
                }
            }
        }
    }
    None
}

fn parse_pad_line(line: &str) -> Option<(String, u64, u64)> {
    let trimmed = strip_line_comment(line).trim();
    let rest = trimmed
        .strip_prefix("char ")
        .or_else(|| trimmed.strip_prefix("unsigned char "))?;
    let rest = rest.trim_start();
    let after_pad = rest
        .strip_prefix("pad_")
        .or_else(|| rest.strip_prefix("_pad_"))
        .or_else(|| rest.strip_prefix("_pad"))?;
    let open = after_pad.find('[')?;
    let close = after_pad[open + 1..].find(']')? + open + 1;
    let hex_part = after_pad[..open].trim().trim_start_matches("0x");
    let start_off = u64::from_str_radix(hex_part, 16).ok()?;
    let len = parse_hex_or_dec(&after_pad[open + 1..close])?;
    let indent_len = line.len() - line.trim_start().len();
    Some((line[..indent_len].to_string(), start_off, len))
}

fn apply_field_directive(
    header: &str,
    class_name: &str,
    offset: u64,
    ty: &str,
    name: &str,
    array_len: Option<u64>,
) -> Result<String, String> {
    let field_size = msvc_x64_type_size(ty, array_len).ok_or_else(|| {
        format!(
            "`// HEADER_FIELDS`: unknown byte size for non-primitive type `{ty}`; use `// HEADER_PATCH` instead"
        )
    })?;
    let lines: Vec<&str> = header.lines().collect();
    let span = find_class_span(&lines, class_name).ok_or_else(|| {
        format!("`// HEADER_FIELDS`: class/struct `{class_name}` definition not found in header")
    })?;
    let field_end = offset.saturating_add(field_size);
    let mut target_pad: Option<(usize, String, u64, u64)> = None;
    for (idx, line) in lines
        .iter()
        .enumerate()
        .take(span.close_line)
        .skip(span.body_start_line)
    {
        if let Some((indent, pad_start, pad_len)) = parse_pad_line(line) {
            let pad_end = pad_start.saturating_add(pad_len);
            if offset >= pad_start && field_end <= pad_end {
                target_pad = Some((idx, indent, pad_start, pad_len));
                break;
            }
        }
    }
    let Some((pad_idx, indent, pad_start, pad_len)) = target_pad else {
        return Err(format!(
            "`// HEADER_FIELDS`: no `char pad_...[...]` covers {class_name}+0x{offset:x} ({field_size} bytes); use `// HEADER_PATCH`"
        ));
    };
    let pad_end = pad_start + pad_len;
    let mut replacement = Vec::new();
    if offset > pad_start {
        let before = offset - pad_start;
        replacement.push(format!("{indent}char pad_{pad_start:x}[0x{before:x}];"));
    }
    let field_decl = match array_len {
        Some(n) => format!("{indent}{ty} {name}[{n}];"),
        None => format!("{indent}{ty} {name};"),
    };
    replacement.push(field_decl);
    if field_end < pad_end {
        let after = pad_end - field_end;
        replacement.push(format!("{indent}char pad_{field_end:x}[0x{after:x}];"));
    }
    let assert_line = format!(
        "static_assert(__builtin_offsetof({class_name}, {name}) == 0x{offset:x}, \"{class_name}::{name}\");"
    );
    let has_assert = header.contains(&format!("__builtin_offsetof({class_name}, {name})"));

    let mut out_lines: Vec<String> = Vec::with_capacity(lines.len() + 4);
    for (idx, line) in lines.iter().enumerate() {
        if idx == pad_idx {
            out_lines.extend(replacement.iter().cloned());
        } else {
            out_lines.push((*line).to_string());
            if idx == span.close_line && !has_assert {
                out_lines.push(assert_line.clone());
            }
        }
    }
    Ok(out_lines.join("\n"))
}

fn apply_method_directive(header: &str, class_name: &str, decl: &str) -> Result<String, String> {
    let lines: Vec<&str> = header.lines().collect();
    let span = find_class_span(&lines, class_name).ok_or_else(|| {
        format!("`// HEADER_FIELDS`: class/struct `{class_name}` definition not found in header")
    })?;
    let existing: HashSet<&str> = lines[span.body_start_line..span.close_line]
        .iter()
        .map(|l| l.trim())
        .collect();
    if existing.contains(decl.trim()) {
        return Ok(header.to_string());
    }
    let indent = lines[span.body_start_line + 1..span.close_line]
        .iter()
        .find_map(|l| {
            let trimmed = l.trim();
            if trimmed.is_empty() || trimmed.ends_with(':') {
                None
            } else {
                Some(&l[..l.len() - l.trim_start().len()])
            }
        })
        .unwrap_or("  ");
    let mut out_lines: Vec<String> = Vec::with_capacity(lines.len() + 1);
    for (idx, line) in lines.iter().enumerate() {
        if idx == span.close_line {
            out_lines.push(format!("{indent}{decl}"));
        }
        out_lines.push((*line).to_string());
    }
    Ok(out_lines.join("\n"))
}
