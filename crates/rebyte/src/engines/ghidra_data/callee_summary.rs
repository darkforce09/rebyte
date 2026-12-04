//! Deterministic zero-LLM 1-line summaries of verified C++ function bodies for prompt context
//! when full callee bodies are omitted due to size or budget caps.

use rebyte_core::number_text::head;

/// Builds a deterministic zero-LLM 1-line summary (`<= 120` chars) of an accepted C++ body
/// (return expression, direct callees, globals, interlocked/loop traits) for large callees.
pub fn summarize_verified_body(cpp_signature: &str, cpp_code: &str, self_addr: u64) -> String {
    let self_name = format!("FUN_{self_addr:x}");
    let mut parts: Vec<String> = Vec::new();
    let body = cpp_code
        .find('{')
        .map_or(cpp_code, |pos| &cpp_code[pos + 1..]);
    let mut callees: Vec<String> = Vec::new();
    let mut globals: Vec<String> = Vec::new();
    let mut return_expr: Option<String> = None;
    let mut has_loop = false;
    let mut has_atomic = false;
    for raw in body.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if line.starts_with("for ")
            || line.starts_with("for(")
            || line.starts_with("while ")
            || line.starts_with("while(")
            || line.starts_with("do ")
            || line == "do{"
        {
            has_loop = true;
        }
        if line.contains("_Interlocked") || line.contains("atomic") {
            has_atomic = true;
        }
        if return_expr.is_none()
            && let Some(rest) = line.strip_prefix("return ")
        {
            let expr = rest.trim_end_matches(';').trim();
            if !expr.is_empty() && expr.len() <= 40 {
                return_expr = Some(expr.to_string());
            }
        }
        for tok in line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            if tok.len() == 13
                && tok.starts_with("FUN_14")
                && tok != self_name
                && callees.len() < 2
                && !callees.iter().any(|c| c == tok)
            {
                callees.push(tok.to_string());
            } else if tok.len() == 13
                && (tok.starts_with("DAT_14") || tok.starts_with("PTR_14"))
                && globals.is_empty()
                && !globals.iter().any(|g| g == tok)
            {
                globals.push(tok.to_string());
            }
        }
    }
    if has_atomic {
        parts.push("atomic".to_string());
    }
    if has_loop {
        parts.push("loop".to_string());
    }
    if !callees.is_empty() {
        parts.push(format!("calls {}", callees.join(", ")));
    }
    if !globals.is_empty() {
        parts.push(format!("touches {}", globals.join(", ")));
    }
    if let Some(ret) = return_expr {
        parts.push(format!("returns `{ret}`"));
    } else if cpp_signature.starts_with("void ") && parts.is_empty() {
        parts.push("void body".to_string());
    }
    let summary = parts.join("; ");
    if summary.chars().count() > 120 {
        format!("{}...", head(&summary, 117))
    } else {
        summary
    }
}
