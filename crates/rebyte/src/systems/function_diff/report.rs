//! Report data for `rebyte diff fn` and `rebyte diff audit`, serialisable for `--json`.

use serde::Serialize;

use super::analysis::{Analysis, RegionStats};
use super::calls::PairKind;
use super::constants::{ConstantDelta, constant_deltas, reference_count, render_constant};
use super::decoded::{Insn, Reference};
use super::frame::{Prologue, prologue, stack_slots};
use super::regions::{OpcodeDelta, opcode_deltas};
use super::target::{CompileInfo, Target};
use crate::engines::binary::disasm;

/// A value on each side.
#[derive(Debug, Clone, Serialize)]
pub struct Pair<T> {
    pub orig: T,
    pub recomp: T,
}

/// Call alignment counts.
#[derive(Debug, Clone, Serialize)]
pub struct CallSummary {
    pub orig: usize,
    pub recomp: usize,
    pub matched: usize,
    pub soft: usize,
    pub mismatched: usize,
}

/// What both `fn` and `audit` report.
#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub address: u64,
    pub unit: String,
    pub symbol: String,
    pub compile: CompileInfo,
    pub size: Pair<usize>,
    pub insns: Pair<usize>,
    pub bytes_same: usize,
    pub byte_match_pct: f64,
    pub wrong_references: usize,
    pub notes: Vec<String>,
    pub fuzzy_pct: f64,
    pub calls: CallSummary,
    pub prologue: Pair<Prologue>,
    pub regions: Vec<RegionStats>,
}

/// One row of a side-by-side window.
#[derive(Debug, Clone, Serialize)]
pub struct WindowRow {
    pub same: bool,
    pub orig: Option<String>,
    pub recomp: Option<String>,
}

/// `rebyte diff fn`.
#[derive(Debug, Clone, Serialize)]
pub struct FnReport {
    #[serde(flatten)]
    pub summary: Summary,
    pub window_title: Option<String>,
    pub window: Vec<WindowRow>,
    /// Classified diff of one region (`--region K`).
    pub region_diff: Vec<String>,
}

/// One call that does not align.
#[derive(Debug, Clone, Serialize)]
pub struct CallMismatch {
    pub orig_index: Option<usize>,
    pub recomp_index: Option<usize>,
    pub orig_off: Option<u32>,
    pub recomp_off: Option<u32>,
    pub orig: Option<String>,
    pub recomp: Option<String>,
}

/// Distinct stack slot counts.
#[derive(Debug, Clone, Serialize)]
pub struct SlotReport {
    pub address_taken: Pair<usize>,
    pub address_taken_shared: usize,
    pub accessed: Pair<usize>,
    pub accessed_shared: usize,
}

/// `rebyte diff audit`.
#[derive(Debug, Clone, Serialize)]
pub struct AuditReport {
    #[serde(flatten)]
    pub summary: Summary,
    pub call_mismatches: Vec<CallMismatch>,
    pub slots: SlotReport,
    pub opcodes: Vec<OpcodeDelta>,
    pub constant_refs: Pair<usize>,
    pub constants: Vec<ConstantDelta>,
}

/// Where the side-by-side window of `rebyte diff fn` sits.
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowRequest {
    /// Show the classified diff of this region instead of a window.
    pub region: Option<usize>,
    /// Center on the game-side instruction at this function offset.
    pub offset: Option<u32>,
    /// Instructions shown after the center.
    pub context: usize,
}

pub(super) fn summary(target: &Target, analysis: &Analysis) -> Summary {
    let compared = target.compare();
    let alignment = &analysis.alignment;
    Summary {
        address: target.address,
        unit: target.unit_name.clone(),
        symbol: target.symbol_name.clone(),
        compile: target.compile.clone(),
        size: Pair {
            orig: target.size,
            recomp: compared.bytes,
        },
        insns: Pair {
            orig: analysis.orig.insns.len(),
            recomp: analysis.recomp.insns.len(),
        },
        bytes_same: compared.same,
        byte_match_pct: 100.0 * compared.same as f64 / target.size.max(1) as f64,
        wrong_references: compared.wrong_references,
        notes: compared.notes,
        fuzzy_pct: analysis.fuzzy().pct(),
        calls: CallSummary {
            orig: analysis.orig.calls.len(),
            recomp: analysis.recomp.calls.len(),
            matched: alignment.matched(),
            soft: alignment.soft(),
            mismatched: analysis.orig.calls.len() - alignment.matched(),
        },
        prologue: Pair {
            orig: prologue(&analysis.orig.insns),
            recomp: prologue(&analysis.recomp.insns),
        },
        regions: analysis.stats.clone(),
    }
}

/// Reads one instruction as text (`mov rax, qword ptr [rcx + 0x170]`), branch targets as
/// function offsets, with what its reference resolves to.
pub(super) fn instruction_text(code: &[u8], insn: &Insn) -> String {
    let bytes = &code[insn.off as usize..insn.end() as usize];
    let text = disasm::with_engine(|engine| {
        let decoded = engine.disasm_count(bytes, u64::from(insn.off), 1)?;
        Ok(decoded.iter().next().map_or_else(String::new, |i| {
            format!(
                "{} {}",
                i.mnemonic().unwrap_or(""),
                i.op_str().unwrap_or("")
            )
            .trim()
            .to_string()
        }))
    })
    .unwrap_or_else(|_| "(undecodable)".to_string());
    let note = match (&insn.constant, &insn.reference) {
        (Some(bytes), _) => Some(render_constant(bytes)),
        (None, Some(Reference::Address(a))) if insn.call.is_some() => Some(format!("FUN_{a:x}")),
        (None, Some(Reference::Address(a))) => Some(format!("DAT_{a:x}")),
        (None, Some(Reference::Name(name))) => Some(name.clone()),
        (None, Some(Reference::Literal(bytes))) => Some(render_constant(bytes)),
        _ => None,
    };
    match note {
        Some(note) => format!("+{:04x} {text}  ; {note}", insn.off),
        None => format!("+{:04x} {text}", insn.off),
    }
}

/// Lockstep rows of `region` around index `k` (4 before, `context` after).
pub(super) fn window_rows(
    analysis: &Analysis,
    region: usize,
    k: usize,
    context: usize,
) -> Vec<WindowRow> {
    analysis
        .window(region, k, 4, context.max(1))
        .into_iter()
        .map(|(o, r)| WindowRow {
            same: matches!((o, r), (Some(o), Some(r)) if o.same_as(r)),
            orig: o.map(|i| instruction_text(&analysis.orig.code, i)),
            recomp: r.map(|i| instruction_text(&analysis.recomp.code, i)),
        })
        .collect()
}

/// The `fn` report: summary plus a window at the first mismatch, at an offset, or a region's classified diff.
pub fn fn_report(target: &Target, analysis: &Analysis, request: WindowRequest) -> FnReport {
    let summary = summary(target, analysis);
    let mut report = FnReport {
        summary,
        window_title: None,
        window: Vec::new(),
        region_diff: Vec::new(),
    };
    if let Some(index) = request.region {
        if let Some(stats) = analysis.stats.get(index) {
            report.window_title = Some(format!(
                "Region {index}: orig +{:#x}..+{:#x} | recomp +{:#x}..+{:#x}",
                stats.orig_start, stats.orig_end, stats.recomp_start, stats.recomp_end
            ));
            report.region_diff = disasm::classified_diff(
                &analysis.orig.code[stats.orig_start as usize..stats.orig_end as usize],
                &analysis.recomp.code[stats.recomp_start as usize..stats.recomp_end as usize],
            )
            .unwrap_or_else(|err| vec![format!("classified diff failed: {err}")]);
            if report.region_diff.is_empty() {
                report
                    .region_diff
                    .push("(identical instructions)".to_string());
            }
        } else {
            report.window_title = Some(format!(
                "Region {index} does not exist ({} regions)",
                analysis.stats.len()
            ));
        }
        return report;
    }
    let position = match request.offset {
        Some(off) => analysis.position_of(off).map(|p| (p, "Offset")),
        None => analysis.first_mismatch().map(|p| (p, "First mismatch")),
    };
    if let Some(((region, k), what)) = position {
        let o = analysis.regions[region].orig.start + k;
        let at = analysis.orig.insns.get(o).map_or(0, |i| i.off);
        report.window_title = Some(format!(
            "{what} at orig +{at:#x} (region {region}, instruction {k} of the region)"
        ));
        report.window = window_rows(analysis, region, k, request.context);
    }
    report
}

/// The structural audit: call mismatches, stack slots, opcode and constant deltas.
pub fn audit_report(target: &Target, analysis: &Analysis) -> AuditReport {
    let summary = summary(target, analysis);
    let (orig, recomp) = (&analysis.orig, &analysis.recomp);
    let mut call_mismatches = Vec::new();
    for pair in &analysis.alignment.pairs {
        if pair.kind == PairKind::Mismatch {
            let (o, r) = (&orig.calls[pair.orig], &recomp.calls[pair.recomp]);
            call_mismatches.push(CallMismatch {
                orig_index: Some(pair.orig),
                recomp_index: Some(pair.recomp),
                orig_off: Some(o.off),
                recomp_off: Some(r.off),
                orig: Some(o.sig.label()),
                recomp: Some(r.sig.label()),
            });
        }
    }
    for &k in &analysis.alignment.orig_only {
        let o = &orig.calls[k];
        call_mismatches.push(CallMismatch {
            orig_index: Some(k),
            recomp_index: None,
            orig_off: Some(o.off),
            recomp_off: None,
            orig: Some(o.sig.label()),
            recomp: None,
        });
    }
    for &k in &analysis.alignment.recomp_only {
        let r = &recomp.calls[k];
        call_mismatches.push(CallMismatch {
            orig_index: None,
            recomp_index: Some(k),
            orig_off: None,
            recomp_off: Some(r.off),
            orig: None,
            recomp: Some(r.sig.label()),
        });
    }
    call_mismatches.sort_by_key(|m| (m.orig_off.or(m.recomp_off), m.recomp_off));
    let (so, sr) = (stack_slots(&orig.insns), stack_slots(&recomp.insns));
    AuditReport {
        summary,
        call_mismatches,
        slots: SlotReport {
            address_taken: Pair {
                orig: so.address_taken.len(),
                recomp: sr.address_taken.len(),
            },
            address_taken_shared: so.address_taken.intersection(&sr.address_taken).count(),
            accessed: Pair {
                orig: so.accessed.len(),
                recomp: sr.accessed.len(),
            },
            accessed_shared: so.accessed.intersection(&sr.accessed).count(),
        },
        opcodes: opcode_deltas(&orig.insns, &recomp.insns),
        constant_refs: Pair {
            orig: reference_count(&orig.insns),
            recomp: reference_count(&recomp.insns),
        },
        constants: constant_deltas(&orig.insns, &recomp.insns, false),
    }
}
