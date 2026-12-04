//! `rebyte c2 sched`: the list scheduler's dependence DAG and issue order, per scheduled block.
//!
//! Hooks: `SchComputeStaticPriority` (new DAG: walks the node list for order indexes),
//! `SchmdDepIsBreakable` (one edge: source node, target node, kind), `SchRemoveFromReadyList`
//! (a node issues: priorities, earliest cycle, the model inputs and its tuple's opcode name) and
//! `SchSelectInstrs` (the current cycle). Each row shows a node's order index, static and dynamic
//! priority, earliest and issue cycle, the instruction it became, and its predecessors with `m`
//! for memory-ordering edges and `r` for register dependences.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use serde::Serialize;

use crate::Error;
use crate::engines::binary::disasm;
use crate::engines::c2trace::layout::{scheduler, tables};
use crate::engines::c2trace::log::{Event, EventKind};
use crate::systems::c2_tools::tracer::Probe;

/// The scheduler probe.
pub fn probe() -> Result<Probe, Error> {
    let issue = format!(
        "rcx,rcx>2:0x58,rcx>4:0x48,rcx>4:0x4c,rcx>4:0x50,rcx>2:0x56,rcx>2:0x5c,rcx>1:0x61,rcx>0x38>4:8~{:x}$",
        tables::OPCODE_NAME
    );
    Probe::new(
        "sched",
        &[
            (
                scheduler::COMPUTE_STATIC_PRIORITY,
                0,
                "rcx>0,rcx>0*4096:0:q0:q0x58",
            ),
            (scheduler::DEP_IS_BREAKABLE, 0, "rbx,rcx>0x18,rcx>0x20"),
            (scheduler::REMOVE_FROM_READY_LIST, 0, &issue),
            (scheduler::SELECT_INSTRS, 0, "rcx"),
        ],
    )
}

/// One issued node.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Issue {
    /// Order index (original tuple order).
    pub order: u16,
    /// Static priority.
    pub static_priority: u32,
    /// Dynamic priority when issued.
    pub dynamic_priority: u32,
    /// Earliest cycle.
    pub earliest: u32,
    /// Cycle it issued in.
    pub cycle: u32,
    /// Critical-path height.
    pub height: u16,
    /// Successor count.
    pub successors: u16,
    /// Priority flag byte.
    pub flags: u8,
    /// Opcode name of the node's tuple.
    pub opcode: String,
}

/// One dependence edge, as order indexes.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Edge {
    /// Source node order index.
    pub from: u16,
    /// Target node order index.
    pub to: u16,
    /// Edge kind bits.
    pub kind: u32,
}

/// One scheduled DAG (one block).
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Graph {
    /// Nodes in issue order.
    pub issues: Vec<Issue>,
    /// Edges, in the order the scheduler visited them.
    pub edges: Vec<Edge>,
}

/// Decodes the probe's events into graphs.
pub fn parse(events: &[Event]) -> Vec<Graph> {
    let mut graphs: Vec<(HashMap<u64, u16>, Graph)> = Vec::new();
    let mut cycle = 0u32;
    for event in events.iter().filter(|e| e.kind == EventKind::Entry) {
        let value = |i: usize| event.value(i).as_u64().unwrap_or(0);
        match event.hook {
            0 => {
                let mut address = value(0);
                let mut orders = HashMap::new();
                for pair in event.value(1).items().chunks(2) {
                    if let [Some(next), Some(order)] = pair {
                        orders.insert(address, (*order & 0xffff) as u16);
                        address = *next;
                    }
                }
                graphs.push((orders, Graph::default()));
            }
            1 => {
                if let Some((orders, graph)) = graphs.last_mut()
                    && let (Some(&from), Some(&to)) = (orders.get(&value(0)), orders.get(&value(1)))
                {
                    graph.edges.push(Edge {
                        from,
                        to,
                        kind: value(2) as u32,
                    });
                }
            }
            2 => {
                if let Some((orders, graph)) = graphs.last_mut() {
                    let order = orders
                        .get(&value(0))
                        .copied()
                        .unwrap_or((value(1) & 0xffff) as u16);
                    graph.issues.push(Issue {
                        order,
                        static_priority: value(2) as u32,
                        dynamic_priority: value(3) as u32,
                        earliest: value(4) as u32,
                        cycle,
                        height: value(5) as u16,
                        successors: value(6) as u16,
                        flags: value(7) as u8,
                        opcode: event.value(8).as_str().unwrap_or("?").to_string(),
                    });
                }
            }
            3 => cycle = value(0) as u32,
            _ => {}
        }
    }
    graphs.into_iter().map(|(_, graph)| graph).collect()
}

/// An instruction of the traced function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instruction {
    /// Byte offset in the function.
    pub offset: u32,
    /// Mnemonic.
    pub mnemonic: String,
    /// Full text.
    pub text: String,
}

/// Disassembles the traced function's code.
pub fn instructions(code: &[u8]) -> Result<Vec<Instruction>, Error> {
    disasm::with_engine(|engine| {
        Ok(engine
            .disasm_all(code, 0)?
            .iter()
            .map(|insn| {
                let mnemonic = insn.mnemonic().unwrap_or("").to_string();
                let text = format!("{mnemonic} {}", insn.op_str().unwrap_or(""))
                    .trim_end()
                    .to_string();
                Instruction {
                    offset: insn.address() as u32,
                    mnemonic,
                    text,
                }
            })
            .collect())
    })
}

/// Index of the instruction where the graph's issue order best matches the emitted mnemonics,
/// with the number of matching nodes.
pub fn align(graph: &Graph, code: &[Instruction]) -> Option<(usize, usize)> {
    let wanted: Vec<String> = graph
        .issues
        .iter()
        .map(|issue| issue.opcode.to_ascii_lowercase())
        .collect();
    if wanted.is_empty() || code.len() < wanted.len() {
        return None;
    }
    let mut best: Option<(usize, usize)> = None;
    for start in 0..=code.len() - wanted.len() {
        let score = wanted
            .iter()
            .zip(&code[start..])
            .filter(|(op, insn)| **op == insn.mnemonic)
            .count();
        if best.is_none_or(|(_, top)| score > top) {
            best = Some((start, score));
        }
    }
    best
}

/// Predecessors of each node, as `(order, memory?)` sorted like the original report.
fn predecessors(graph: &Graph) -> BTreeMap<u16, Vec<(u16, bool)>> {
    let mut out: BTreeMap<u16, Vec<(u16, bool)>> = BTreeMap::new();
    for edge in &graph.edges {
        out.entry(edge.to)
            .or_default()
            .push((edge.from, scheduler::is_memory_edge(edge.kind)));
    }
    for list in out.values_mut() {
        list.sort_unstable();
    }
    out
}

/// The table rows of one graph (by order index), mapping issue positions to `code` from `start`.
pub fn render_graph(graph: &Graph, code: &[Instruction], start: Option<usize>) -> String {
    let preds = predecessors(graph);
    let text_at: HashMap<u16, &str> = graph
        .issues
        .iter()
        .enumerate()
        .map(|(position, issue)| {
            let text = start
                .and_then(|s| code.get(s + position))
                .map_or(issue.opcode.as_str(), |insn| insn.text.as_str());
            (issue.order, text)
        })
        .collect();
    let mut rows: Vec<&Issue> = graph.issues.iter().collect();
    rows.sort_by_key(|issue| issue.order);
    let mut out = String::new();
    let mut formula_misses = Vec::new();
    for issue in rows {
        let pred_text: Vec<String> = preds
            .get(&issue.order)
            .map(|list| {
                list.iter()
                    .map(|(from, memory)| format!("{from}{}", if *memory { 'm' } else { 'r' }))
                    .collect()
            })
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "{:3} st={:6x} dyn={:8x} est={:3} cyc={:3} {:40} <- {}",
            issue.order,
            issue.static_priority,
            issue.dynamic_priority,
            issue.earliest,
            issue.cycle,
            text_at.get(&issue.order).copied().unwrap_or("?"),
            pred_text.join(" ")
        );
        if scheduler::static_priority(issue.flags, issue.height, issue.successors)
            != issue.static_priority
        {
            formula_misses.push(issue.order.to_string());
        }
    }
    if !formula_misses.is_empty() {
        let _ = writeln!(
            out,
            "# static priority differs from the 14.43 formula for nodes {}",
            formula_misses.join(" ")
        );
    }
    out
}

/// The whole report: every graph with a header, or only graph `only` (rows alone).
pub fn render(
    graphs: &[Graph],
    code: &[Instruction],
    only: Option<usize>,
) -> Result<String, Error> {
    let mut out = String::new();
    let selected: Vec<(usize, &Graph)> = match only {
        Some(index) => vec![(
            index,
            graphs.get(index).ok_or_else(|| {
                Error::Service(format!(
                    "graph {index} does not exist ({} graphs traced)",
                    graphs.len()
                ))
            })?,
        )],
        None => graphs.iter().enumerate().collect(),
    };
    for (index, graph) in selected {
        let alignment = align(graph, code);
        let start = alignment.map(|(start, _)| start);
        if only.is_none() {
            let cycles = graph.issues.iter().map(|i| i.cycle).max().unwrap_or(0);
            let place = match (alignment, start.and_then(|s| code.get(s))) {
                (Some((_, score)), Some(insn)) => format!(
                    "block at +{:x} ({score}/{} mnemonics align)",
                    insn.offset,
                    graph.issues.len()
                ),
                _ => "block not located".to_string(),
            };
            let _ = writeln!(
                out,
                "# graph {index}: {} nodes, last issue cycle {cycles}, {place}",
                graph.issues.len()
            );
        }
        out.push_str(&render_graph(graph, code, start));
    }
    Ok(out)
}
