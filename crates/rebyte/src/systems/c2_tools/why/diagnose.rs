//! Ties each difference between the game and our build to the traced decision behind it.

use std::fmt::Write as _;

use serde::Serialize;

use super::Evidence;
use super::compare::{negations, plain_register};
use crate::engines::c2trace::layout::{fpfast, ncolor};
use crate::systems::c2_tools::regs::subsume::Outcome;

/// How a finding is known.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum Basis {
    /// Measured from both binaries.
    Fact,
    /// Observed in the trace of our build.
    Confirmed,
    /// Deduced for the game build, which cannot be traced.
    Inferred,
}

/// One line of the diagnosis.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Finding {
    /// Area (`size`, `calls`, `frame`, `constant`, `register`, `float`).
    pub area: &'static str,
    /// How it is known.
    pub basis: Basis,
    /// The finding.
    pub text: String,
}

/// `+0x60` / `-0x60`.
fn signed_hex(value: i64) -> String {
    if value < 0 {
        format!("-{:#x}", value.unsigned_abs())
    } else {
        format!("+{value:#x}")
    }
}

fn push(out: &mut Vec<Finding>, area: &'static str, basis: Basis, text: String) {
    out.push(Finding { area, basis, text });
}

fn constant_value(key: &str) -> String {
    match key.len() {
        8 => u32::from_str_radix(key, 16).map_or_else(
            |_| key.to_string(),
            |bits| {
                format!(
                    "{}f",
                    crate::systems::c2_tools::trace::format_g(f64::from(f32::from_bits(bits)), 7)
                )
            },
        ),
        16 => u64::from_str_radix(key, 16).map_or_else(
            |_| key.to_string(),
            |bits| crate::systems::c2_tools::trace::format_g(f64::from_bits(bits), 15),
        ),
        _ => format!("mask {key}"),
    }
}

fn constant_findings(e: &Evidence, out: &mut Vec<Finding>) {
    let mut keys: Vec<(&String, i64)> = e
        .ours
        .constants
        .keys()
        .chain(e.game.constants.keys())
        .map(|key| {
            let ours = e.ours.constants.get(key).copied().unwrap_or(0) as i64;
            let game = e.game.constants.get(key).copied().unwrap_or(0) as i64;
            (key, ours - game)
        })
        .filter(|(_, delta)| *delta != 0)
        .collect();
    keys.sort_by_key(|(key, delta)| (std::cmp::Reverse(delta.unsigned_abs()), (*key).clone()));
    keys.dedup_by(|a, b| a.0 == b.0);
    for (key, delta) in keys.into_iter().take(8) {
        let prefix = if key.len() == 32 { "__xmm@" } else { "__real@" };
        let candidate = format!("{prefix}{key}$");
        let (ours, game) = (
            e.ours.constants.get(key).copied().unwrap_or(0),
            e.game.constants.get(key).copied().unwrap_or(0),
        );
        push(
            out,
            "constant",
            Basis::Fact,
            format!(
                "{} ({prefix}{key}): ours loads it {ours}x from .rdata, the game {game}x ({delta:+})",
                constant_value(key)
            ),
        );
        let dds = &e.duplicate_spills;
        if let Some(b) = dds
            .bits
            .iter()
            .find(|b| b.candidate.starts_with(&candidate))
        {
            let text = match b.bit {
                Some(bit) => format!(
                    "{}: NColDetectDuplicateSpills gave it bit {bit} of {} and renamed its spill back to .rdata",
                    b.candidate,
                    ncolor::dds::MASK_BITS
                ),
                None => format!(
                    "{}: past the {}-candidate cap ({:#x}), so it keeps its stack spill",
                    b.candidate,
                    ncolor::dds::MASK_BITS,
                    ncolor::dds::TRUNCATE_32
                ),
            };
            push(out, "constant", Basis::Confirmed, text);
        } else if dds
            .truncated
            .iter()
            .flatten()
            .any(|n| n.starts_with(&candidate))
        {
            push(
                out,
                "constant",
                Basis::Confirmed,
                format!("{candidate}…: dropped past the 32-candidate cap, keeps its stack spill"),
            );
        }
        for pair in e
            .subsumption
            .iter()
            .filter(|p| p.outcome == Outcome::Merged && p.absorbed.starts_with(&candidate))
        {
            push(
                out,
                "constant",
                Basis::Confirmed,
                format!(
                    "{} was merged into lifetime {} by NColSubsumption (copy at tuple {}), so it is no longer a separate constant candidate",
                    pair.absorbed, pair.kept, pair.tuple
                ),
            );
        }
        if delta > 0 && game > 0 {
            push(
                out,
                "constant",
                Basis::Inferred,
                format!(
                    "the game loads it {game}x, consistent with a stack spill that was not renamed"
                ),
            );
        }
    }
}

fn register_findings(e: &Evidence, out: &mut Vec<Finding>) {
    let callee_saved = [
        "rbx", "rbp", "rdi", "rsi", "r12", "r13", "r14", "r15", "xmm6", "xmm7", "xmm8", "xmm9",
        "xmm10", "xmm11", "xmm12", "xmm13", "xmm14", "xmm15",
    ];
    if e.ours.pushes != e.game.pushes || e.ours.xmm_saves != e.game.xmm_saves {
        push(
            out,
            "register",
            Basis::Fact,
            format!(
                "prologue saves differ: ours push {:?} xmm {:?}, game push {:?} xmm {:?}",
                e.ours.pushes, e.ours.xmm_saves, e.game.pushes, e.game.xmm_saves
            ),
        );
    }
    let mut differing: Vec<(&str, i64, usize, usize)> = callee_saved
        .iter()
        .map(|reg| {
            let ours = e.ours.registers.get(*reg).copied().unwrap_or(0);
            let game = e.game.registers.get(*reg).copied().unwrap_or(0);
            (*reg, ours as i64 - game as i64, ours, game)
        })
        .filter(|(_, delta, _, _)| *delta != 0)
        .collect();
    differing.sort_by_key(|(_, delta, _, _)| std::cmp::Reverse(delta.unsigned_abs()));
    for (reg, delta, ours, game) in differing.into_iter().take(6) {
        push(
            out,
            "register",
            Basis::Fact,
            format!("{reg}: used by {ours} instructions in ours, {game} in the game ({delta:+})"),
        );
        let mut holders: Vec<_> = e
            .allocation
            .candidates
            .iter()
            .filter(|c| {
                c.regions.iter().any(|r| plain_register(&r.reg) == reg) && c.last - c.first > 30
            })
            .collect();
        holders.sort_by_key(|c| std::cmp::Reverse(c.priority));
        for c in holders.into_iter().take(3) {
            let merged: Vec<&str> = e
                .subsumption
                .iter()
                .filter(|p| p.outcome == Outcome::Merged && p.kept == c.name)
                .map(|p| p.absorbed.as_str())
                .collect();
            let merged_text = if merged.is_empty() {
                String::new()
            } else {
                format!(
                    ", a lifetime NColSubsumption merged from {}",
                    merged.join(" + ")
                )
            };
            push(
                out,
                "register",
                Basis::Confirmed,
                format!(
                    "ours gives {reg} to {} (priority {}, tuples {}..{}, {} defs, {} uses){merged_text}",
                    c.name,
                    c.priority,
                    c.first,
                    c.last,
                    c.defs.len(),
                    c.uses.len()
                ),
            );
        }
    }
}

/// Every finding for the evidence, most structural first.
pub fn diagnose(e: &Evidence) -> Vec<Finding> {
    let mut out = Vec::new();
    push(
        &mut out,
        "size",
        Basis::Fact,
        format!(
            "ours {} B, game {} B ({:+} B); {:.1}% instruction match, {} register-only differences",
            e.ours.bytes,
            e.game.bytes,
            e.ours.bytes as i64 - e.game.bytes as i64,
            e.match_pct,
            e.register_only
        ),
    );
    let call_mismatches = e
        .ours
        .calls
        .iter()
        .zip(&e.game.calls)
        .filter(|(a, b)| a != b)
        .count();
    push(
        &mut out,
        "calls",
        Basis::Fact,
        format!(
            "{} calls in ours, {} in the game; {call_mismatches} positions differ",
            e.ours.calls.len(),
            e.game.calls.len()
        ),
    );
    if let (Some(ours), Some(game)) = (e.ours.frame_size, e.game.frame_size) {
        push(
            &mut out,
            "frame",
            Basis::Fact,
            format!(
                "ours sub rsp, {ours:#x}; game sub rsp, {game:#x} ({})",
                signed_hex(ours as i64 - game as i64)
            ),
        );
        if let Some(f) = &e.packing.frame {
            let saves = f.size - f.allotemp_final - f.out_args;
            push(
                &mut out,
                "frame",
                Basis::Confirmed,
                format!(
                    "F = StackPack/allotemp {:#x} + outgoing args {:#x} + callee-save area {saves:#x} ({} colors from {} elements)",
                    f.allotemp_final,
                    f.out_args,
                    e.packing.colors_total.unwrap_or(0),
                    e.packing.elements_total.unwrap_or(0)
                ),
            );
            if ours != game
                && e.ours.pushes.len() == e.game.pushes.len()
                && e.ours.xmm_saves.len() == e.game.xmm_saves.len()
            {
                push(
                    &mut out,
                    "frame",
                    Basis::Inferred,
                    format!(
                        "with the same number of pushes and XMM saves, the game's StackPack reserved {:#x} ({} vs ours): the difference is inside slot packing (see `rebyte c2 slots`)",
                        f.allotemp_final + game as i64 - ours as i64,
                        signed_hex(game as i64 - ours as i64)
                    ),
                );
            }
        }
    }
    register_findings(e, &mut out);
    constant_findings(e, &mut out);
    let (ours_neg, game_neg) = (negations(&e.ours), negations(&e.game));
    let folded = e.folds.attempts.iter().filter(|a| a.folded).count();
    push(
        &mut out,
        "float",
        Basis::Fact,
        format!("sign-mask negations: ours {ours_neg}, game {game_neg}"),
    );
    push(
        &mut out,
        "float",
        Basis::Confirmed,
        format!(
            "SimplifyFloatCmp matched {} `-x CMP const` compares and folded {folded}",
            e.folds.attempts.len()
        ),
    );
    if game_neg > ours_neg && folded > 0 {
        push(
            &mut out,
            "float",
            Basis::Inferred,
            format!(
                "the game kept {} negation(s) ours folded away: the fold only tests the right-hand operand ({:#x}), so writing the constant on the left (`c > x`) keeps the negation",
                game_neg - ours_neg,
                fpfast::SIMPLIFY_FLOAT_CMP_RHS_CHECK
            ),
        );
    }
    out
}

/// Text form, one tagged line per finding.
pub fn render(findings: &[Finding], label: &str) -> String {
    let mut out = format!("\n=== Why {label} differs from the game ===\n");
    for f in findings {
        let tag = match f.basis {
            Basis::Fact => "FACT     ",
            Basis::Confirmed => "CONFIRMED",
            Basis::Inferred => "INFERRED ",
        };
        let _ = writeln!(out, "  [{tag}] {:8} {}", f.area, f.text);
    }
    out
}
