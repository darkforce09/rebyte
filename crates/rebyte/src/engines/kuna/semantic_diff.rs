//! Line diff of two Kuna pseudo-C bodies of the same function (the game's and a compiled
//! object's) with Kuna's synthetic names normalised, cut into segments at shared call
//! landmarks so a large function compares one segment at a time.

use std::ops::Range;

use super::obj_diff::normalized_body_lines;

/// One body line: as Kuna printed it, and normalised for comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyLine {
    pub raw: String,
    pub norm: String,
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `(unsigned int *)`-style pointer casts: words and stars, ending in `*`.
fn is_pointer_cast(inner: &str) -> bool {
    let t = inner.trim();
    t.ends_with('*')
        && t.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && t.chars()
            .all(|c| is_ident(c) || c == ' ' || c == '*' || c == ':')
}

fn strip_pointer_casts(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('(') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find(')') {
            Some(close) if is_pointer_cast(&after[..close]) => rest = &after[close + 1..],
            _ => {
                out.push('(');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `(x)` → `x` where the parentheses group a single word (not a call's argument list).
fn collapse_word_parens(line: &str) -> String {
    let mut text = line.to_string();
    loop {
        let chars: Vec<char> = text.chars().collect();
        let mut changed = false;
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '('
                && (i == 0 || !(is_ident(chars[i - 1]) || matches!(chars[i - 1], ')' | ']')))
            {
                let mut j = i + 1;
                while j < chars.len() && is_ident(chars[j]) {
                    j += 1;
                }
                if j > i + 1 && j < chars.len() && chars[j] == ')' {
                    out.extend(&chars[i + 1..j]);
                    i = j + 1;
                    changed = true;
                    continue;
                }
            }
            out.push(chars[i]);
            i += 1;
        }
        text = out;
        if !changed {
            return text;
        }
    }
}

fn is_hex(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// Normalises one identifier or number token (qualified names arrive whole: `A::FUN_14…`).
fn normalize_token(token: &str) -> String {
    let last = token.rsplit("::").next().unwrap_or(token);
    for prefix in ["FUN_", "sub_"] {
        if let Some(hex) = last.strip_prefix(prefix)
            && hex.len() == 9
            && is_hex(hex)
        {
            return format!("FN_{hex}");
        }
    }
    if token == "this" || token == "a0" {
        return "A0".to_string();
    }
    if let Some(digits) = token.strip_prefix('v')
        && !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
    {
        return "V".to_string();
    }
    if let Some(hex) = ["label_", "lab_", "LAB_"]
        .iter()
        .find_map(|prefix| token.strip_prefix(prefix))
        && is_hex(hex)
    {
        return "LBL".to_string();
    }
    // Data addresses are image addresses on the game side and object offsets on the compiled
    // side, so they never line up: compare data references by position only.
    if let Some(hex) = last
        .strip_prefix("dat_")
        .or_else(|| last.strip_prefix("DAT_"))
        && is_hex(hex)
    {
        return "DAT".to_string();
    }
    if let Some(hex) = token.strip_prefix("0x")
        && hex.len() == 9
        && hex.starts_with("14")
        && is_hex(hex)
    {
        return "SYM".to_string();
    }
    token.to_string()
}

/// Normalises Kuna's synthetic names in one line: function names to `FN_<address>`, the
/// object parameter to `A0`, locals to `V`, labels to `LBL`, image addresses to `SYM`, and
/// drops pointer casts and parentheses around single words.
pub fn normalize_line(line: &str) -> String {
    let text = collapse_word_parens(&strip_pointer_casts(line));
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if is_ident(chars[i]) {
            let start = i;
            loop {
                while i < chars.len() && is_ident(chars[i]) {
                    i += 1;
                }
                if i + 2 < chars.len()
                    && chars[i] == ':'
                    && chars[i + 1] == ':'
                    && is_ident(chars[i + 2])
                {
                    i += 2;
                    continue;
                }
                break;
            }
            let token: String = chars[start..i].iter().collect();
            out.push_str(&normalize_token(&token));
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// `type v12;` lines of Kuna's local declaration block.
fn is_local_declaration(line: &str) -> bool {
    let Some(head) = line.strip_suffix(';') else {
        return false;
    };
    let Some(name) = head.rsplit([' ', '*']).next() else {
        return false;
    };
    !head.contains(['=', '(', '['])
        && name.len() > 1
        && name.starts_with('v')
        && name[1..].chars().all(|c| c.is_ascii_digit())
}

/// The function body lines after Kuna's preamble and local declarations.
pub fn body_lines(code: &str) -> Vec<BodyLine> {
    normalized_body_lines(code)
        .into_iter()
        .filter(|line| !is_local_declaration(line.trim()))
        .map(|raw| BodyLine {
            norm: normalize_line(raw.trim()),
            raw,
        })
        .collect()
}

/// Line index of each landmark call (`FUN_<address>`), searched forward from the previous
/// landmark found; `None` when the side never calls it there.
fn landmark_positions(lines: &[BodyLine], landmarks: &[u64]) -> Vec<Option<usize>> {
    let mut pos = 0usize;
    landmarks
        .iter()
        .map(|address| {
            let needle = format!("FN_{address:x}");
            let found = (pos..lines.len()).find(|&i| lines[i].norm.contains(&needle))?;
            pos = found;
            Some(found)
        })
        .collect()
}

/// Segments both bodies at the landmarks found on both sides, in order. Returns the kept
/// landmark indices and each side's segments (one more segment than kept landmarks).
pub fn cut_at_landmarks(
    orig: &[BodyLine],
    recomp: &[BodyLine],
    landmarks: &[u64],
) -> (Vec<usize>, Vec<Range<usize>>, Vec<Range<usize>>) {
    let (o, r) = (
        landmark_positions(orig, landmarks),
        landmark_positions(recomp, landmarks),
    );
    let (mut kept, mut o_cuts, mut r_cuts) = (Vec::new(), vec![0usize], vec![0usize]);
    for k in 0..landmarks.len() {
        if let (Some(a), Some(b)) = (o[k], r[k])
            && a > *o_cuts.last().unwrap_or(&0)
            && b > *r_cuts.last().unwrap_or(&0)
        {
            kept.push(k);
            o_cuts.push(a);
            r_cuts.push(b);
        }
    }
    o_cuts.push(orig.len());
    r_cuts.push(recomp.len());
    let ranges = |cuts: Vec<usize>| -> Vec<Range<usize>> {
        cuts.windows(2).map(|w| w[0]..w[1].max(w[0])).collect()
    };
    (kept, ranges(o_cuts), ranges(r_cuts))
}

/// The diff of two line sequences.
#[derive(Debug, Clone, PartialEq)]
pub struct LineDiff {
    pub matched: usize,
    /// `2 · matched / (orig + recomp)`, in percent.
    pub similarity_pct: f64,
    /// Changed lines with `-`/`+`, `context` unchanged lines around them, `...` between hunks.
    pub lines: Vec<String>,
}

/// LCS line diff on normalised text, printing Kuna's original lines.
pub fn diff_lines(orig: &[BodyLine], recomp: &[BodyLine], context: usize) -> LineDiff {
    let (n, m) = (orig.len(), recomp.len());
    let stride = m + 1;
    let mut dp = vec![0u32; (n + 1) * stride];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i * stride + j] = if orig[i].norm == recomp[j].norm {
                dp[(i + 1) * stride + j + 1] + 1
            } else {
                dp[(i + 1) * stride + j].max(dp[i * stride + j + 1])
            };
        }
    }
    // (tag, text): ' ' same, '-' orig only, '+' recomp only.
    let mut ops: Vec<(char, &str)> = Vec::with_capacity(n.max(m));
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && orig[i].norm == recomp[j].norm {
            ops.push((' ', &orig[i].raw));
            i += 1;
            j += 1;
        } else if j < m && (i == n || dp[i * stride + j + 1] >= dp[(i + 1) * stride + j]) {
            ops.push(('+', &recomp[j].raw));
            j += 1;
        } else {
            ops.push(('-', &orig[i].raw));
            i += 1;
        }
    }
    let matched = dp[0] as usize;
    let total = n + m;
    let similarity_pct = if total == 0 {
        100.0
    } else {
        200.0 * matched as f64 / total as f64
    };
    let changed: Vec<usize> = (0..ops.len()).filter(|&k| ops[k].0 != ' ').collect();
    let mut lines = Vec::new();
    let mut shown_to = 0usize;
    for &k in &changed {
        let from = k.saturating_sub(context).max(shown_to);
        if from > shown_to && !lines.is_empty() {
            lines.push("...".to_string());
        }
        let to = (k + context + 1).min(ops.len());
        for (tag, text) in &ops[from.max(shown_to)..to] {
            lines.push(format!("{tag} {}", text.trim_end()));
        }
        shown_to = shown_to.max(to);
    }
    LineDiff {
        matched,
        similarity_pct,
        lines,
    }
}
