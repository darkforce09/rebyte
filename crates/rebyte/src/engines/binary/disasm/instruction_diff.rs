//! Normalised x86-64 instruction diff between orig and recomp functions.

use super::engine::{branch_target, with_engine};

/// Instructions with layout-dependent numbers removed: jumps as offsets in the function, other
/// targets hidden.
fn normalised(code: &[u8]) -> Result<Vec<String>, crate::Error> {
    with_engine(|engine| {
        let mut lines = Vec::new();
        for instruction in engine.disasm_all(code, 0)?.iter() {
            let mut text = format!(
                "{} {}",
                instruction.mnemonic().unwrap_or(""),
                instruction.op_str().unwrap_or("")
            );
            while text.ends_with(' ') {
                text.pop();
            }
            if let Some(target) = branch_target(engine, instruction) {
                text = format!(
                    "{} {}",
                    instruction.mnemonic().unwrap_or(""),
                    if 0 <= target && target < code.len() as i64 {
                        format!("+{target:#x}")
                    } else {
                        "<outside>".to_string()
                    }
                );
            } else if let Some(open) = text.find("[rip") {
                let close = text[open..]
                    .find(']')
                    .map(|at| open + at)
                    .unwrap_or(text.len() - 1);
                text = format!("{}[rip + …]{}", &text[..open], &text[close + 1..]);
            }
            lines.push(text);
        }
        Ok(lines)
    })
}

/// Unified diff of two functions' instructions: `-` the original line, `+` recomp.
pub fn diff(orig_code: &[u8], recomp_code: &[u8]) -> Result<Vec<String>, crate::Error> {
    diff_lines(&normalised(orig_code)?, &normalised(recomp_code)?)
}

fn diff_lines(orig: &[String], recomp: &[String]) -> Result<Vec<String>, crate::Error> {
    // Longest common subsequence, then unified hunks with three lines of context.
    let (n, m) = (orig.len(), recomp.len());
    let stride = m + 1;
    let mut table = vec![0u32; (n + 1) * stride];
    for i in (0..n).rev() {
        let row = i * stride;
        let next = (i + 1) * stride;
        for j in (0..m).rev() {
            table[row + j] = if orig[i] == recomp[j] {
                table[next + j + 1] + 1
            } else {
                table[next + j].max(table[row + j + 1])
            };
        }
    }
    let mut edits = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if orig[i] == recomp[j] {
            edits.push((true, i, j));
            i += 1;
            j += 1;
        } else if table[(i + 1) * stride + j] >= table[i * stride + j + 1] {
            edits.push((false, i, usize::MAX));
            i += 1;
        } else {
            edits.push((false, usize::MAX, j));
            j += 1;
        }
    }
    while i < n {
        edits.push((false, i, usize::MAX));
        i += 1;
    }
    while j < m {
        edits.push((false, usize::MAX, j));
        j += 1;
    }
    let changed: Vec<usize> = edits
        .iter()
        .enumerate()
        .filter(|(_, (same, _, _))| !same)
        .map(|(at, _)| at)
        .collect();
    if changed.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = vec!["--- game".to_string(), "+++ ours".to_string()];
    let mut hunks: Vec<(usize, usize)> = Vec::new();
    for at in changed {
        let from = at.saturating_sub(3);
        let until = (at + 4).min(edits.len());
        if let Some(last) = hunks.last_mut()
            && from <= last.1
        {
            last.1 = last.1.max(until);
        } else {
            hunks.push((from, until));
        }
    }
    for (from, until) in hunks {
        let (mut gi, mut oi) = (0, 0);
        for (same, a, b) in &edits[..from] {
            if *same || *a != usize::MAX {
                gi += 1;
            }
            if *same || *b != usize::MAX {
                oi += 1;
            }
        }
        let (start_gi, start_oi) = (gi, oi);
        let mut body = Vec::new();
        for (same, a, b) in &edits[from..until] {
            if *same {
                body.push(format!(" {}", orig[*a]));
                gi += 1;
                oi += 1;
            } else if *a != usize::MAX {
                body.push(format!("-{}", orig[*a]));
                gi += 1;
            } else {
                body.push(format!("+{}", recomp[*b]));
                oi += 1;
            }
        }
        out.push(format!(
            "@@ -{} +{} @@",
            unified_range(start_gi, gi - start_gi),
            unified_range(start_oi, oi - start_oi)
        ));
        out.extend(body);
    }
    Ok(out)
}

fn unified_range(start: usize, len: usize) -> String {
    if len == 1 {
        (start + 1).to_string()
    } else if len == 0 {
        start.to_string()
    } else {
        format!("{},{}", start + 1, len)
    }
}
