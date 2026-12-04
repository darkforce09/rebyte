//! Iterative Tarjan strongly connected component (SCC) decomposition and topological level
//! condensation over the global unfinished call graph.

use std::collections::{BTreeSet, HashMap, HashSet};

/// Condensed SCC metadata computed over the set of active (`open` / `review`) call-graph nodes.
#[derive(Debug, Default)]
pub struct CondensedGraph {
    /// Function VA -> deterministic 0-based SCC identifier.
    pub scc_of: HashMap<u64, u32>,
    /// Number of member functions in each SCC (`scc_sizes[scc_id]`).
    pub scc_sizes: Vec<u32>,
    /// Topological level of each SCC (`0` = global leaf / leaf cycle; `1 + max(callee_level)`).
    pub scc_level: Vec<u32>,
    /// Function VA -> count of distinct unfinished callees outside its own SCC.
    pub unfinished_deps: HashMap<u64, u32>,
    /// Function VA -> count of distinct unfinished callers directly depending on this function.
    pub unblocks_count: HashMap<u64, u32>,
}

/// Computes strongly connected components, topological DAG levels, cross-SCC dependency counts,
/// and direct caller unblock counts for `active_nodes` using an iterative Tarjan traversal.
pub fn condense_call_graph(
    active_nodes: &[u64],
    callees: &HashMap<u64, BTreeSet<u64>>,
) -> CondensedGraph {
    let mut nodes: Vec<u64> = active_nodes.to_vec();
    nodes.sort_unstable();
    nodes.dedup();
    let active_set: HashSet<u64> = nodes.iter().copied().collect();

    // Build filtered sorted adjacency lists inside `active_set` (excluding self-loops).
    let mut adj: HashMap<u64, Vec<u64>> = HashMap::with_capacity(nodes.len());
    let mut unblocks_count: HashMap<u64, u32> = HashMap::with_capacity(nodes.len());
    for &u in &nodes {
        let mut outs = Vec::new();
        if let Some(targets) = callees.get(&u) {
            for &v in targets {
                if v != u && active_set.contains(&v) {
                    outs.push(v);
                    *unblocks_count.entry(v).or_default() += 1;
                }
            }
        }
        adj.insert(u, outs);
    }

    // Iterative Tarjan SCC algorithm (avoids stack overflow on deep call chains).
    let mut index_counter = 0u32;
    let mut index_of: HashMap<u64, u32> = HashMap::with_capacity(nodes.len());
    let mut lowlink_of: HashMap<u64, u32> = HashMap::with_capacity(nodes.len());
    let mut on_stack: HashSet<u64> = HashSet::with_capacity(nodes.len());
    let mut tarjan_stack: Vec<u64> = Vec::new();
    let mut sccs: Vec<Vec<u64>> = Vec::new();

    struct Frame {
        node: u64,
        next_edge: usize,
    }

    let mut call_stack: Vec<Frame> = Vec::new();
    for &start in &nodes {
        if index_of.contains_key(&start) {
            continue;
        }
        index_of.insert(start, index_counter);
        lowlink_of.insert(start, index_counter);
        index_counter += 1;
        tarjan_stack.push(start);
        on_stack.insert(start);
        call_stack.push(Frame {
            node: start,
            next_edge: 0,
        });

        while let Some(frame) = call_stack.last_mut() {
            let u = frame.node;
            let edge_idx = frame.next_edge;
            let next_v = adj.get(&u).and_then(|list| list.get(edge_idx)).copied();
            if let Some(v) = next_v {
                frame.next_edge += 1;
                if let std::collections::hash_map::Entry::Vacant(e) = index_of.entry(v) {
                    e.insert(index_counter);
                    lowlink_of.insert(v, index_counter);
                    index_counter += 1;
                    tarjan_stack.push(v);
                    on_stack.insert(v);
                    call_stack.push(Frame {
                        node: v,
                        next_edge: 0,
                    });
                } else if on_stack.contains(&v) {
                    let v_idx = index_of[&v];
                    let u_low = lowlink_of.get_mut(&u).expect("u lowlink");
                    if v_idx < *u_low {
                        *u_low = v_idx;
                    }
                }
            } else {
                call_stack.pop();
                let u_low = lowlink_of[&u];
                if let Some(parent) = call_stack.last() {
                    let p_low = lowlink_of.get_mut(&parent.node).expect("parent lowlink");
                    if u_low < *p_low {
                        *p_low = u_low;
                    }
                }
                if u_low == index_of[&u] {
                    let mut comp = Vec::new();
                    while let Some(w) = tarjan_stack.pop() {
                        on_stack.remove(&w);
                        comp.push(w);
                        if w == u {
                            break;
                        }
                    }
                    comp.sort_unstable();
                    sccs.push(comp);
                }
            }
        }
    }

    // Tarjan emits SCCs in reverse topological order (sinks/leaves FIRST!).
    let mut scc_of: HashMap<u64, u32> = HashMap::with_capacity(nodes.len());
    let mut scc_sizes: Vec<u32> = Vec::with_capacity(sccs.len());
    for (idx, comp) in sccs.iter().enumerate() {
        let id = idx as u32;
        scc_sizes.push(comp.len() as u32);
        for &va in comp {
            scc_of.insert(va, id);
        }
    }

    // Compute cross-SCC unfinished dependency count and condensed topological level.
    let mut scc_level = vec![0u32; sccs.len()];
    let mut unfinished_deps: HashMap<u64, u32> = HashMap::with_capacity(nodes.len());
    for (scc_idx, comp) in sccs.iter().enumerate() {
        let mut max_dep_level: Option<u32> = None;
        for &u in comp {
            let mut ext_deps = 0u32;
            if let Some(outs) = adj.get(&u) {
                for &v in outs {
                    let v_scc = scc_of[&v] as usize;
                    if v_scc != scc_idx {
                        ext_deps += 1;
                        let dep_lvl = scc_level[v_scc];
                        max_dep_level = Some(max_dep_level.map_or(dep_lvl, |m| m.max(dep_lvl)));
                    }
                }
            }
            unfinished_deps.insert(u, ext_deps);
        }
        if let Some(dep_lvl) = max_dep_level {
            scc_level[scc_idx] = dep_lvl + 1;
        }
    }

    CondensedGraph {
        scc_of,
        scc_sizes,
        scc_level,
        unfinished_deps,
        unblocks_count,
    }
}
