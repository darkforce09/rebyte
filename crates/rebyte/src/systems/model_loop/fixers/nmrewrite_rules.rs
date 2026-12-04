//! Expression, register-allocation, loop-guard, alias-pin, polarity, and atomic micro-rewrite
//! rules (Rules 6..=12) supporting `nmrewrite`.

use super::nmrewrite_scan::{
    find_keyword, find_matching_brace, find_matching_paren, is_ident_byte, is_simple_expr,
    replace_span, scan_simple_expr_left, scan_simple_expr_right, skip_ws,
};

/// Rule 6: `++i` <-> `i++` (and `--i` <-> `i--`) in standalone step/expression positions.
pub(super) fn rewrite_inc_pre_post(code: &str, masked: &[u8]) -> Option<String> {
    for op in [b"++", b"--"] {
        let op_str = std::str::from_utf8(op).unwrap_or("++");
        let mut pos = 0;
        while let Some(rel) = masked[pos..].windows(2).position(|w| w == op) {
            let at = pos + rel;
            if at + 2 < masked.len() && is_ident_byte(masked[at + 2]) {
                let end = scan_simple_expr_right(masked, at + 2);
                let next_ws = skip_ws(masked, end);
                if matches!(masked.get(next_ws), Some(b';' | b')' | b',')) {
                    let ident = &code[at + 2..end];
                    return Some(replace_span(code, at, end, &format!("{ident}{op_str}")));
                }
            }
            if at > 0 && is_ident_byte(masked[at - 1]) {
                let start = scan_simple_expr_left(masked, at);
                let next_ws = skip_ws(masked, at + 2);
                if start < at && matches!(masked.get(next_ws), Some(b';' | b')' | b',')) {
                    let ident = &code[start..at];
                    return Some(replace_span(
                        code,
                        start,
                        at + 2,
                        &format!("{op_str}{ident}"),
                    ));
                }
            }
            pos = at + 2;
        }
    }
    None
}

/// Rule 7: Explicit temporary split on a non-trivial `return <expr>;` for register allocation.
pub(super) fn rewrite_temp_split_return(code: &str, masked: &[u8]) -> Option<String> {
    let mut pos = 0;
    while let Some(kw) = find_keyword(masked, b"return", pos) {
        let expr_start = skip_ws(masked, kw + 6);
        if let Some(semi_rel) = masked[expr_start..].iter().position(|&b| b == b';') {
            let semi = expr_start + semi_rel;
            let expr = code[expr_start..semi].trim();
            if !expr.is_empty()
                && !is_simple_expr(expr)
                && !expr.contains('\n')
                && !code.contains("_nm_tmp")
            {
                let repl = format!("{{ auto _nm_tmp = ({expr}); return _nm_tmp; }}");
                return Some(replace_span(code, kw, semi + 1, &repl));
            }
        }
        pos = kw + 6;
    }
    None
}

/// Rule 8: `while (cond) { body }` -> `if (cond) { do { body } while (cond); }`.
pub(super) fn rewrite_while_do_while_guard(code: &str, masked: &[u8]) -> Option<String> {
    let mut pos = 0;
    while let Some(kw) = find_keyword(masked, b"while", pos) {
        let prev_non_ws = masked[..kw].iter().rposition(|b| !b.is_ascii_whitespace());
        if prev_non_ws.is_some_and(|i| masked[i] == b'}') {
            pos = kw + 5;
            continue;
        }
        let open = skip_ws(masked, kw + 5);
        if let Some(close) = find_matching_paren(masked, open) {
            let body_open = skip_ws(masked, close + 1);
            if let Some(body_close) = find_matching_brace(masked, body_open) {
                let cond = code[open + 1..close].trim();
                let body = &code[body_open..=body_close];
                let repl = format!("if ({cond}) {{ do {body} while ({cond}); }}");
                return Some(replace_span(code, kw, body_close + 1, &repl));
            }
        }
        pos = kw + 5;
    }
    None
}

/// Rule 9: Toggle `0u`/`0U` <-> `0` in comparisons and initializers.
pub(super) fn rewrite_zero_literal_unsigned(code: &str, masked: &[u8]) -> Option<String> {
    for (from, to) in [
        (" 0u", " 0"),
        (" 0U", " 0"),
        ("== 0;", "== 0u;"),
        ("== 0)", "== 0u)"),
        ("!= 0)", "!= 0u)"),
        ("= 0;", "= 0u;"),
    ] {
        let needle = from.as_bytes();
        if let Some(at) = masked.windows(needle.len()).position(|w| w == needle) {
            let end = at + needle.len();
            if from.ends_with('u') || from.ends_with('U') {
                if end == masked.len() || !is_ident_byte(masked[end]) {
                    return Some(replace_span(code, at, end, to));
                }
            } else {
                return Some(replace_span(code, at, end, to));
            }
        }
    }
    None
}

/// Rule 10: Alias-pin `p->field` -> `(&p->field)[0]` to prevent MSVC `/O2` load hoisting.
pub(super) fn rewrite_member_addr_pin(code: &str, masked: &[u8]) -> Option<String> {
    let mut pos = 0;
    while let Some(rel) = masked[pos..].windows(2).position(|w| w == b"->") {
        let arrow = pos + rel;
        let obj_start = scan_simple_expr_left(masked, arrow);
        let fld_end = scan_simple_expr_right(masked, arrow + 2);
        let before = masked[..obj_start]
            .iter()
            .rposition(|b| !b.is_ascii_whitespace());
        let after = masked[fld_end..]
            .iter()
            .position(|b| !b.is_ascii_whitespace())
            .map(|r| fld_end + r);
        let not_pinned = before.is_none_or(|i| masked[i] != b'&');
        let not_call = after.is_none_or(|i| masked[i] != b'(' && masked[i] != b'[');
        if obj_start < arrow && arrow + 2 < fld_end && not_pinned && not_call {
            let access = &code[obj_start..fld_end];
            return Some(replace_span(
                code,
                obj_start,
                fld_end,
                &format!("(&{access})[0]"),
            ));
        }
        pos = arrow + 2;
    }
    None
}

/// Rule 11: Flip `if (cond) return a; return b;` -> `if (!(cond)) return b; return a;`.
pub(super) fn rewrite_early_return_polarity(code: &str, masked: &[u8]) -> Option<String> {
    let mut pos = 0;
    while let Some(kw) = find_keyword(masked, b"if", pos) {
        let open = skip_ws(masked, kw + 2);
        if let Some(close) = find_matching_paren(masked, open) {
            let cond = code[open + 1..close].trim();
            let first = skip_ws(masked, close + 1);
            if masked[first..].starts_with(b"return ")
                && let Some(semi1_rel) = masked[first..].iter().position(|&b| b == b';')
            {
                let semi1 = first + semi1_rel;
                let second = skip_ws(masked, semi1 + 1);
                if masked[second..].starts_with(b"return ")
                    && let Some(semi2_rel) = masked[second..].iter().position(|&b| b == b';')
                {
                    let semi2 = second + semi2_rel;
                    let ret1 = code[first..=semi1].trim();
                    let ret2 = code[second..=semi2].trim();
                    let repl = format!("if (!({cond})) {ret2} {ret1}");
                    return Some(replace_span(code, kw, semi2 + 1, &repl));
                }
            }
        }
        pos = kw + 2;
    }
    None
}

/// Rule 12: `_InterlockedDecrement(p)` <-> `_InterlockedExchangeAdd(p, -1)` (and Increment / +1).
pub(super) fn rewrite_interlocked_exchange_add(code: &str, masked: &[u8]) -> Option<String> {
    for (kw, delta) in [
        (b"_InterlockedDecrement".as_slice(), "-1"),
        (b"_InterlockedIncrement".as_slice(), "1"),
    ] {
        if let Some(at) = find_keyword(masked, kw, 0) {
            let open = skip_ws(masked, at + kw.len());
            if let Some(close) = find_matching_paren(masked, open) {
                let arg = code[open + 1..close].trim();
                if !arg.is_empty() && !arg.contains(',') {
                    let repl = format!("_InterlockedExchangeAdd({arg}, {delta})");
                    return Some(replace_span(code, at, close + 1, &repl));
                }
            }
        }
    }
    if let Some(at) = find_keyword(masked, b"_InterlockedExchangeAdd", 0) {
        let open = skip_ws(masked, at + b"_InterlockedExchangeAdd".len());
        if let Some(close) = find_matching_paren(masked, open)
            && let Some((arg, delta)) = code[open + 1..close].split_once(',')
        {
            let target = match delta.trim() {
                "-1" => Some("_InterlockedDecrement"),
                "1" => Some("_InterlockedIncrement"),
                _ => None,
            };
            if let Some(name) = target {
                let repl = format!("{name}({})", arg.trim());
                return Some(replace_span(code, at, close + 1, &repl));
            }
        }
    }
    None
}
