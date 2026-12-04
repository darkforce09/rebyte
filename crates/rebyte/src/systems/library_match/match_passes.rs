//! Multi-pass exact-seed, call-graph propagation, and folded COMDAT/ICF tie-break matching.

use std::collections::{HashMap, HashSet};

use super::candidates::{Candidate, check_candidate_against_target};
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::verify::library_check::is_eh_funclet;

/// Which matching pass proved a library row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MatchPass {
    /// Distinctive byte-identical seed match (`>= min_bytes` non-relocation bytes).
    ExactSeed,
    /// Fixed-point forward/reverse call-graph relocation propagation.
    CallPropagation,
    /// Safe COMDAT/ICF tie-break among folded identical functions.
    FoldedTiebreak,
    /// 5,000-seed 100%-coverage emulator equivalence proof.
    EmulatorProof,
}

/// Matched library metadata assigned to one open target address.
#[derive(Debug, Clone)]
pub(super) struct MatchedRow {
    pub(super) source_tag: String,
    pub(super) symbol: String,
    pub(super) flags: String,
    pub(super) bytes: u64,
    pub(super) pass: MatchPass,
}

/// Runs the exact-seed, call-propagation, and folded-tiebreak passes over `targets` and
/// `candidates`, returning matched rows and the proven `symbol -> orig_vas` map.
pub(super) fn match_candidates_with_proven(
    image: &OrigImage,
    targets: &HashMap<u64, (u64, Vec<u8>)>,
    candidates: &[Candidate],
    min_bytes: usize,
    vtables_by_va: &HashMap<u64, String>,
) -> (HashMap<u64, MatchedRow>, HashMap<String, HashSet<u64>>) {
    let mut by_len: HashMap<usize, Vec<u64>> = HashMap::new();
    for (&addr, (_, trimmed)) in targets {
        by_len.entry(trimmed.len()).or_default().push(addr);
    }
    for addrs in by_len.values_mut() {
        addrs.sort_unstable();
    }

    let mut cands_by_sym: HashMap<&str, Vec<usize>> = HashMap::new();
    for (idx, cand) in candidates.iter().enumerate() {
        cands_by_sym
            .entry(cand.symbol.as_str())
            .or_default()
            .push(idx);
    }

    let mut matched: HashMap<u64, MatchedRow> = HashMap::new();
    let mut sym_to_vas: HashMap<String, HashSet<u64>> = HashMap::new();

    // Exact-seed pass:
    // - >= min_bytes non-relocation code bytes, not an EH funclet (`?dtor$` etc.),
    // - all literal and `??_7` vftable relocations match,
    // - candidate symbol matches at most 1 target address (unless it has 0 unverified
    //   external relocations), and no target address is claimed by 2+ distinct symbols.
    type Proposal = (usize, Vec<(String, u64)>);
    let mut proposals_by_addr: HashMap<u64, Vec<Proposal>> = HashMap::new();
    for (idx, cand) in candidates.iter().enumerate() {
        if cand.non_reloc_bytes < min_bytes || is_eh_funclet(&cand.symbol) {
            continue;
        }
        let Some(addrs) = by_len.get(&cand.code.len()) else {
            continue;
        };
        let mut hits: Vec<(u64, Vec<(String, u64)>)> = Vec::new();
        for &addr in addrs {
            let (_, trimmed) = &targets[&addr];
            if let Some(resolved) =
                check_candidate_against_target(image, cand, addr, trimmed, vtables_by_va)
            {
                hits.push((addr, resolved));
            }
        }
        if hits.is_empty() {
            continue;
        }
        let has_unverified_sym_reloc = cand.relocs.iter().any(|r| {
            r.literal.is_none()
                && !r.target_name.is_empty()
                && r.target_name != "__ImageBase"
                && !r.target_name.starts_with("??_7")
        });
        if hits.len() > 1 && has_unverified_sym_reloc {
            // Ambiguous across multiple target addresses: defer to call_propagation pinning.
            continue;
        }
        for (addr, resolved) in hits {
            proposals_by_addr
                .entry(addr)
                .or_default()
                .push((idx, resolved));
        }
    }

    let mut proposed_addrs: Vec<u64> = proposals_by_addr.keys().copied().collect();
    proposed_addrs.sort_unstable();
    for &addr in &proposed_addrs {
        let props = &proposals_by_addr[&addr];
        let distinct_syms: HashSet<&str> = props
            .iter()
            .map(|(idx, _)| candidates[*idx].symbol.as_str())
            .collect();
        if distinct_syms.len() > 1 {
            // Multiple distinct symbols match with no disambiguating literal/vftable: defer to call_propagation.
            continue;
        }
        let (idx, resolved) = &props[0];
        let cand = &candidates[*idx];
        let (raw_bytes, _) = &targets[&addr];
        matched.insert(
            addr,
            MatchedRow {
                source_tag: cand.source_tag.clone(),
                symbol: cand.symbol.clone(),
                flags: cand.flags.clone(),
                bytes: *raw_bytes,
                pass: MatchPass::ExactSeed,
            },
        );
        sym_to_vas
            .entry(cand.symbol.clone())
            .or_default()
            .insert(addr);
        for (tname, tva) in resolved {
            sym_to_vas.entry(tname.clone()).or_default().insert(*tva);
        }
    }

    // Precompute per-candidate non-vftable, non-__ImageBase symbol reloc names for reverse propagation.
    let rev_reloc_names: Vec<Vec<&str>> = candidates
        .iter()
        .map(|cand| {
            let mut names: Vec<&str> = cand
                .relocs
                .iter()
                .filter(|r| {
                    r.literal.is_none()
                        && r.jump_table.is_none()
                        && !r.target_name.is_empty()
                        && r.target_name != "__ImageBase"
                        && !r.target_name.starts_with("??_7")
                })
                .map(|r| r.target_name.as_str())
                .collect();
            names.sort_unstable();
            names.dedup();
            names
        })
        .collect();

    // Call-propagation pass: fixed-point relocation propagation for smaller helpers, thunks,
    // and deferred exact-seed candidates once proven relocations uniquely pin them.
    for _round in 0..8 {
        let mut added = 0usize;

        // Forward propagation: a proven function referenced `sym` at exact `va`.
        let mut snapshot: Vec<(String, Vec<u64>)> = sym_to_vas
            .iter()
            .map(|(name, vas)| {
                let mut sorted: Vec<u64> = vas.iter().copied().collect();
                sorted.sort_unstable();
                (name.clone(), sorted)
            })
            .collect();
        snapshot.sort_by(|a, b| a.0.cmp(&b.0));
        for (sym_name, vas) in snapshot {
            let Some(cand_indices) = cands_by_sym.get(sym_name.as_str()) else {
                continue;
            };
            for va in vas {
                if matched.contains_key(&va) {
                    continue;
                }
                let Some((raw_bytes, trimmed)) = targets.get(&va) else {
                    continue;
                };
                for &idx in cand_indices {
                    let cand = &candidates[idx];
                    if let Some(resolved) =
                        check_candidate_against_target(image, cand, va, trimmed, vtables_by_va)
                    {
                        matched.insert(
                            va,
                            MatchedRow {
                                source_tag: cand.source_tag.clone(),
                                symbol: cand.symbol.clone(),
                                flags: cand.flags.clone(),
                                bytes: *raw_bytes,
                                pass: MatchPass::CallPropagation,
                            },
                        );
                        sym_to_vas
                            .entry(cand.symbol.clone())
                            .or_default()
                            .insert(va);
                        for (tname, tva) in resolved {
                            sym_to_vas.entry(tname).or_default().insert(tva);
                        }
                        added += 1;
                        break;
                    }
                }
            }
        }

        // Reverse propagation: any remaining candidate whose every non-vftable symbol
        // relocation resolves to an already-proven `(target_name, target_va)` pair.
        let mut rev_by_addr: HashMap<u64, Vec<usize>> = HashMap::new();
        for (idx, cand) in candidates.iter().enumerate() {
            if is_eh_funclet(&cand.symbol) {
                continue;
            }
            let req_names = &rev_reloc_names[idx];
            if req_names.is_empty() || !req_names.iter().all(|&name| sym_to_vas.contains_key(name))
            {
                continue;
            }
            let Some(addrs) = by_len.get(&cand.code.len()) else {
                continue;
            };
            for &addr in addrs {
                if matched.contains_key(&addr) {
                    continue;
                }
                let (_, trimmed) = &targets[&addr];
                let Some(resolved) =
                    check_candidate_against_target(image, cand, addr, trimmed, vtables_by_va)
                else {
                    continue;
                };
                let non_vftable: Vec<&(String, u64)> = resolved
                    .iter()
                    .filter(|(tname, _)| !tname.starts_with("??_7"))
                    .collect();
                if non_vftable.is_empty() {
                    continue;
                }
                let all_proven = non_vftable
                    .iter()
                    .all(|(tname, tva)| sym_to_vas.get(tname).is_some_and(|vas| vas.contains(tva)));
                if all_proven {
                    rev_by_addr.entry(addr).or_default().push(idx);
                }
            }
        }
        let mut rev_addrs: Vec<u64> = rev_by_addr.keys().copied().collect();
        rev_addrs.sort_unstable();
        for addr in rev_addrs {
            let idxs = &rev_by_addr[&addr];
            let distinct: HashSet<&str> = idxs
                .iter()
                .map(|&idx| candidates[idx].symbol.as_str())
                .collect();
            if distinct.len() > 1 {
                continue;
            }
            let cand = &candidates[idxs[0]];
            let (raw_bytes, _) = &targets[&addr];
            matched.insert(
                addr,
                MatchedRow {
                    source_tag: cand.source_tag.clone(),
                    symbol: cand.symbol.clone(),
                    flags: cand.flags.clone(),
                    bytes: *raw_bytes,
                    pass: MatchPass::CallPropagation,
                },
            );
            sym_to_vas
                .entry(cand.symbol.clone())
                .or_default()
                .insert(addr);
            added += 1;
        }

        if added == 0 {
            break;
        }
    }

    // Folded-tiebreak pass: safe COMDAT/ICF tie-break for remaining exact-seed addresses
    // where 2+ distinct symbols matched byte-for-byte with verified literals/vtables/jump-tables.
    // Never runs before call_propagation and never feeds speculative symbols back into it.
    for addr in proposed_addrs {
        if matched.contains_key(&addr) {
            continue;
        }
        let props = &proposals_by_addr[&addr];
        if props.len() < 2 {
            continue;
        }
        let all_leaf_or_verified = props.iter().all(|(idx, _)| {
            !candidates[*idx].relocs.iter().any(|r| {
                r.literal.is_none()
                    && r.jump_table.is_none()
                    && !r.target_name.is_empty()
                    && r.target_name != "__ImageBase"
                    && !r.target_name.starts_with("??_7")
            })
        });
        let shared_cxx_method = {
            let mut prefixes: HashSet<&str> = HashSet::new();
            let mut all_cxx = true;
            for (idx, _) in props {
                let sym = candidates[*idx].symbol.as_str();
                if let Some(rest) = sym.strip_prefix('?')
                    && let Some(end) = rest.find('@')
                    && end > 0
                {
                    prefixes.insert(&rest[..end]);
                } else {
                    all_cxx = false;
                    break;
                }
            }
            all_cxx && prefixes.len() == 1
        };
        if all_leaf_or_verified || shared_cxx_method {
            let (idx, _) = &props[0];
            let cand = &candidates[*idx];
            let (raw_bytes, _) = &targets[&addr];
            matched.insert(
                addr,
                MatchedRow {
                    source_tag: cand.source_tag.clone(),
                    symbol: cand.symbol.clone(),
                    flags: cand.flags.clone(),
                    bytes: *raw_bytes,
                    pass: MatchPass::FoldedTiebreak,
                },
            );
        }
    }

    (matched, sym_to_vas)
}
