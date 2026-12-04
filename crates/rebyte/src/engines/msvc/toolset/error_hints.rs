//! Targeted build-error hints for common MSVC diagnostics and conflicting symbol declarations.

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Returns true when `needle` appears in `haystack` bounded on both sides by non-word characters.
fn contains_whole_word(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let bytes = haystack.as_bytes();
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(needle) {
        let at = start + rel;
        let end = at + needle.len();
        let before_ok = at == 0 || !is_word(bytes[at - 1]);
        let after_ok = end == bytes.len() || !is_word(bytes[end]);
        if before_ok && after_ok {
            return true;
        }
        start = at + needle.len();
    }
    false
}

/// Extracts single-quoted identifiers (e.g. `'DAT_1423abcd0'`) and `FUN_14...` /
/// `DAT_14...` / `PTR_14...` symbols inside quoted C++ signatures from MSVC
/// diagnostic lines mentioning `C2371`, `C2040`, or `C2556`.
fn extract_redeclared_symbols(errors: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut push_unique = |sym: &str| {
        if !sym.is_empty() && !found.iter().any(|existing: &String| existing == sym) {
            found.push(sym.to_string());
        }
    };
    for line in errors.lines() {
        if !(line.contains("C2371")
            || line.contains("C2040")
            || line.contains("C2556")
            || line.contains("different basic types")
            || line.contains("differs in levels of indirection")
            || line.contains("overloaded function differs only by return type"))
        {
            continue;
        }
        let mut rest = line;
        while let Some(open) = rest.find('\'') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('\'') else {
                break;
            };
            let ident = after[..close].trim();
            if !ident.is_empty() && ident.bytes().all(is_word) {
                push_unique(ident);
            } else {
                let bytes = ident.as_bytes();
                for prefix in ["FUN_14", "DAT_14", "PTR_14"] {
                    let mut at = 0usize;
                    while let Some(rel) = ident[at..].find(prefix) {
                        let start = at + rel;
                        let mut end = start + prefix.len();
                        while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                            end += 1;
                        }
                        if end > start + prefix.len() {
                            push_unique(&ident[start..end]);
                        }
                        at = end;
                    }
                }
            }
            rest = &after[close + 1..];
        }
    }
    found
}

/// Finds up to 4 existing declaration lines in `existing_source` matching `symbol`
/// as a whole word so `C2371`/`C2040` feedback can quote the exact existing type.
fn find_existing_declarations(existing_source: &str, symbol: &str) -> Vec<String> {
    let mut matches = Vec::new();
    for line in existing_source.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        if !contains_whole_word(trimmed, symbol) {
            continue;
        }
        if trimmed.starts_with("extern ")
            || trimmed.ends_with(';')
            || trimmed.contains(&format!("{symbol}("))
        {
            if !matches.iter().any(|m| m == trimmed) {
                matches.push(trimmed.to_string());
            }
            if matches.len() >= 4 {
                break;
            }
        }
    }
    matches
}

/// Returns targeted diagnostics for common MSVC build failures (Ghidra pseudo-types,
/// `extern void DAT_*`, redeclarations, `override`, `static_assert`, duplicate bodies, missing members).
pub fn compiler_error_hints(errors: &str) -> String {
    compiler_error_hints_with_source(errors, "")
}

/// Like [`compiler_error_hints`], and quotes matching lines from `existing_source`
/// when `C2371`/`C2040`/`C2556` reports a conflicting redeclaration.
pub fn compiler_error_hints_with_source(errors: &str, existing_source: &str) -> String {
    let mut hints: Vec<String> = Vec::new();
    let has_ghidra_type = [
        "'undefined",
        "'uint'",
        "'uchar'",
        "'ushort'",
        "'ulonglong'",
        "'longlong'",
        "'byte'",
        "CONCAT44",
        "CONCAT22",
        "SUB84",
        "ZEXT48",
        "SEXT48",
    ]
    .iter()
    .any(|token| errors.contains(token));
    if has_ghidra_type {
        hints.push(
            "- Ghidra pseudo-types/macros do not exist in MSVC C++. Replace `undefined8` -> `unsigned long long` (or pointer), `undefined4` -> `int` (or `unsigned int`), `undefined2` -> `short` (or `unsigned short`), `undefined1`/`undefined`/`byte`/`uchar` -> `unsigned char`, `uint` -> `unsigned int`, `ushort` -> `unsigned short`, `longlong` -> `long long`, `ulonglong` -> `unsigned long long`, `CONCAT44(hi, lo)` -> `(((unsigned long long)(unsigned int)(hi) << 32) | (unsigned int)(lo))`, `SUB84(x, 0)` -> `(int)(x)`.".to_string(),
        );
    }
    if errors.contains("C2182") {
        hints.push(
            "- `C2182`: never declare globals as `extern void DAT_...;` — use `extern void* DAT_...;` (or `extern unsigned char DAT_...[];` / the exact scalar type).".to_string(),
        );
    }
    if errors.contains("C2371")
        || errors.contains("C2040")
        || errors.contains("C2556")
        || errors.contains("different basic types")
        || errors.contains("differs in levels of indirection")
        || errors.contains("overloaded function differs only by return type")
    {
        let mut quoted = Vec::new();
        if !existing_source.is_empty() {
            for sym in extract_redeclared_symbols(errors) {
                for decl in find_existing_declarations(existing_source, &sym) {
                    quoted.push(format!("`{decl}`"));
                }
            }
        }
        if !quoted.is_empty() {
            hints.push(format!(
                "- `C2371`/`C2040`/`C2556` redeclaration conflict: remove your duplicate declaration or match the existing declaration already in this unit: {}.",
                quoted.join(", ")
            ));
        } else if !errors.contains("C2556") {
            hints.push(
                "- `C2371`/`C2040` redeclaration conflict: this symbol is already declared in the class header or unit source with a different type. Reuse the existing declaration instead of redeclaring it.".to_string(),
            );
        }
    }
    if errors.contains("C3668") {
        hints.push(
            "- `C3668`: remove the `override` specifier (or match the exact virtual signature declared in the base class header).".to_string(),
        );
    }
    if errors.contains("C2338") {
        hints.push(
            "- `C2338`: a `static_assert(__builtin_offsetof(...))` failed — recompute the preceding `pad_...` array size so the field lands at the exact hex offset (remember 8-byte alignment for pointers/`double` and the 8-byte vptr at `+0x0` when the class has virtuals).".to_string(),
        );
    }
    if errors.contains("C2556") || errors.contains("C2511") {
        hints.push(
            "- `C2556`/`C2511`: your out-of-line definition signature in `// UNIT` does not match the declaration in the class header. Match the header signature exactly, or update the declaration in a `// HEADER` block.".to_string(),
        );
    }
    if errors.contains("C2084") || errors.contains("already has a body") {
        hints.push(
            "- Do NOT redefine functions that are already defined in the class source file. Your `// UNIT` block must define ONLY the target `FUN_...` function.".to_string(),
        );
    }
    if errors.contains("C2039") || errors.contains("is not a member of") {
        hints.push(
            "- A referenced field or member function is not declared in the class header. Either use the field name already declared at that offset in the header, or include a complete `// HEADER` block adding the field/method at its exact offset.".to_string(),
        );
    }
    if errors.contains("C2660") || errors.contains("C2664") {
        hints.push(
            "- Check the callee's declaration in the class header, source file, or `engine/engine.h` so argument types and counts match.".to_string(),
        );
    }
    if hints.is_empty() {
        String::new()
    } else {
        format!("\n\nHints to fix the build:\n{}", hints.join("\n"))
    }
}
