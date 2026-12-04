//! Symptom-based relevance ranking and bounded Markdown prompt formatting for mined MSVC 14.43
//! compiler insights.

use rebyte_storage::CompilerInsightRecord;

use super::miner::contains_any;

/// Default maximum number of insights injected below `# Task` when `compiler_insights` is enabled.
pub const DEFAULT_PROMPT_INSIGHTS_LIMIT: usize = 3;

/// Default character budget for the injected `## MSVC 14.43 Mined Compiler Insights` prompt section.
pub const DEFAULT_PROMPT_INSIGHTS_MAX_CHARS: usize = 1_200;

/// Selects up to `max_items` cached compiler insights ranked by symptom match against the target
/// function's disassembly `listing` and `pseudo_c`, breaking ties by support and confidence.
pub fn select_relevant_insights(
    insights: &[CompilerInsightRecord],
    listing: &str,
    pseudo_c: &str,
    max_items: usize,
) -> Vec<CompilerInsightRecord> {
    if insights.is_empty() || max_items == 0 {
        return Vec::new();
    }
    let asm = listing.to_ascii_lowercase();
    let code = pseudo_c.to_ascii_lowercase();
    let mut scored: Vec<(u32, &CompilerInsightRecord)> = insights
        .iter()
        .map(|rec| {
            let bonus = match rec.pattern_key.as_str() {
                "float_fp_fast_order" => u32::from(contains_any(
                    &asm,
                    &[
                        "xmm", "ss ", "sd ", "ucomiss", "comiss", "mulss", "addss", "sqrtss",
                    ],
                )),
                "interlocked_atomic_order" => {
                    u32::from(asm.contains("lock ") || code.contains("interlocked"))
                }
                "signed_vs_unsigned_cmp" => u32::from(contains_any(
                    &asm,
                    &[
                        " jl ", " jge ", " jb ", " jae ", " jg ", " jle ", " sar ", " shr ",
                        "movsxd",
                    ],
                )),
                "switch_vs_if_chain" => {
                    u32::from(code.contains("switch") || asm.matches("jmp ").count() >= 2)
                }
                "struct_field_offset" => u32::from(asm.contains("+0x") || asm.contains(" + 0x")),
                "pointer_aliasing_hoist" => {
                    u32::from((code.contains("while") || code.contains("for")) && asm.contains("["))
                }
                "calling_conv_arity" | "noinline_tail_call" => u32::from(asm.contains("call ")),
                _ => 0,
            };
            (bonus, rec)
        })
        .collect();

    scored.sort_by(|(b1, r1), (b2, r2)| {
        b2.cmp(b1)
            .then_with(|| r2.support_count.cmp(&r1.support_count))
            .then_with(|| r2.confidence.total_cmp(&r1.confidence))
            .then_with(|| r1.pattern_key.cmp(&r2.pattern_key))
    });

    scored
        .into_iter()
        .take(max_items)
        .map(|(_, rec)| rec.clone())
        .collect()
}

/// Renders mined compiler insights into a concise Markdown prompt block strictly bounded to at
/// most `max_chars` bytes (never splitting a UTF-8 code point).
pub fn format_insights_for_prompt(insights: &[CompilerInsightRecord], max_chars: usize) -> String {
    if insights.is_empty() || max_chars == 0 {
        return String::new();
    }
    const HEADER: &str = "## MSVC 14.43 Mined Compiler Insights\n";
    if max_chars <= HEADER.len() {
        return truncate_utf8(HEADER.trim_end(), max_chars);
    }
    let mut out = String::with_capacity(max_chars.min(2048));
    out.push_str(HEADER);
    let mut included = 0usize;

    for rec in insights {
        let conf_pct = (rec.confidence * 100.0).round() as u64;
        let line = format!(
            "- `{}` (n={}, {}%): {} Fix: {}\n",
            rec.pattern_key, rec.support_count, conf_pct, rec.msvc_pattern, rec.fix_hint
        );
        if out.len() + line.len() <= max_chars {
            out.push_str(&line);
            included += 1;
        } else if included == 0 {
            let remaining = max_chars.saturating_sub(out.len());
            out.push_str(&truncate_utf8(&line, remaining));
            included += 1;
            break;
        } else {
            break;
        }
    }

    if included == 0 {
        return String::new();
    }
    out.trim_end().to_string()
}

fn truncate_utf8(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_string();
    }
    if max_bytes <= 3 {
        let mut end = max_bytes;
        while end > 0 && !text.is_char_boundary(end) {
            end -= 1;
        }
        return text[..end].to_string();
    }
    let mut end = max_bytes - 3;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &text[..end])
}
