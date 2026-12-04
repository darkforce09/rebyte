//! Text form of the frame-packer report.

use std::fmt::Write as _;

use regex::RegexBuilder;

use super::Packing;
use crate::Error;

/// Hex with a leading `-` for negatives (never two's complement).
fn hex(value: i64) -> String {
    if value < 0 {
        format!("-{:x}", value.unsigned_abs())
    } else {
        format!("{value:x}")
    }
}

/// Sign, then zero-padded hex, `width` characters in all (`+0030`, `-00b0`).
fn signed_hex(value: i64, width: usize) -> String {
    let sign = if value < 0 { '-' } else { '+' };
    format!(
        "{sign}{:0w$x}",
        value.unsigned_abs(),
        w = width.saturating_sub(1)
    )
}

fn option_text(value: Option<i64>) -> String {
    value.map_or_else(|| "None".to_string(), |v| v.to_string())
}

/// Options of the report.
#[derive(Debug, Clone, Copy, Default)]
pub struct RenderOptions<'a> {
    /// Only colors and elements matching this (case-insensitive).
    pub grep: Option<&'a str>,
    /// List reservations made before the packer too.
    pub all_reservations: bool,
}

/// The report. `rbp_minus_rsp` (from the compiled prologue) places `[rbp±]` offsets.
pub fn render(
    p: &Packing,
    function: &str,
    rbp_minus_rsp: Option<i64>,
    options: RenderOptions<'_>,
) -> Result<String, Error> {
    let regex = options
        .grep
        .map(|g| RegexBuilder::new(g).case_insensitive(true).build())
        .transpose()
        .map_err(|error| Error::Service(format!("bad --grep: {error}")))?;
    let mut out = format!("\n=== MdmCalculateFrameInfo for {function} ===\n");
    if let Some(f) = &p.frame {
        let _ = writeln!(
            out,
            "  sub rsp, 0x{} ({} B) | A(out_args)=0x{} ({} B) | pushed=0x{} ({} B) | B(rbp_bias)=0x{} ({} B) | \
             paramShadow={} paramHomes={} | allotemp_final=0x{} ({} B)",
            hex(f.size),
            f.size,
            hex(f.out_args),
            f.out_args,
            hex(f.pushed),
            f.pushed,
            hex(f.bias),
            f.bias,
            f.param_shadow,
            f.param_homes,
            hex(f.allotemp_final),
            f.allotemp_final
        );
    }
    let (before, after) = (
        p.allotemp_before.unwrap_or(0),
        p.allotemp_after.unwrap_or(0),
    );
    let _ = writeln!(
        out,
        "\n=== StackPack Summary ===\n  numOfStackElements={} | numOfColors={} | numOfParameters={} | \
         allotemp: before=0x{} -> after=0x{} (delta=0x{} B)",
        option_text(p.elements_total),
        option_text(p.colors_total),
        option_text(p.parameters),
        hex(before),
        hex(after),
        hex(after - before)
    );

    let _ = writeln!(
        out,
        "\n=== ALL allotemp() Calls ({} total) ===",
        p.reservations.len()
    );
    for phase in ["PreSP", "StackPack", "PostSP"] {
        let list: Vec<_> = p.reservations.iter().filter(|r| r.phase == phase).collect();
        if list.is_empty() {
            continue;
        }
        let total: i64 = list.iter().map(|r| r.size).sum();
        let high = list.iter().map(|r| r.cursor_after).max().unwrap_or(0);
        let low = list.iter().map(|r| r.raw_offset).min().unwrap_or(0);
        let _ = writeln!(
            out,
            "  {phase:10}: {:3} calls, sum(size)=0x{} ({total} B), raw_off=[0x{}..], high_water=0x{} ({high} B)",
            list.len(),
            hex(total),
            hex(low),
            hex(high)
        );
    }
    let post_packer = p.reservations.iter().any(|r| r.phase == "PostSP");
    if options.all_reservations || post_packer {
        out.push_str("\n--- PreSP & PostSP allotemp() Calls ---\n");
        for r in &p.reservations {
            if r.phase == "PostSP" || (options.all_reservations && r.phase != "StackPack") {
                let _ = writeln!(
                    out,
                    "  #{:3} {:7} size=0x{:>3} ({:3}) align={:2} -> raw_off=0x{:>4} ({:5}) cur_after=0x{:>4}",
                    r.seq,
                    r.phase,
                    hex(r.size),
                    r.size,
                    r.align,
                    hex(r.raw_offset),
                    r.raw_offset,
                    hex(r.cursor_after)
                );
            }
        }
    }

    let out_args = p.frame.as_ref().map_or(0, |f| f.out_args);
    let rbp_delta = rbp_minus_rsp.map(|d| d - out_args);
    let _ = writeln!(
        out,
        "\n--- Sorted StackPack Colors (rsp_off = raw + 0x{}, rbp_off = {}, sort key = uses*1000/size) ---",
        hex(out_args),
        rbp_delta.map_or_else(
            || "n/a (no frame pointer)".to_string(),
            |d| format!("raw - 0x{}", hex(d))
        )
    );
    let mut previous_end = before;
    let parameters = p.parameters.unwrap_or(0);
    for (&index, color) in &p.colors {
        if index < parameters {
            continue;
        }
        let pad = if color.raw_offset >= 0 && previous_end >= 0 {
            color.raw_offset - previous_end
        } else {
            0
        };
        let allocated = color.cursor_after - color.raw_offset;
        let uses: i64 = color.members.iter().map(|m| m.uses).sum();
        let key = if color.size > 0 {
            uses * 1000 / color.size
        } else {
            0
        };
        let rsp_off = color.raw_offset + out_args;
        let rbp_text = rbp_delta.map_or_else(
            || "rbp  n/a".to_string(),
            |d| format!("rbp{}", signed_hex(color.raw_offset - d, 5)),
        );
        let mut members: String = color
            .members
            .iter()
            .take(4)
            .map(|m| format!("{}({}B,u={},alC={})", m.name, m.size, m.uses, m.align_code))
            .collect::<Vec<_>>()
            .join(", ");
        if color.members.len() > 4 {
            let _ = write!(members, " ... +{}", color.members.len() - 4);
        }
        let line = format!(
            "  C{index:2} {rbp_text} rsp+0x{:0>3} (raw 0x{:0>3}..0x{:0>3} sz={:3}->{allocated:3} al={:2} pad={pad:2} key={key:5}) | {members}",
            hex(rsp_off),
            hex(color.raw_offset),
            hex(color.cursor_after),
            color.size,
            color.align
        );
        if regex.as_ref().is_none_or(|r| r.is_match(&line)) {
            out.push_str(&line);
            out.push('\n');
        }
        previous_end = color.cursor_after;
    }

    let joins = p.elements.iter().filter(|e| e.action == "JOIN").count();
    let news = p.elements.iter().filter(|e| e.action == "NEW").count();
    let never_share = p.elements.iter().filter(|e| e.flags & 4 != 0).count();
    let _ = writeln!(
        out,
        "\n--- Visiting Order in colorElemental ({} elements; showing joins, interference, 16+ byte elements, or matches) ---",
        p.elements.len()
    );
    let _ = writeln!(
        out,
        "  Total visited={}, NEW={news}, JOIN={joins}, never-share(fl6&4)={never_share}",
        p.elements.len()
    );
    for e in &p.elements {
        let conflicts = if e.conflicts.is_empty() {
            String::new()
        } else {
            let shown: Vec<String> = e.conflicts.iter().take(8).map(i64::to_string).collect();
            format!(
                "interf=[{}]{}({})",
                shown.join(", "),
                if e.conflicts.len() > 8 { "..." } else { "" },
                e.conflicts.len()
            )
        };
        let line = format!(
            "  v#{:3} e={:3} {} k={} sz={:3} alC={} u={:3} {:34} -> {:4} origC={:3} T={:4} {conflicts}",
            e.visit,
            e.index,
            if e.flags & 4 != 0 { "NS" } else { "  " },
            e.kind,
            e.size,
            e.align_code,
            e.uses,
            e.name,
            e.action,
            e.color,
            e.colors_after
        );
        let shown = match &regex {
            Some(r) => r.is_match(&line),
            None => e.action == "JOIN" || !e.conflicts.is_empty() || e.size >= 16,
        };
        if shown {
            out.push_str(&line);
            out.push('\n');
        }
    }
    Ok(out)
}
