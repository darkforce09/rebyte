//! Removes a function block or definition from a unit's C++ source when reopening a row.

use super::reopen::Reopened;

/// Returns the section marker written above each function block in a unit's `.cpp` file.
pub(super) fn marker(address: u64) -> String {
    format!("// ---- {address:#x}")
}

/// Returns a unit's source without the function block at `address`, removing everything from its
/// marker line up to the next marker or end of file, or `None` when no such marker exists.
pub fn without_block(text: &str, address: u64) -> Option<String> {
    let wanted = marker(address);
    let mut kept: Vec<&str> = Vec::new();
    let mut found = false;
    let mut skipping = false;
    for line in text.lines() {
        if line.starts_with("// ---- 0x") {
            skipping = line.trim_end() == wanted;
            found |= skipping;
        }
        if !skipping {
            kept.push(line);
        }
    }
    found.then(|| kept.join("\n").trim_end().to_string() + "\n")
}

/// Returns `text` with comments, string and character literals, and preprocessor directives
/// blanked out byte for byte so remaining code bytes preserve their original offsets.
pub(super) fn code_only(text: &str) -> Vec<u8> {
    let mut code = text.as_bytes().to_vec();
    let blank = |code: &mut [u8], from: usize, to: usize| {
        for byte in &mut code[from..to] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    };
    let line_end = |code: &[u8], from: usize| {
        code[from..]
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(code.len(), |length| from + length)
    };
    let mut at = 0;
    let mut line_start = 0;
    while at < code.len() {
        let end = match (code[at], code.get(at + 1).copied()) {
            (b'\n', _) => {
                line_start = at + 1;
                at += 1;
                continue;
            }
            (b'/', Some(b'/')) => line_end(&code, at),
            (b'/', Some(b'*')) => text[at + 2..]
                .find("*/")
                .map_or(code.len(), |length| at + 2 + length + 2),
            (b'#', _) if code[line_start..at].iter().all(u8::is_ascii_whitespace) => {
                // A directive runs on over every line that ends in a backslash.
                let mut end = line_end(&code, at);
                while end < code.len() && text[..end].trim_end_matches('\r').ends_with('\\') {
                    end = line_end(&code, end + 1);
                }
                end
            }
            (quote @ (b'"' | b'\''), _)
                if quote == b'"' || at == 0 || !code[at - 1].is_ascii_alphanumeric() =>
            {
                let mut end = at + 1;
                while end < code.len() && code[end] != quote && code[end] != b'\n' {
                    end += if code[end] == b'\\' { 2 } else { 1 };
                }
                (end + 1).min(code.len())
            }
            _ => {
                at += 1;
                continue;
            }
        };
        blank(&mut code, at, end);
        at = end;
    }
    code
}

/// Checks whether `header` declares `name` before an opening brace, returning `Some(true)` for a
/// class member (`Class::name`) and `Some(false)` for a free function.
fn declares(header: &[u8], name: &[u8]) -> Option<bool> {
    let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    (0..header.len().saturating_sub(name.len() - 1)).find_map(|at| {
        let before = &header[..at];
        let member = before.ends_with(b"::");
        let alone = before
            .last()
            .is_none_or(|byte| !word(*byte) && *byte != b':');
        let named = header[at..].starts_with(name)
            && !before.contains(&b'=')
            && header[at + name.len()..]
                .iter()
                .find(|byte| !byte.is_ascii_whitespace())
                == Some(&b'(');
        (named && (alone || member)).then_some(member)
    })
}

/// Byte offsets locating one top-level function definition inside a marker block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Definition {
    /// Start offset right after the previous top-level item.
    start: usize,
    /// Offset of the body's opening brace.
    open: usize,
    /// Offset of the body's closing brace.
    close: usize,
    /// Whether the definition is qualified as a class member (`Class::name`).
    member: bool,
}

/// Finds the first top-level definition of `name` in `block`.
fn definition(block: &str, name: &str) -> Option<Definition> {
    let code = code_only(block);
    let (mut item, mut braces, mut parens) = (0usize, 0usize, 0usize);
    let mut found = None;
    for (at, byte) in code.iter().enumerate() {
        match byte {
            b'(' => parens += 1,
            b')' => parens = parens.saturating_sub(1),
            b'{' if parens == 0 => {
                if braces == 0
                    && let Some(member) = declares(&code[item..at], name.as_bytes())
                {
                    found = Some((item, at, member));
                }
                braces += 1;
            }
            b'}' if parens == 0 && braces > 0 => {
                braces -= 1;
                if braces == 0 {
                    if let Some((start, open, member)) = found {
                        return Some(Definition {
                            start,
                            open,
                            close: at,
                            member,
                        });
                    }
                    item = at + 1;
                }
            }
            b';' if braces == 0 && parens == 0 => item = at + 1,
            _ => {}
        }
    }
    None
}

/// Returns `text` with only the definition of `FUN_<address>` removed while keeping other
/// declarations in its block intact. Free functions stay declared as a prototype (`;`), while class
/// member definitions are removed whole. Returns `None` when no unique top-level definition exists.
pub fn without_definition(text: &str, address: u64) -> Option<(String, Reopened)> {
    let wanted = marker(address);
    let name = format!("FUN_{address:x}");
    let mut pieces: Vec<(bool, Vec<&str>)> = vec![(false, Vec::new())];
    for line in text.lines() {
        if line.starts_with("// ---- 0x") {
            pieces.push((line.trim_end() == wanted, Vec::new()));
        }
        if let Some((_, lines)) = pieces.last_mut() {
            lines.push(line);
        }
    }
    let mut left = None;
    let mut kept: Vec<String> = Vec::new();
    for (mine, lines) in pieces {
        if lines.is_empty() {
            continue;
        }
        let mut piece = lines.join("\n");
        if mine
            && left.is_none()
            && let Some(found) = definition(&piece, &name)
        {
            let rest = &piece[found.close + 1..];
            piece = if found.member {
                let marker_end = piece.find('\n').unwrap_or(piece.len());
                let start = found.start.max(marker_end);
                format!("{}{rest}", piece[..start].trim_end())
            } else {
                format!("{};{rest}", piece[..found.open].trim_end())
            };
            left = Some(if found.member {
                Reopened::Declarations
            } else {
                Reopened::Prototype
            });
        }
        if mine && definition(&piece, &name).is_some() {
            return None;
        }
        kept.push(piece);
    }
    left.map(|left| (kept.join("\n").trim_end().to_string() + "\n", left))
}
