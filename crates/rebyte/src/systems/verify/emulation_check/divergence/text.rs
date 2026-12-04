//! Markdown rendering of [`Divergence`] diagnostics for model feedback.

use super::super::runner::report::Divergence;

const MAX_CHECKPOINTS: usize = 12;
const MAX_MEMORY_READS: usize = 16;
const MAX_CALL_LINES: usize = 16;
const MAX_WRITE_DIFFS: usize = 12;
const MAX_SLICE_LINES: usize = 20;

fn format_head_capped(items: &[String], max: usize, prefix: &str, noun: &str) -> String {
    let shown = items.len().min(max);
    let mut lines: Vec<String> = items[..shown]
        .iter()
        .map(|line| format!("{prefix}{line}"))
        .collect();
    if items.len() > max {
        lines.push(format!(
            "{prefix}... ({} more {noun} omitted)",
            items.len() - max
        ));
    }
    lines.join("\n")
}

fn format_tail_capped(items: &[String], max: usize, prefix: &str, noun: &str) -> String {
    let omitted = items.len().saturating_sub(max);
    let mut lines = Vec::with_capacity(items.len().min(max) + usize::from(omitted > 0));
    if omitted > 0 {
        lines.push(format!("{prefix}... ({omitted} earlier {noun} omitted)"));
    }
    lines.extend(
        items[omitted..]
            .iter()
            .map(|line| format!("{prefix}{line}")),
    );
    lines.join("\n")
}

/// Formats a [`Divergence`] report as concise, high-signal markdown for LLM feedback and L3 tools,
/// including region checkpoint and hang-loop localization summaries when captured.
pub fn format_divergence(div: &Divergence) -> String {
    format_divergence_with_options(div, true)
}

/// Formats a [`Divergence`] report, toggling `region_checkpoints` rendering via `include_checkpoints`.
pub fn format_divergence_with_options(div: &Divergence, include_checkpoints: bool) -> String {
    let mut sections = Vec::new();
    sections.push(format!("First difference: {}", div.first_difference));
    if include_checkpoints && !div.region_checkpoints.is_empty() {
        sections.push(format!(
            "Region checkpoints:\n{}",
            format_head_capped(
                &div.region_checkpoints,
                MAX_CHECKPOINTS,
                "  - ",
                "checkpoints"
            )
        ));
    }
    if !div.inputs.is_empty() {
        sections.push(format!(
            "Failing run inputs:\n{}",
            div.inputs
                .iter()
                .map(|line| format!("  - {line}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    if !div.memory_reads.is_empty() {
        sections.push(format!(
            "Memory read by the game:\n{}",
            format_head_capped(&div.memory_reads, MAX_MEMORY_READS, "  - ", "reads")
        ));
    }
    if !div.orig_calls.is_empty() {
        sections.push(format!(
            "Game calls up to divergence:\n{}",
            format_tail_capped(&div.orig_calls, MAX_CALL_LINES, "  ", "calls")
        ));
    }
    if !div.recomp_calls.is_empty() {
        sections.push(format!(
            "Our calls up to divergence:\n{}",
            format_tail_capped(&div.recomp_calls, MAX_CALL_LINES, "  ", "calls")
        ));
    }
    if !div.write_diffs.is_empty() {
        sections.push(format!(
            "Differing memory writes (in execution order):\n{}",
            format_head_capped(&div.write_diffs, MAX_WRITE_DIFFS, "  - ", "write diffs")
        ));
    }
    if !div.orig_slice.is_empty() {
        sections.push(format!(
            "Game dataflow slice leading to divergence:\n{}",
            format_tail_capped(&div.orig_slice, MAX_SLICE_LINES, "  ", "slice instructions")
        ));
    }
    if !div.recomp_slice.is_empty() {
        sections.push(format!(
            "Our dataflow slice leading to divergence:\n{}",
            format_tail_capped(
                &div.recomp_slice,
                MAX_SLICE_LINES,
                "  ",
                "slice instructions"
            )
        ));
    }
    sections.join("\n\n")
}
