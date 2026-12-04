//! CFG + call/loop/EH/pseudo-C region partitioner for large functions (`>= 2,000 B`).
//!
//! Splits large functions into `3..=8` structural macro-regions (prologue/guards, main loops,
//! switch dispatchers, call-spine phases, EH cleanups, epilogue) and emits a `# Region
//! Decomposition Map` with `HOLE_0x<off>` skeleton placeholders for warm multi-turn splitting.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind, Register};

use super::eh_skeleton::parse_eh_func_info;
use crate::engines::binary::orig_image::OrigImage;

/// Minimum function byte size at which region-skeleton partitioning activates automatically.
pub const REGION_SKELETON_MIN_BYTES: usize = 2_000;

/// Structural role assigned to one macro-region of a large function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionKind {
    /// Entry prologue, parameter validation, and early-return guards.
    PrologueGuards,
    /// Region containing one or more loop back-edges.
    MainLoop,
    /// Region containing an indirect jump / switch table dispatch.
    SwitchDispatch,
    /// Straight-line / branching call-spine phase.
    CallPhase,
    /// Region matching MSVC C++ EH cleanup or try-block state transitions.
    EhCleanup,
    /// Final cleanup / tail return epilogue.
    Epilogue,
}

impl RegionKind {
    /// Human-readable label shown in `# Region Decomposition Map`.
    pub fn label(self) -> &'static str {
        match self {
            Self::PrologueGuards => "prologue / guards",
            Self::MainLoop => "main loop",
            Self::SwitchDispatch => "switch dispatch",
            Self::CallPhase => "call phase",
            Self::EhCleanup => "EH / RAII cleanup",
            Self::Epilogue => "epilogue",
        }
    }
}

/// One structural macro-region in a [`RegionPlan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionSlice {
    /// 1-based region number.
    pub index: usize,
    /// Placeholder identifier (`HOLE_0x<hex_off>`).
    pub hole_id: String,
    pub kind: RegionKind,
    pub start_off: u64,
    pub end_off: u64,
    pub start_va: u64,
    pub end_va: u64,
    pub insn_count: usize,
    pub callees: Vec<u64>,
    pub field_offsets: Vec<i64>,
    pub loop_count: usize,
    pub switch_count: usize,
    pub eh_states: Vec<i32>,
    pub pseudo_hint: String,
}

/// Complete `3..=8`-region structural skeleton plan for one large function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionPlan {
    pub function_va: u64,
    pub function_size: usize,
    pub regions: Vec<RegionSlice>,
}

impl RegionPlan {
    /// Renders `# Region Decomposition Map` plus a compact C++ `HOLE_0x<off>` skeleton outline.
    pub fn render_markdown(&self, annotate_callee: impl Fn(u64) -> Option<String>) -> String {
        let mut out = format!(
            "# Region Decomposition Map\nFunction `FUN_{:x}` ({} B) partitioned into {} structural regions:",
            self.function_va,
            self.function_size,
            self.regions.len()
        );
        for r in &self.regions {
            let mut tags = vec![r.kind.label().to_string()];
            if r.loop_count > 0 {
                tags.push(format!("loops={}", r.loop_count));
            }
            if r.switch_count > 0 {
                tags.push(format!("switches={}", r.switch_count));
            }
            if !r.eh_states.is_empty() {
                let st: Vec<_> = r.eh_states.iter().map(ToString::to_string).collect();
                tags.push(format!("eh_states=[{}]", st.join(",")));
            }
            let _ = write!(
                out,
                "\n- **Region {} (`{}`)** `+{:#x}..+{:#x}` ({} B, {} insns) [{}]",
                r.index,
                r.hole_id,
                r.start_off,
                r.end_off,
                r.end_off.saturating_sub(r.start_off),
                r.insn_count,
                tags.join(", ")
            );
            if !r.callees.is_empty() {
                let names: Vec<_> = r
                    .callees
                    .iter()
                    .take(4)
                    .map(|&va| match annotate_callee(va) {
                        Some(note) => format!("`FUN_{va:x}` ({note})"),
                        None => format!("`FUN_{va:x}`"),
                    })
                    .collect();
                let _ = write!(out, "; calls: {}", names.join(", "));
                if r.callees.len() > 4 {
                    let _ = write!(out, ", +{} more", r.callees.len() - 4);
                }
            }
            if !r.field_offsets.is_empty() {
                let f: Vec<_> = r
                    .field_offsets
                    .iter()
                    .take(6)
                    .map(|o| format!("+{o:#x}"))
                    .collect();
                let _ = write!(out, "; fields: {}", f.join(", "));
            }
            if !r.pseudo_hint.is_empty() {
                let _ = write!(out, "; cue: `{}`", r.pseudo_hint);
            }
        }
        out
    }

    /// Returns the list of `HOLE_0x...` identifiers for regions after the initial prefix (`2..`).
    pub fn deferred_holes(&self) -> Vec<String> {
        self.regions
            .iter()
            .skip(2)
            .map(|r| r.hole_id.clone())
            .collect()
    }
}

struct InsnFact {
    off: u64,
    end_off: u64,
    is_ret: bool,
    is_switch: bool,
    is_back_edge: bool,
    back_edge_target: Option<u64>,
    external_call: Option<u64>,
    field_off: Option<i64>,
}

fn target_region_count(size: usize) -> usize {
    match size {
        0..3_000 => 4,
        3_000..6_000 => 5,
        6_000..12_000 => 6,
        12_000..24_000 => 7,
        _ => 8,
    }
}

fn clip_cue(s: &str) -> String {
    let clean = s.trim().replace('`', "'");
    if clean.len() <= 72 {
        clean
    } else {
        format!("{}...", &clean[..72])
    }
}

fn pick_pseudo_cue(pseudo_c: &str, callees: &[u64], region_idx: usize, total: usize) -> String {
    if pseudo_c.trim().is_empty() {
        return String::new();
    }
    for &va in callees {
        let needle = format!("FUN_{va:x}");
        if let Some(line) = pseudo_c.lines().find(|l| l.contains(&needle)) {
            return clip_cue(line);
        }
    }
    let code_lines: Vec<&str> = pseudo_c
        .lines()
        .map(str::trim)
        .filter(|l| {
            !l.is_empty() && !l.starts_with("//") && !l.starts_with("/*") && *l != "{" && *l != "}"
        })
        .collect();
    if code_lines.is_empty() || total == 0 {
        return String::new();
    }
    let idx = (region_idx * code_lines.len() / total).min(code_lines.len() - 1);
    clip_cue(code_lines[idx])
}

/// Partitions `(address, size)` into `3..=8` structural regions when `size >= REGION_SKELETON_MIN_BYTES`.
pub fn partition_regions(
    orig: &OrigImage,
    address: u64,
    size: usize,
    pseudo_c: &str,
) -> Option<RegionPlan> {
    partition_regions_with_min(orig, address, size, pseudo_c, REGION_SKELETON_MIN_BYTES)
}

/// Like [`partition_regions`], with an explicit minimum byte threshold (used by unit tests).
pub fn partition_regions_with_min(
    orig: &OrigImage,
    address: u64,
    size: usize,
    pseudo_c: &str,
    min_bytes: usize,
) -> Option<RegionPlan> {
    if size < min_bytes || size == 0 {
        return None;
    }
    let bytes = orig.read(address, size.min(65_536));
    let fn_end = address.saturating_add(bytes.len() as u64);
    let mut decoder = Decoder::with_ip(64, &bytes, address, DecoderOptions::NONE);
    let mut facts = Vec::new();
    let mut leaders: BTreeSet<u64> = BTreeSet::from([0u64]);
    let mut loop_spans: Vec<(u64, u64)> = Vec::new();

    while decoder.can_decode() {
        let insn = decoder.decode();
        if insn.is_invalid() {
            break;
        }
        let ip = insn.ip();
        let off = ip.saturating_sub(address);
        let end_off = insn.next_ip().saturating_sub(address);
        let m = insn.mnemonic();
        let is_ret = m == Mnemonic::Ret;
        let is_switch = m == Mnemonic::Jmp
            && insn.op_count() >= 1
            && matches!(insn.op0_kind(), OpKind::Register | OpKind::Memory);
        let (mut is_back_edge, mut back_edge_target, mut external_call) = (false, None, None);
        let mut is_term = is_ret || is_switch;

        if m == Mnemonic::Call && insn.is_call_near() {
            let tgt = insn.near_branch_target();
            if tgt < address || tgt >= fn_end {
                external_call = Some(tgt);
            }
        } else if (m == Mnemonic::Jmp && insn.is_jmp_short_or_near()) || insn.is_jcc_short_or_near()
        {
            let tgt = insn.near_branch_target();
            is_term = true;
            if tgt >= address && tgt < fn_end {
                let toff = tgt - address;
                leaders.insert(toff);
                if tgt < ip {
                    is_back_edge = true;
                    back_edge_target = Some(toff);
                    loop_spans.push((toff, end_off));
                }
            } else if m == Mnemonic::Jmp {
                external_call = Some(tgt);
            }
        }
        if (is_term || external_call.is_some()) && end_off < bytes.len() as u64 {
            leaders.insert(end_off);
        }

        const FIELD_REGS: &[Register] = &[
            Register::RCX,
            Register::RDX,
            Register::RBX,
            Register::RSI,
            Register::RDI,
            Register::R12,
            Register::R13,
            Register::R14,
            Register::R15,
        ];
        let is_field_base = FIELD_REGS.contains(&insn.memory_base());
        let field_off = (0..insn.op_count()).find_map(|op_idx| {
            (insn.op_kind(op_idx) == OpKind::Memory && is_field_base)
                .then_some(insn.memory_displacement64() as i64)
                .filter(|d| (0..=0x4000).contains(d))
        });

        facts.push(InsnFact {
            off,
            end_off,
            is_ret,
            is_switch,
            is_back_edge,
            back_edge_target,
            external_call,
            field_off,
        });
    }

    if facts.len() < 6 {
        return None;
    }
    let eh_info = parse_eh_func_info(orig, address);
    if let Some(ref eh) = eh_info {
        for ip_entry in &eh.ip_to_state {
            if ip_entry.pc_va >= address && ip_entry.pc_va < fn_end {
                leaders.insert(ip_entry.pc_va - address);
            }
        }
    }

    let total_end = facts
        .last()
        .map(|f| f.end_off)
        .unwrap_or(bytes.len() as u64);
    let desired = target_region_count(bytes.len()).clamp(3, 8);
    let cuts: Vec<u64> = leaders
        .into_iter()
        .filter(|&o| o > 0 && o < total_end)
        .collect();
    let chosen_cuts = select_region_cuts(&facts, &cuts, &loop_spans, total_end, desired);
    if chosen_cuts.len() < 2 {
        return None;
    }

    let mut bounds = Vec::with_capacity(chosen_cuts.len() + 1);
    let mut start = 0u64;
    for cut in chosen_cuts.into_iter().chain(std::iter::once(total_end)) {
        if cut > start {
            bounds.push((start, cut));
            start = cut;
        }
    }
    if bounds.len() < 3 {
        return None;
    }

    let total_regions = bounds.len();
    let regions = bounds
        .into_iter()
        .enumerate()
        .map(|(idx, (lo, hi))| {
            summarize_region(
                address,
                &facts,
                eh_info.as_deref(),
                pseudo_c,
                idx,
                total_regions,
                lo,
                hi,
            )
        })
        .collect();
    Some(RegionPlan {
        function_va: address,
        function_size: bytes.len(),
        regions,
    })
}

fn select_region_cuts(
    facts: &[InsnFact],
    candidate_cuts: &[u64],
    loop_spans: &[(u64, u64)],
    total_end: u64,
    desired: usize,
) -> Vec<u64> {
    let mut chosen = Vec::with_capacity(desired - 1);
    for k in 1..desired {
        let ideal = (total_end * k as u64) / desired as u64;
        let min_prev = chosen.last().copied().unwrap_or(0);
        if let Some(cut) = candidate_cuts
            .iter()
            .copied()
            .filter(|&c| c > min_prev)
            .min_by_key(|&c| {
                let inside_tight = loop_spans
                    .iter()
                    .any(|&(h, l)| c > h && c < l && l.saturating_sub(h) <= 256);
                let is_edge = loop_spans.iter().any(|&(h, l)| c == h || c == l);
                c.abs_diff(ideal)
                    .saturating_add(if inside_tight { 192 } else { 0 })
                    .saturating_sub(if is_edge { 48 } else { 0 })
            })
        {
            chosen.push(cut);
        }
    }
    if chosen.len() < 2 {
        chosen.clear();
        let fallback_n = desired.min(facts.len() / 2).max(3);
        for k in 1..fallback_n {
            let off = facts[(facts.len() * k) / fallback_n].off;
            if off > chosen.last().copied().unwrap_or(0) && off < total_end {
                chosen.push(off);
            }
        }
    }
    chosen
}

#[allow(clippy::too_many_arguments)]
fn summarize_region(
    address: u64,
    facts: &[InsnFact],
    eh_info: Option<&super::eh_skeleton::EhFuncInfo>,
    pseudo_c: &str,
    idx: usize,
    total_regions: usize,
    lo: u64,
    hi: u64,
) -> RegionSlice {
    let (mut insn_count, mut loop_count, mut switch_count, mut has_ret) = (0, 0, 0, false);
    let (mut callees, mut seen, mut fields) = (Vec::new(), BTreeSet::new(), BTreeSet::new());
    for f in facts.iter().filter(|f| f.off >= lo && f.off < hi) {
        insn_count += 1;
        has_ret |= f.is_ret;
        if f.is_back_edge || f.back_edge_target.is_some_and(|t| t >= lo && t < hi) {
            loop_count += 1;
        }
        switch_count += usize::from(f.is_switch);
        if let Some(tgt) = f.external_call
            && seen.insert(tgt)
        {
            callees.push(tgt);
        }
        if let Some(disp) = f.field_off {
            fields.insert(disp);
        }
    }
    let mut eh_states = Vec::new();
    if let Some(eh) = eh_info {
        for ip_st in &eh.ip_to_state {
            let rel = ip_st.pc_va.saturating_sub(address);
            if rel >= lo && rel < hi && !eh_states.contains(&ip_st.state) {
                eh_states.push(ip_st.state);
            }
        }
    }
    let kind = if idx == 0 {
        RegionKind::PrologueGuards
    } else if idx + 1 == total_regions && has_ret {
        RegionKind::Epilogue
    } else if switch_count > 0 {
        RegionKind::SwitchDispatch
    } else if loop_count > 0 {
        RegionKind::MainLoop
    } else if !eh_states.is_empty() && callees.len() <= 2 {
        RegionKind::EhCleanup
    } else if idx + 1 == total_regions {
        RegionKind::Epilogue
    } else {
        RegionKind::CallPhase
    };
    let pseudo_hint = pick_pseudo_cue(pseudo_c, &callees, idx, total_regions);
    RegionSlice {
        index: idx + 1,
        hole_id: format!("HOLE_0x{lo:x}"),
        kind,
        start_off: lo,
        end_off: hi,
        start_va: address.saturating_add(lo),
        end_va: address.saturating_add(hi),
        insn_count,
        callees,
        field_offsets: fields.into_iter().collect(),
        loop_count,
        switch_count,
        eh_states,
        pseudo_hint,
    }
}

/// Renders `# Region Decomposition Map` for `(address, size)` when `size >= REGION_SKELETON_MIN_BYTES`.
pub fn build_region_skeleton_map(
    orig: &OrigImage,
    address: u64,
    size: usize,
    pseudo_c: &str,
    annotate_callee: impl Fn(u64) -> Option<String>,
) -> String {
    partition_regions(orig, address, size, pseudo_c)
        .map(|plan| plan.render_markdown(annotate_callee))
        .unwrap_or_default()
}
