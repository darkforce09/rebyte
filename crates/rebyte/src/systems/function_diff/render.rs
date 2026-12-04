//! Plain-text rendering of the `rebyte diff` reports.

use std::fmt::Write as _;

use super::analysis::RegionStats;
use super::regions::render_deltas;
use super::report::{AuditReport, FnReport, Summary};

/// Relocation notes shown in text output (all of them are in `--json`).
const TEXT_NOTES: usize = 10;
/// Opcode deltas shown per region row.
const ROW_OPCODES: usize = 6;

fn signed(value: i64) -> String {
    format!("{value:+}")
}

fn summary_text(s: &Summary, out: &mut String) {
    let _ = writeln!(out, "=== FUN_{:x} · {} · {}", s.address, s.unit, s.symbol);
    let c = &s.compile;
    if c.compiled {
        let _ = writeln!(
            out,
            "Compiled:  {} in {:.2} s ({})",
            c.source
                .as_ref()
                .map_or_else(String::new, |p| p.display().to_string()),
            c.seconds,
            if c.cache_hit {
                "object cache hit"
            } else {
                "compiled"
            }
        );
    } else if let Some(obj) = &c.obj {
        let _ = writeln!(out, "Object:    {}", obj.display());
    }
    let _ = writeln!(
        out,
        "Size:      {} B vs {} B ({} B) | insns {} vs {} ({})",
        s.size.recomp,
        s.size.orig,
        signed(s.size.recomp as i64 - s.size.orig as i64),
        s.insns.recomp,
        s.insns.orig,
        signed(s.insns.recomp as i64 - s.insns.orig as i64)
    );
    let _ = writeln!(
        out,
        "Bytes:     {} / {} at the same offset ({:.2}%) | wrong references: {}",
        s.bytes_same, s.size.orig, s.byte_match_pct, s.wrong_references
    );
    let _ = writeln!(
        out,
        "Fuzzy:     {:.2}% aligned-instruction match over {} region(s)",
        s.fuzzy_pct,
        s.regions.len()
    );
    let _ = writeln!(
        out,
        "Calls:     {} / {} aligned ({} soft) | {} mismatched | recomp has {}",
        s.calls.matched, s.calls.orig, s.calls.soft, s.calls.mismatched, s.calls.recomp
    );
    let _ = writeln!(out, "Prologue:  orig   {}", s.prologue.orig.render());
    let _ = writeln!(out, "           recomp {}", s.prologue.recomp.render());
    if !s.notes.is_empty() {
        let _ = writeln!(
            out,
            "Relocation notes (first {} of {}):",
            s.notes.len().min(TEXT_NOTES),
            s.notes.len()
        );
        for note in s.notes.iter().take(TEXT_NOTES) {
            let _ = writeln!(out, "  {note}");
        }
    }
}

fn region_row(r: &RegionStats, opcodes: usize) -> String {
    let mark = if r.identical { "=" } else { " " };
    let ops = if r.opcodes.is_empty() {
        String::new()
    } else {
        render_deltas(&r.opcodes, opcodes)
    };
    format!(
        "{mark}{:>3} o+{:04x}..{:04x} r+{:04x}..{:04x} {:>5}/{:<5} {:>5} {:>4}/{:<4} {:>4} {:>3}/{:<3}{} {:>6.1}% {:<16} {ops}",
        r.index,
        r.orig_start,
        r.orig_end,
        r.recomp_start,
        r.recomp_end,
        r.orig_bytes(),
        r.recomp_bytes(),
        signed(i64::from(r.recomp_bytes()) - i64::from(r.orig_bytes())),
        r.orig_insns,
        r.recomp_insns,
        signed(r.recomp_insns as i64 - r.orig_insns as i64),
        r.orig_calls,
        r.recomp_calls,
        if r.call_mismatches > 0 { "!" } else { " " },
        r.fuzzy_pct,
        r.anchor.as_deref().unwrap_or("(entry)"),
    )
}

fn regions_text(regions: &[RegionStats], opcodes: usize, out: &mut String) {
    let _ = writeln!(
        out,
        "\nRegions (= identical, ! call mismatch; bytes and insns are orig/recomp):"
    );
    let _ = writeln!(
        out,
        "  #  orig          recomp        bytes        ΔB    insns      Δi  calls   fuzzy   starts at        opcode Δ"
    );
    for r in regions {
        let _ = writeln!(out, "{}", region_row(r, opcodes));
    }
}

/// Text of `rebyte diff fn`: summary, region table, and the window or region diff.
pub fn fn_text(report: &FnReport) -> String {
    let mut out = String::new();
    summary_text(&report.summary, &mut out);
    regions_text(&report.summary.regions, ROW_OPCODES, &mut out);
    if let Some(title) = &report.window_title {
        let _ = writeln!(out, "\n=== {title} ===");
    }
    for line in &report.region_diff {
        let _ = writeln!(out, "{line}");
    }
    if !report.window.is_empty() {
        let _ = writeln!(out, "  {:<62} | RECOMP", "ORIG");
        for row in &report.window {
            let mark = if row.same { ' ' } else { '*' };
            let o = row.orig.as_deref().unwrap_or("");
            let r = row.recomp.as_deref().unwrap_or("");
            let _ = writeln!(out, "{mark} {:<62} | {r}", clip(o, 62));
        }
    }
    out
}

fn clip(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        text.to_string()
    } else {
        let head: String = text.chars().take(width - 1).collect();
        format!("{head}…")
    }
}

fn calls_text(report: &AuditReport, out: &mut String) {
    let s = &report.summary;
    let _ = writeln!(
        out,
        "\nCall alignment: {} mismatched of {} orig calls (recomp {})",
        s.calls.mismatched, s.calls.orig, s.calls.recomp
    );
    for m in &report.call_mismatches {
        let side = |index: Option<usize>, off: Option<u32>, label: &Option<String>| match (
            index, off, label,
        ) {
            (Some(i), Some(o), Some(l)) => format!("#{i} +{o:04x} {l}"),
            _ => "(none)".to_string(),
        };
        let _ = writeln!(
            out,
            "  orig {:<40} | recomp {}",
            side(m.orig_index, m.orig_off, &m.orig),
            side(m.recomp_index, m.recomp_off, &m.recomp)
        );
    }
}

fn frame_text(report: &AuditReport, out: &mut String) {
    let s = &report.summary;
    let _ = writeln!(out, "\nFrame:");
    for (name, p) in [("orig", &s.prologue.orig), ("recomp", &s.prologue.recomp)] {
        let saves: Vec<String> = p
            .xmm_saves
            .iter()
            .map(|x| format!("{}@{}", x.register, x.slot))
            .collect();
        let _ = writeln!(out, "  {name:<6} {}", p.render());
        let _ = writeln!(out, "         xmm save slots: {}", saves.join(" "));
    }
    let sl = &report.slots;
    let _ = writeln!(
        out,
        "  stack slots: address-taken {} vs {} ({} same offset) | accessed {} vs {} ({} same offset)",
        sl.address_taken.orig,
        sl.address_taken.recomp,
        sl.address_taken_shared,
        sl.accessed.orig,
        sl.accessed.recomp,
        sl.accessed_shared
    );
}

fn opcodes_text(report: &AuditReport, out: &mut String) {
    let _ = writeln!(out, "\nOpcodes (whole function, orig → recomp):");
    if report.opcodes.is_empty() {
        let _ = writeln!(out, "  (no differences)");
    }
    for d in &report.opcodes {
        let _ = writeln!(
            out,
            "  {:<12} {:>5} → {:<5} ({})",
            d.mnemonic,
            d.orig,
            d.recomp,
            signed(d.delta())
        );
    }
}

fn constants_text(report: &AuditReport, out: &mut String) {
    let _ = writeln!(
        out,
        "\nRead-only constants ({} vs {} references, orig → recomp):",
        report.constant_refs.orig, report.constant_refs.recomp
    );
    if report.constants.is_empty() {
        let _ = writeln!(out, "  (no differences)");
    }
    for c in &report.constants {
        let _ = writeln!(
            out,
            "  {:<28} {:>2} B {:>4} → {:<4} ({})",
            c.value,
            c.size,
            c.orig,
            c.recomp,
            signed(c.delta())
        );
    }
}

/// Text of the whole audit: summary, calls, frame, opcodes, constants, regions.
pub fn audit_text(report: &AuditReport) -> String {
    let mut out = String::new();
    summary_text(&report.summary, &mut out);
    calls_text(report, &mut out);
    frame_text(report, &mut out);
    opcodes_text(report, &mut out);
    constants_text(report, &mut out);
    regions_text(&report.summary.regions, usize::MAX, &mut out);
    out
}

/// Parts of the audit one agent `audit` call can ask for.
pub const AUDIT_PARTS: &[&str] = &["regions", "calls", "frame", "opcodes", "constants"];

/// One part of the audit (see [`AUDIT_PARTS`]): the summary plus that section.
pub fn audit_part_text(report: &AuditReport, part: &str) -> Option<String> {
    let mut out = String::new();
    summary_text(&report.summary, &mut out);
    match part {
        "regions" => regions_text(&report.summary.regions, ROW_OPCODES, &mut out),
        "calls" => calls_text(report, &mut out),
        "frame" => frame_text(report, &mut out),
        "opcodes" => opcodes_text(report, &mut out),
        "constants" => constants_text(report, &mut out),
        _ => return None,
    }
    Some(out)
}
