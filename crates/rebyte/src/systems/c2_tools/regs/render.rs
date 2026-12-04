//! Text form of the allocator report.

use std::collections::HashMap;
use std::fmt::Write as _;

use regex::RegexBuilder;

use super::{Allocation, Candidate};
use crate::Error;

/// One candidate line.
pub fn candidate_line(c: &Candidate) -> String {
    let mut regs: String = c
        .regions
        .iter()
        .map(|r| {
            format!(
                "{}[{}..{}]{}",
                r.reg,
                r.alloc_first,
                r.alloc_last,
                if r.full { "" } else { "*" }
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    if regs.is_empty() {
        regs = if c.folded > 0 {
            "FOLDED"
        } else if c.flags & 4 != 0 {
            "MEM/SPILLED"
        } else {
            "NONE"
        }
        .to_string();
    }
    let mut extra = Vec::new();
    if !c.def_op.is_empty() {
        extra.push(format!(
            "def={}(k{},{})",
            c.def_op, c.def_src_kind, c.def_src_name
        ));
    }
    if !c.pref.is_empty() {
        extra.push(format!("pref={}", c.pref));
    }
    if let Some(f) = c.foldable {
        extra.push(format!("foldable={f}"));
    }
    if let Some(r) = c.can_recalc {
        extra.push(format!("recalc={r}"));
    }
    if let Some(r) = c.recalc1.first() {
        extra.push(format!(
            "r1(ben={},cost={},net={},P={})",
            r.benefit,
            r.cost,
            r.benefit - r.cost,
            r.reg
        ));
    }
    if let Some(r) = c.recalc2.first() {
        extra.push(format!(
            "r2(ben={},cost={},lw={},dw={},P={})",
            r.benefit, r.cost, r.weight_a, r.weight_b, r.reg
        ));
    }
    if c.folded > 0 {
        extra.push(format!("FOLDEDx{}", c.folded));
    }
    format!(
        "#{:3} idx={:4} {} {:28} prio={:8} [{:4}..{:4}] d={:2} u={:2} -> {:32} {}",
        c.order,
        c.index,
        if c.is_int { "INT" } else { "XMM" },
        c.name,
        c.priority,
        c.first,
        c.last,
        c.defs.len(),
        c.uses.len(),
        regs,
        extra.join(" ")
    )
}

/// Python-style list text (`['a', 'b']`), the form the spill and DDS lines use.
pub fn list_text(items: &[String]) -> String {
    let quoted: Vec<String> = items.iter().map(|item| format!("'{item}'")).collect();
    format!("[{}]", quoted.join(", "))
}

fn is_constant(c: &Candidate) -> bool {
    let literal = c.def_src_name.contains("__real") || c.def_src_name.contains("__xmm");
    let float_def = !c.is_int
        && (c.foldable == Some(1)
            || c.folded > 0
            || matches!(c.def_op.as_str(), "movss" | "movsd" | "movaps" | "movups"));
    (literal || float_def) && (literal || c.uses.len() >= 4 || c.folded > 0)
}

fn spill_section(a: &Allocation, out: &mut String) {
    let mut order: Vec<String> = Vec::new();
    let mut totals: HashMap<String, (usize, usize, Vec<String>)> = HashMap::new();
    for spill in a
        .spills
        .iter()
        .filter(|s| s.store)
        .chain(a.spills.iter().filter(|s| !s.store))
    {
        let entry = totals.entry(spill.name.clone()).or_insert_with(|| {
            order.push(spill.name.clone());
            (0, 0, Vec::new())
        });
        if spill.store {
            entry.0 += 1;
        } else {
            entry.1 += 1;
        }
        if !entry.2.contains(&spill.reg) {
            entry.2.push(spill.reg.clone());
        }
    }
    order.sort_by_key(|name| std::cmp::Reverse(totals[name].0 + totals[name].1));
    for name in order {
        let (stores, loads, mut regs) = totals[&name].clone();
        regs.sort();
        let info = a
            .candidates
            .iter()
            .find(|c| c.name == name)
            .map(|c| {
                format!(
                    " (prio={} [{}..{}] def={} {})",
                    c.priority, c.first, c.last, c.def_op, c.def_src_name
                )
            })
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "  {name:28} stores={stores:2} loads={loads:2} regs={}{info}",
            list_text(&regs)
        );
    }
}

/// The report. `all` lists every candidate; `grep` lists the candidate lines matching it
/// (case-insensitive); otherwise constants, spills, and the long-lived XMM and integer globals.
pub fn render(
    a: &Allocation,
    function: &str,
    all: bool,
    grep: Option<&str>,
) -> Result<String, Error> {
    let stores = a.spills.iter().filter(|s| s.store).count();
    let mut out = format!(
        "\n=== NColor Summary for {function}: {} candidates, {stores} cand-stores, {} cand-loads ===\n",
        a.candidates.len(),
        a.spills.len() - stores
    );
    if all || grep.is_some() {
        let regex = grep
            .map(|g| RegexBuilder::new(g).case_insensitive(true).build())
            .transpose()
            .map_err(|error| Error::Service(format!("bad --grep: {error}")))?;
        for c in &a.candidates {
            let line = candidate_line(c);
            if regex.as_ref().is_none_or(|r| r.is_match(&line)) {
                out.push_str(&line);
                out.push('\n');
            }
        }
        return Ok(out);
    }
    out.push_str(
        "\n--- Constant / float-literal candidates (__real@, __xmm@, foldable XMM defs) ---\n",
    );
    for c in a.candidates.iter().filter(|c| is_constant(c)) {
        let _ = writeln!(out, "  {}", candidate_line(c));
    }
    out.push_str("\n--- Spilled candidates (NColMdInsertCandStore / Load) ---\n");
    spill_section(a, &mut out);
    out.push_str("\n--- XMM global candidates (span > 30 tuples, first 40) ---\n");
    for c in a
        .candidates
        .iter()
        .filter(|c| !c.is_int && c.last - c.first > 30)
        .take(40)
    {
        let _ = writeln!(out, "  {}", candidate_line(c));
    }
    out.push_str("\n--- Integer global candidates (span > 30 tuples, first 30) ---\n");
    for c in a
        .candidates
        .iter()
        .filter(|c| c.is_int && c.last - c.first > 30)
        .take(30)
    {
        let _ = writeln!(out, "  {}", candidate_line(c));
    }
    Ok(out)
}
