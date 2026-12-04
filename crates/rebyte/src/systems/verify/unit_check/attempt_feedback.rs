//! Formats failure feedback for build errors, missing exported symbols, and emulation divergences.

use super::super::check_types::FunctionCheck;
use crate::engines::binary::object_file::{self, ObjectFile};
use crate::engines::msvc::error_hints::compiler_error_hints_with_source;

/// Formats actionable symbol diagnostics when a unit compiles cleanly (`no-function`)
/// without exporting `FUN_<expected_addr>`.
fn no_function_feedback(
    coff: Option<&ObjectFile>,
    expected_addr: u64,
    existing_source: &str,
) -> String {
    let base = "It builds but defines no function with the required name. Define it out of line (not inline, not static).";
    let Some(coff) = coff else {
        return base.to_string();
    };
    if expected_addr == 0 {
        return base.to_string();
    }
    let wanted = format!("fun_{expected_addr:x}");
    for (sym_idx, _) in coff.all_functions() {
        if let Some(sym) = coff.symbols.get(sym_idx).and_then(|s| s.as_ref())
            && sym.storage != 2
            && sym.name.to_ascii_lowercase().contains(&wanted)
        {
            return format!(
                "{base} The compiled object defined `{}` with internal (`static` or anonymous-namespace) linkage — remove `static` and any anonymous namespace so it has external linkage.",
                sym.name
            );
        }
    }
    let raw_names: Vec<String> = coff
        .functions()
        .into_iter()
        .filter_map(|(sym_idx, _)| {
            coff.symbols
                .get(sym_idx)
                .and_then(|s| s.as_ref())
                .map(|s| s.name.clone())
        })
        .collect();
    let undecorated_map = crate::engines::msvc::demangle(&raw_names).unwrap_or_default();
    let mut new_syms = Vec::new();
    let mut all_syms = Vec::new();
    for raw in raw_names {
        let pretty = undecorated_map
            .get(&raw)
            .filter(|u| !u.is_empty())
            .cloned()
            .unwrap_or_else(|| raw.clone());
        all_syms.push(pretty.clone());
        let is_old = existing_source.contains(&raw)
            || object_file::address_of_name(&raw)
                .is_some_and(|a| existing_source.contains(&format!("// ---- {a:#x}")));
        if !is_old {
            new_syms.push(pretty);
        }
    }
    let shown: Vec<String> = if !new_syms.is_empty() {
        new_syms.into_iter().take(6).collect()
    } else {
        all_syms.into_iter().take(6).collect()
    };
    if shown.is_empty() {
        format!(
            "{base} Expected a symbol containing `FUN_{expected_addr:x}`, but the compiled object exported 0 functions (it was likely `inline` inside the class body, `static`, or an uninstantiated template)."
        )
    } else {
        format!(
            "{base} Expected a symbol containing `FUN_{expected_addr:x}`, but the compiled object exported: `{}`.",
            shown.join("`, `")
        )
    }
}

/// Returns targeted codegen hints when an emulator `differs` verdict matches
/// a known recurring MSVC x64 codegen pitfall.
pub fn divergence_hints(result: &FunctionCheck) -> String {
    let Some(report) = result.report.as_ref() else {
        return String::new();
    };
    let mut text = report.detail.join("\n");
    if let Some(div) = report.divergence.as_ref() {
        text.push('\n');
        text.push_str(&div.first_difference);
        for c in &div.recomp_calls {
            text.push('\n');
            text.push_str(c);
        }
        for w in &div.write_diffs {
            text.push('\n');
            text.push_str(w);
        }
    }
    let mut hints: Vec<&'static str> = Vec::new();
    let has_extra_recomp_call = report.detail.iter().any(|line| {
        let Some(rest) = line.strip_prefix("makes ") else {
            return false;
        };
        let Some((ours_str, after)) = rest.split_once(" calls, the game ") else {
            return false;
        };
        let game_str = after
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap_or("");
        match (ours_str.parse::<usize>(), game_str.parse::<usize>()) {
            (Ok(ours), Ok(game)) => ours > game,
            _ => false,
        }
    });
    let has_sqrtss_in_diff = result.diff.iter().any(|line| line.contains("sqrtss"));
    if text.contains("sqrtf") || (has_extra_recomp_call && has_sqrtss_in_diff) {
        hints.push(
            "- Extra call to CRT `sqrtf` (NaN/negative fallback): replace `sqrtf(x)` with `sqrtSS(x)` from `engine/engine.h` so MSVC emits raw inline `sqrtss` with no CRT branch.",
        );
    }
    let has_large_mem_diff = report.detail.iter().any(|line| {
        line.split_whitespace()
            .next()
            .and_then(|tok| tok.parse::<usize>().ok())
            .is_some_and(|n| n >= 64 && line.contains("bytes of memory end different"))
    });
    let has_hang_mismatch = (text.contains("ends hang") && text.contains("ours ok"))
        || (text.contains("ends ok") && text.contains("ours hang"));
    if text.contains("INSN_INVALID at 0x150") || has_hang_mismatch || has_large_mem_diff {
        hints.push(
            "- Loop-index / stride wraparound check: if the game computes array indices with 32-bit `imul`/`add`, use `unsigned int` (not signed `int`) for the index arithmetic so MSVC `/O2` does not promote the induction variable to 64-bit, and match the game's exact signed vs unsigned loop exit test (`<` vs `!=`).",
        );
    }
    let has_inf_or_nan = text.contains("inff")
        || text.contains("nanf")
        || text.contains("0x7f800000")
        || text.contains("0xff800000")
        || text.contains("0x7fc00000");
    let has_small_float_write_diff = report.detail.iter().any(|line| {
        line.split_whitespace()
            .next()
            .and_then(|tok| tok.parse::<usize>().ok())
            .is_some_and(|n| (1..=4).contains(&n) && line.contains("bytes of memory end different"))
    }) && report
        .divergence
        .as_ref()
        .is_some_and(|div| div.memory_reads.iter().any(|r| r.ends_with("f)")));
    if has_inf_or_nan || has_small_float_write_diff {
        hints.push(
            "- Floating-point / NaN precision check: match the game's exact float operation order (`1.0f / len` then multiply vs dividing each component by `len`, `fmaxSS`/`fminSS`/`sqrtSS`) and NaN comparison polarity (`!(a >= b)` vs `a < b`).",
        );
    }
    if hints.is_empty() {
        String::new()
    } else {
        format!(
            "\n\nCodegen hints for this divergence:\n{}",
            hints.join("\n")
        )
    }
}

/// Maximum instruction-diff lines included in retry feedback, centered on the first mismatch hunk.
const MAX_FEEDBACK_DIFF_LINES: usize = 44;

/// Leading matching context lines kept immediately before the first mismatching (`-`/`+`) line.
const DIFF_LEAD_CONTEXT: usize = 4;

fn is_semantic_diff_line(line: &str) -> bool {
    line.starts_with('-')
        || line.starts_with('+')
        || line.starts_with("o ")
        || line.starts_with("i ")
        || line.starts_with("< ")
        || line.starts_with("> ")
        || line.starts_with("s ")
}

fn compact_diff_lines(diff: &[String], max_lines: usize) -> String {
    if diff.len() <= max_lines {
        return diff.join("\n");
    }
    let header_len = if diff.len() >= 2
        && diff[0].starts_with("Diff summary:")
        && diff[1].starts_with("GAME (orig)")
    {
        2
    } else {
        0
    };
    let body = &diff[header_len..];
    let body_budget = max_lines.saturating_sub(header_len).max(1);
    let first_change = body
        .iter()
        .position(|line| is_semantic_diff_line(line))
        .unwrap_or(0);
    let start = first_change.saturating_sub(DIFF_LEAD_CONTEXT);
    let end = (start + body_budget).min(body.len());
    let mut parts = Vec::with_capacity(max_lines + 2);
    parts.extend(diff[..header_len].iter().cloned());
    if start > 0 {
        parts.push(format!("... ({start} earlier matching lines omitted)"));
    }
    parts.extend(body[start..end].iter().cloned());
    if end < body.len() {
        parts.push(format!(
            "... ({} more diff lines omitted)",
            body.len() - end
        ));
    }
    parts.join("\n")
}

/// Formats feedback for the next attempt after a failure: build errors with hints,
/// missing-symbol diagnostics, or the emulator divergence report and instruction diff.
pub fn feedback_for(result: &FunctionCheck, size: u64) -> String {
    feedback_for_with_context(result, size, "", None, 0)
}

/// Like [`feedback_for`], enriched with `existing_source` (for `C2371`/`C2040`/`C2556`
/// redeclaration quoting) and the compiled [`ObjectFile`] (for `no-function` symbol inspection).
pub fn feedback_for_with_context(
    result: &FunctionCheck,
    size: u64,
    existing_source: &str,
    coff: Option<&ObjectFile>,
    expected_addr: u64,
) -> String {
    feedback_for_with_options(result, size, existing_source, coff, expected_addr, true)
}

/// Like [`feedback_for_with_context`], additionally toggling region-checkpoint / hang-loop lines.
pub fn feedback_for_with_options(
    result: &FunctionCheck,
    size: u64,
    existing_source: &str,
    coff: Option<&ObjectFile>,
    expected_addr: u64,
    include_checkpoints: bool,
) -> String {
    if result.verdict == "no-build" {
        let err_text = result.text.as_deref().unwrap_or("");
        let hints = compiler_error_hints_with_source(err_text, existing_source);
        return format!("It does not build:\n\n```\n{err_text}\n```{hints}");
    }
    if result.verdict == "no-function" {
        return no_function_feedback(coff, expected_addr, existing_source);
    }
    let seed = result
        .report
        .as_ref()
        .map(|report| report.seed.to_string())
        .unwrap_or_default();
    let runs = result
        .report
        .as_ref()
        .map(|report| report.runs.to_string())
        .unwrap_or_default();
    let detail = result
        .report
        .as_ref()
        .map(|report| report.detail.clone())
        .unwrap_or_default();
    let divergence_block = result
        .report
        .as_ref()
        .and_then(|report| report.divergence.as_ref())
        .map(|div| {
            format!(
                "\n\n{}",
                crate::systems::verify::emulation_check::format_divergence_with_options(
                    div,
                    include_checkpoints
                )
            )
        })
        .unwrap_or_default();
    let reactive_hints = divergence_hints(result);
    let bytes = result
        .bytes
        .map(|bytes| bytes.to_string())
        .unwrap_or_else(|| "None".to_string());
    let shown = compact_diff_lines(&result.diff, MAX_FEEDBACK_DIFF_LINES);
    format!(
        "Not accepted: it behaves differently from the game's function. In emulator run {seed} \
         (after {runs} agreeing runs):\n\n- {}{divergence_block}{reactive_hints}\n\nYour function is {bytes} bytes, the game's {size}. \
         Instruction diff for orientation:\n\n```\n{shown}\n```",
        detail.join("\n- ")
    )
}
