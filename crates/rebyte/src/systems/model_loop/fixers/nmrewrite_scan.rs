//! Comment/string-safe C++ text scanning helpers and loop/branch/operand micro-rewrite rules
//! (Rules 1..=5) supporting `nmrewrite`.

pub(super) fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

pub(super) fn is_simple_expr(expr: &str) -> bool {
    let t = expr.trim();
    !t.is_empty()
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'>'))
        && !t.contains("--")
        && !t.starts_with("->")
        && !t.ends_with("->")
        && !t.contains("- ")
        && t.split("->").all(|seg| !seg.contains('-'))
}

pub(super) fn find_matching_paren(masked: &[u8], open_at: usize) -> Option<usize> {
    if masked.get(open_at) != Some(&b'(') {
        return None;
    }
    let mut depth = 0usize;
    for (idx, &b) in masked.iter().enumerate().skip(open_at) {
        if b == b'(' {
            depth += 1;
        } else if b == b')' {
            depth -= 1;
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

pub(super) fn find_matching_brace(masked: &[u8], open_at: usize) -> Option<usize> {
    if masked.get(open_at) != Some(&b'{') {
        return None;
    }
    let mut depth = 0usize;
    for (idx, &b) in masked.iter().enumerate().skip(open_at) {
        if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

pub(super) fn find_keyword(masked: &[u8], kw: &[u8], from: usize) -> Option<usize> {
    if kw.is_empty() || from >= masked.len() {
        return None;
    }
    let mut pos = from;
    while pos + kw.len() <= masked.len() {
        if let Some(rel) = masked[pos..].windows(kw.len()).position(|w| w == kw) {
            let at = pos + rel;
            let before_ok = at == 0 || !is_ident_byte(masked[at - 1]);
            let after_ok = at + kw.len() == masked.len() || !is_ident_byte(masked[at + kw.len()]);
            if before_ok && after_ok {
                return Some(at);
            }
            pos = at + 1;
        } else {
            break;
        }
    }
    None
}

pub(super) fn skip_ws(bytes: &[u8], mut at: usize) -> usize {
    while at < bytes.len() && bytes[at].is_ascii_whitespace() {
        at += 1;
    }
    at
}

pub(super) fn replace_span(code: &str, start: usize, end: usize, replacement: &str) -> String {
    let mut out = String::with_capacity(code.len() + replacement.len());
    out.push_str(&code[..start]);
    out.push_str(replacement);
    out.push_str(&code[end..]);
    out
}

pub(super) fn scan_simple_expr_left(masked: &[u8], end: usize) -> usize {
    let mut i = end;
    while i > 0 {
        let b = masked[i - 1];
        if is_ident_byte(b) || b == b'.' {
            i -= 1;
        } else if i >= 2 && masked[i - 2] == b'-' && masked[i - 1] == b'>' {
            i -= 2;
        } else {
            break;
        }
    }
    i
}

pub(super) fn scan_simple_expr_right(masked: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < masked.len() {
        let b = masked[i];
        if is_ident_byte(b) || b == b'.' {
            i += 1;
        } else if i + 1 < masked.len() && masked[i] == b'-' && masked[i + 1] == b'>' {
            i += 2;
        } else {
            break;
        }
    }
    i
}

pub(super) fn mask_comments_and_strings(code: &str) -> Vec<u8> {
    let bytes = code.as_bytes();
    let mut out = bytes.to_vec();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"//") {
            while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                out[i] = b' ';
                i += 1;
            }
        } else if bytes[i..].starts_with(b"/*") {
            out[i] = b' ';
            out[i + 1] = b' ';
            i += 2;
            while i < bytes.len() {
                if bytes[i..].starts_with(b"*/") {
                    out[i] = b' ';
                    out[i + 1] = b' ';
                    i += 2;
                    break;
                }
                if bytes[i] != b'\n' && bytes[i] != b'\r' {
                    out[i] = b' ';
                }
                i += 1;
            }
        } else if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            out[i] = b' ';
            i += 1;
            while i < bytes.len() {
                let b = bytes[i];
                if b == b'\\' && i + 1 < bytes.len() {
                    out[i] = b' ';
                    if bytes[i + 1] != b'\n' && bytes[i + 1] != b'\r' {
                        out[i + 1] = b' ';
                    }
                    i += 2;
                    continue;
                }
                if b != b'\n' && b != b'\r' {
                    out[i] = b' ';
                }
                i += 1;
                if b == quote {
                    break;
                }
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Rule 1: `for (...; i < n; ...)` <-> `for (...; i != n; ...)`.
pub(super) fn rewrite_loop_bound_lt_ne(code: &str, masked: &[u8]) -> Option<String> {
    let mut pos = 0;
    while let Some(kw) = find_keyword(masked, b"for", pos) {
        let open = skip_ws(masked, kw + 3);
        if let Some(close) = find_matching_paren(masked, open) {
            let inside = &masked[open + 1..close];
            let semis: Vec<usize> = inside
                .iter()
                .enumerate()
                .filter_map(|(i, &b)| (b == b';').then_some(open + 1 + i))
                .collect();
            if semis.len() == 2 {
                let cond_start = semis[0] + 1;
                let cond_end = semis[1];
                let cond = &code[cond_start..cond_end];
                if let Some(rel) = cond.find(" < ") {
                    let s = cond_start + rel;
                    return Some(replace_span(code, s, s + 3, " != "));
                }
                if let Some(rel) = cond.find(" != ") {
                    let s = cond_start + rel;
                    return Some(replace_span(code, s, s + 4, " < "));
                }
            }
        }
        pos = kw + 3;
    }
    None
}

/// Rule 2: `for (int i = ...)` <-> `for (unsigned int i = ...)` (and `int32_t` <-> `uint32_t`).
pub(super) fn rewrite_loop_counter_sign(code: &str, masked: &[u8]) -> Option<String> {
    let mut pos = 0;
    while let Some(kw) = find_keyword(masked, b"for", pos) {
        let open = skip_ws(masked, kw + 3);
        if let Some(close) = find_matching_paren(masked, open) {
            let header = &code[open + 1..close];
            let semi = header.find(';')?;
            let init = &header[..semi];
            for (from, to) in [
                ("unsigned int ", "int "),
                ("int ", "unsigned int "),
                ("uint32_t ", "int32_t "),
                ("int32_t ", "uint32_t "),
                ("size_t ", "int "),
            ] {
                if let Some(rel) = init.find(from) {
                    let s = open + 1 + rel;
                    if s == open + 1 || !is_ident_byte(masked[s - 1]) {
                        return Some(replace_span(code, s, s + from.len(), to));
                    }
                }
            }
        }
        pos = kw + 3;
    }
    None
}

/// Rule 3: `if (c) a = x; else a = y;` <-> `a = (c) ? (x) : (y);`.
pub(super) fn rewrite_if_else_ternary(code: &str, masked: &[u8]) -> Option<String> {
    let mut pos = 0;
    while let Some(kw) = find_keyword(masked, b"if", pos) {
        let open = skip_ws(masked, kw + 2);
        if let Some(close) = find_matching_paren(masked, open) {
            let cond = code[open + 1..close].trim();
            let then_start = skip_ws(masked, close + 1);
            if masked.get(then_start) != Some(&b'{')
                && let Some(semi1_rel) = masked[then_start..].iter().position(|&b| b == b';')
            {
                let semi1 = then_start + semi1_rel;
                let else_at = skip_ws(masked, semi1 + 1);
                if masked[else_at..].starts_with(b"else")
                    && (else_at + 4 == masked.len() || !is_ident_byte(masked[else_at + 4]))
                {
                    let else_start = skip_ws(masked, else_at + 4);
                    if masked.get(else_start) != Some(&b'{')
                        && let Some(semi2_rel) =
                            masked[else_start..].iter().position(|&b| b == b';')
                    {
                        let semi2 = else_start + semi2_rel;
                        if let (Some((lhs1, rhs1)), Some((lhs2, rhs2))) = (
                            split_simple_assign(&code[then_start..semi1]),
                            split_simple_assign(&code[else_start..semi2]),
                        ) && lhs1 == lhs2
                        {
                            let repl = format!("{lhs1} = ({cond}) ? ({rhs1}) : ({rhs2});");
                            return Some(replace_span(code, kw, semi2 + 1, &repl));
                        }
                    }
                }
            }
        }
        pos = kw + 2;
    }
    for (idx, &b) in masked.iter().enumerate() {
        if b != b'?' {
            continue;
        }
        let stmt_start = masked[..idx]
            .iter()
            .rposition(|&c| matches!(c, b';' | b'{' | b'}' | b'\n'))
            .map(|p| p + 1)
            .unwrap_or(0);
        let stmt_start = skip_ws(masked, stmt_start);
        let Some(semi_rel) = masked[idx + 1..].iter().position(|&c| c == b';') else {
            continue;
        };
        let stmt_end = idx + 1 + semi_rel;
        let Some((lhs, rhs)) = split_simple_assign(&code[stmt_start..stmt_end]) else {
            continue;
        };
        if let Some((cond, rest)) = rhs.split_once('?')
            && let Some((a, b)) = rest.split_once(':')
            && !a.contains('?')
            && !b.contains(':')
        {
            let repl = format!(
                "if ({}) {lhs} = {}; else {lhs} = {};",
                cond.trim(),
                a.trim(),
                b.trim()
            );
            return Some(replace_span(code, stmt_start, stmt_end + 1, &repl));
        }
    }
    None
}

fn split_simple_assign(stmt: &str) -> Option<(&str, &str)> {
    let bytes = stmt.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'='
            && bytes.get(i + 1) != Some(&b'=')
            && (i == 0
                || !matches!(
                    bytes[i - 1],
                    b'=' | b'!' | b'<' | b'>' | b'+' | b'-' | b'*' | b'/' | b'&' | b'|' | b'^'
                ))
        {
            let lhs = stmt[..i].trim();
            let rhs = stmt[i + 1..].trim();
            if is_simple_expr(lhs) && !rhs.is_empty() {
                return Some((lhs, rhs));
            }
            return None;
        }
    }
    None
}

/// Rule 4: Commutative operand swap `a + b` <-> `b + a` or `a == b` <-> `b == a`.
pub(super) fn rewrite_commutative_add_eq(code: &str, masked: &[u8]) -> Option<String> {
    for op in [" == ", " != ", " + "] {
        let op_bytes = op.as_bytes();
        let mut pos = 0;
        while let Some(rel) = masked[pos..]
            .windows(op_bytes.len())
            .position(|w| w == op_bytes)
        {
            let at = pos + rel;
            let lhs_start = scan_simple_expr_left(masked, at);
            let rhs_end = scan_simple_expr_right(masked, at + op_bytes.len());
            let lhs = code[lhs_start..at].trim();
            let rhs = code[at + op_bytes.len()..rhs_end].trim();
            if is_simple_expr(lhs) && is_simple_expr(rhs) && lhs != rhs {
                let before = masked[..lhs_start]
                    .iter()
                    .rposition(|b| !b.is_ascii_whitespace());
                let after = masked[rhs_end..]
                    .iter()
                    .position(|b| !b.is_ascii_whitespace());
                let lhs_safe =
                    before.is_none_or(|i| !matches!(masked[i], b'*' | b'/' | b'%' | b'-'));
                let rhs_safe = after
                    .is_none_or(|rel_a| !matches!(masked[rhs_end + rel_a], b'*' | b'/' | b'%'));
                if lhs_safe && rhs_safe {
                    return Some(replace_span(
                        code,
                        lhs_start,
                        rhs_end,
                        &format!("{rhs}{op}{lhs}"),
                    ));
                }
            }
            pos = at + op_bytes.len();
        }
    }
    None
}

/// Rule 5: `if (ptr != nullptr)` <-> `if (ptr)` (and `== nullptr` <-> `!ptr`).
pub(super) fn rewrite_ptr_null_explicit(code: &str, masked: &[u8]) -> Option<String> {
    for kw in [b"if".as_slice(), b"while".as_slice()] {
        let mut pos = 0;
        while let Some(at) = find_keyword(masked, kw, pos) {
            let open = skip_ws(masked, at + kw.len());
            if let Some(close) = find_matching_paren(masked, open) {
                let cond = code[open + 1..close].trim();
                if let Some(lhs) = cond.strip_suffix(" != nullptr")
                    && is_simple_expr(lhs)
                {
                    return Some(replace_span(code, open + 1, close, lhs.trim()));
                }
                if let Some(lhs) = cond.strip_suffix(" == nullptr")
                    && is_simple_expr(lhs)
                {
                    return Some(replace_span(
                        code,
                        open + 1,
                        close,
                        &format!("!{}", lhs.trim()),
                    ));
                }
                if let Some(inner) = cond.strip_prefix('!')
                    && is_simple_expr(inner)
                {
                    return Some(replace_span(
                        code,
                        open + 1,
                        close,
                        &format!("{} == nullptr", inner.trim()),
                    ));
                }
                if is_simple_expr(cond) && !cond.chars().all(|c| c.is_ascii_digit()) {
                    return Some(replace_span(
                        code,
                        open + 1,
                        close,
                        &format!("{cond} != nullptr"),
                    ));
                }
            }
            pos = at + kw.len();
        }
    }
    None
}
