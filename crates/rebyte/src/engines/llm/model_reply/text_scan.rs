//! Character-level C++ identifier, comment/string masking, and word-boundary scanning helpers.

pub(super) fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

pub(super) fn boundary_after(bytes: &[u8], at: usize) -> bool {
    bytes.get(at).is_none_or(|b| !is_word(*b))
}

pub(super) fn boundary_before(bytes: &[u8], at: usize) -> bool {
    at == 0 || bytes.get(at - 1).is_none_or(|b| !is_word(*b))
}

pub(super) fn skip_spaces(bytes: &[u8], mut at: usize) -> usize {
    while at < bytes.len() && bytes[at].is_ascii_whitespace() {
        at += 1;
    }
    at
}

/// Replaces C++ `// ...`, `/* ... */`, `"..."`, and `'...'` spans with ASCII spaces while
/// preserving exact byte length and `\r`/`\n` line boundaries.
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
        } else if bytes[i] == b'"' {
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
                if b == b'"' {
                    break;
                }
            }
        } else if bytes[i] == b'\'' && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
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
                if b == b'\'' {
                    break;
                }
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Returns true when `needle` appears in `haystack` bounded on both sides by non-word characters.
pub(crate) fn contains_whole_word(haystack: &str, needle: &str) -> bool {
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
