//! Classified `asm-differ`-style side-by-side x86-64 instruction diff.
//!
//! Classifies each differing instruction pair so LLM retry prompts distinguish harmless
//! register allocation noise (`r`) from real semantic bugs (`o` offset, `i` immediate,
//! `s` symbol/branch target, `<` missing orig insn, `>` extra recomp insn) and collapses
//! long matching runs.

use super::engine::{branch_target, with_engine};

#[derive(Debug, Clone)]
struct DiffInsn {
    mnemonic: String,
    ops: String,
    rendered: String,
}

fn decode_norm(code: &[u8]) -> Result<Vec<DiffInsn>, crate::Error> {
    with_engine(|engine| {
        let mut out = Vec::new();
        for insn in engine.disasm_all(code, 0)?.iter() {
            let mnemonic = insn.mnemonic().unwrap_or("").to_string();
            let mut ops = insn.op_str().unwrap_or("").trim().to_string();
            if let Some(target) = branch_target(engine, insn) {
                ops = if 0 <= target && target < code.len() as i64 {
                    format!("+{target:#x}")
                } else {
                    "<outside>".to_string()
                };
            } else if let Some(open) = ops.find("[rip") {
                let close = ops[open..]
                    .find(']')
                    .map(|at| open + at)
                    .unwrap_or(ops.len() - 1);
                ops = format!("{}[rip + …]{}", &ops[..open], &ops[close + 1..]);
            }
            let rendered = if ops.is_empty() {
                mnemonic.clone()
            } else {
                format!("{mnemonic} {ops}")
            };
            out.push(DiffInsn {
                mnemonic,
                ops,
                rendered,
            });
        }
        Ok(out)
    })
}

/// Classifies a same-mnemonic operand difference into:
/// - `'s'`: symbol / branch target difference
/// - `'o'`: memory displacement / struct field offset difference
/// - `'i'`: immediate constant difference
/// - `'r'`: register-only allocation difference
fn classify_operand_diff(orig_ops: &str, recomp_ops: &str) -> char {
    if orig_ops.contains("<outside>")
        || recomp_ops.contains("<outside>")
        || orig_ops.starts_with('+')
        || recomp_ops.starts_with('+')
        || orig_ops.contains("[rip")
        || recomp_ops.contains("[rip")
    {
        return 's';
    }
    let o_has_mem = orig_ops.contains('[');
    let r_has_mem = recomp_ops.contains('[');
    if o_has_mem || r_has_mem {
        let o_disps = extract_bracket_numbers(orig_ops);
        let r_disps = extract_bracket_numbers(recomp_ops);
        if o_disps != r_disps {
            return 'o';
        }
    }
    let o_imms = extract_standalone_numbers(orig_ops);
    let r_imms = extract_standalone_numbers(recomp_ops);
    if o_imms != r_imms {
        return 'i';
    }
    'r'
}

fn extract_bracket_numbers(ops: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = ops;
    while let Some(open) = rest.find('[') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find(']') else {
            break;
        };
        let inside = &rest[..close];
        out.extend(extract_standalone_numbers(inside));
        rest = &rest[close + 1..];
    }
    out
}

fn extract_standalone_numbers(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let prev_ident = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if !prev_ident && bytes[i].is_ascii_digit() {
            let start = i;
            if bytes[i] == b'0' && i + 1 < bytes.len() && matches!(bytes[i + 1], b'x' | b'X') {
                i += 2;
                while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                    i += 1;
                }
            } else {
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            out.push(text[start..i].to_ascii_lowercase());
        } else {
            i += 1;
        }
    }
    out
}

/// Instruction-level similarity metrics produced alongside [`classified_diff_with_metrics`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiffMetrics {
    /// Weighted instruction similarity in `0.0..=100.0` (`=` 1.0, `r` 0.75, `o`/`i`/`s` 0.25).
    pub match_pct: f32,
    pub orig_insns: usize,
    pub recomp_insns: usize,
    pub matched: usize,
    pub reg_only: usize,
    pub offset_imm: usize,
    pub target: usize,
    pub missing: usize,
    pub extra: usize,
}

/// Output of [`classified_diff_with_metrics`]: quantitative metrics plus rendered diff lines.
#[derive(Debug, Clone)]
pub struct ClassifiedDiff {
    pub metrics: DiffMetrics,
    pub lines: Vec<String>,
}

/// Produces a classified side-by-side instruction diff (`=` match, `r` reg-only, `o` offset,
/// `i` immediate, `s` symbol/target, `<` missing orig, `>` extra ours) with collapsed matching
/// runs and a 1-line diagnostic summary header.
pub fn classified_diff(orig_code: &[u8], recomp_code: &[u8]) -> Result<Vec<String>, crate::Error> {
    Ok(classified_diff_with_metrics(orig_code, recomp_code)?.lines)
}

/// Like [`classified_diff`], also returning structured [`DiffMetrics`] including `match_pct`.
pub fn classified_diff_with_metrics(
    orig_code: &[u8],
    recomp_code: &[u8],
) -> Result<ClassifiedDiff, crate::Error> {
    let orig = decode_norm(orig_code)?;
    let recomp = decode_norm(recomp_code)?;
    let (n, m) = (orig.len(), recomp.len());
    // Align by mnemonic (weight 3 for exact match, 1 for same-mnemonic match) so `r`/`o`/`i`
    // differences pair side-by-side cleanly instead of shattering into unrelated `-`/`+` blocks.
    let stride = m + 1;
    let mut dp = vec![0u32; (n + 1) * stride];
    for i in (0..n).rev() {
        let row = i * stride;
        let next = (i + 1) * stride;
        for j in (0..m).rev() {
            let diag = if orig[i].rendered == recomp[j].rendered {
                dp[next + j + 1] + 3
            } else if orig[i].mnemonic == recomp[j].mnemonic {
                dp[next + j + 1] + 1
            } else {
                0
            };
            dp[row + j] = diag.max(dp[next + j]).max(dp[row + j + 1]);
        }
    }

    let mut rows: Vec<(char, Option<&str>, Option<&str>)> = Vec::with_capacity(n.max(m) + 4);
    let (mut i, mut j) = (0usize, 0usize);
    let (mut eq_cnt, mut r_cnt, mut oi_cnt, mut s_cnt, mut miss_cnt, mut extra_cnt) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    while i < n && j < m {
        let cur = dp[i * stride + j];
        if orig[i].rendered == recomp[j].rendered && cur == dp[(i + 1) * stride + j + 1] + 3 {
            rows.push(('=', Some(&orig[i].rendered), Some(&recomp[j].rendered)));
            eq_cnt += 1;
            i += 1;
            j += 1;
        } else if orig[i].mnemonic == recomp[j].mnemonic && cur == dp[(i + 1) * stride + j + 1] + 1
        {
            let tag = classify_operand_diff(&orig[i].ops, &recomp[j].ops);
            match tag {
                'r' => r_cnt += 1,
                'o' | 'i' => oi_cnt += 1,
                _ => s_cnt += 1,
            }
            rows.push((tag, Some(&orig[i].rendered), Some(&recomp[j].rendered)));
            i += 1;
            j += 1;
        } else if dp[(i + 1) * stride + j] >= dp[i * stride + j + 1] {
            rows.push(('<', Some(&orig[i].rendered), None));
            miss_cnt += 1;
            i += 1;
        } else {
            rows.push(('>', None, Some(&recomp[j].rendered)));
            extra_cnt += 1;
            j += 1;
        }
    }
    while i < n {
        rows.push(('<', Some(&orig[i].rendered), None));
        miss_cnt += 1;
        i += 1;
    }
    while j < m {
        rows.push(('>', None, Some(&recomp[j].rendered)));
        extra_cnt += 1;
        j += 1;
    }

    let denom = n.max(m);
    let match_pct = if denom == 0 {
        100.0
    } else {
        let weighted = eq_cnt as f32 + 0.75 * r_cnt as f32 + 0.25 * (oi_cnt + s_cnt) as f32;
        ((weighted / denom as f32) * 100.0).clamp(0.0, 100.0)
    };
    let metrics = DiffMetrics {
        match_pct,
        orig_insns: n,
        recomp_insns: m,
        matched: eq_cnt,
        reg_only: r_cnt,
        offset_imm: oi_cnt,
        target: s_cnt,
        missing: miss_cnt,
        extra: extra_cnt,
    };

    if r_cnt == 0 && oi_cnt == 0 && s_cnt == 0 && miss_cnt == 0 && extra_cnt == 0 {
        return Ok(ClassifiedDiff {
            metrics,
            lines: Vec::new(),
        });
    }

    let mut out = Vec::new();
    out.push(format!(
        "Diff summary: {match_pct:.1}% match — {eq_cnt} match (=), {oi_cnt} offset/imm (o/i), {s_cnt} target (s), {r_cnt} reg-only (r), {miss_cnt} missing (<), {extra_cnt} extra (>)"
    ));
    out.push(format!("{:<42} | {}", "GAME (orig)", "OURS (recomp)"));

    // Collapse runs of > 4 matching instructions down to 1 context line on each side.
    let mut k = 0;
    while k < rows.len() {
        if rows[k].0 == '=' {
            let start = k;
            while k < rows.len() && rows[k].0 == '=' {
                k += 1;
            }
            let run_len = k - start;
            if run_len <= 4 {
                for row in &rows[start..k] {
                    out.push(format_pair(row.0, row.1, row.2));
                }
            } else {
                out.push(format_pair(rows[start].0, rows[start].1, rows[start].2));
                out.push(format!("  ... ({} matching instructions) ...", run_len - 2));
                out.push(format_pair(rows[k - 1].0, rows[k - 1].1, rows[k - 1].2));
            }
        } else {
            out.push(format_pair(rows[k].0, rows[k].1, rows[k].2));
            k += 1;
        }
    }
    Ok(ClassifiedDiff {
        metrics,
        lines: out,
    })
}

fn format_pair(tag: char, orig: Option<&str>, recomp: Option<&str>) -> String {
    let left = orig.unwrap_or("");
    let right = recomp.unwrap_or("");
    format!("{tag} {left:<40} | {right}")
}
