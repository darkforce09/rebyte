//! Emulator-proof pass for remaining unmatched library targets using 5,000-seed verification.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use rayon::prelude::*;

use super::candidates::Candidate;
use super::match_passes::{MatchPass, MatchedRow};
use super::options::MatchOptions;
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::msvc;
use crate::systems::verify::library_check::{
    LibraryRowEntry, is_eh_funclet, resolve_library_symbols_from, vftable_symbol_matches_class,
};
use crate::systems::verify::{check_types, emulation_check};

fn byte_4grams(code: &[u8]) -> HashSet<u32> {
    if code.len() < 4 {
        return HashSet::new();
    }
    let mut out = HashSet::with_capacity(code.len().min(2048));
    for win in code.windows(4) {
        out.insert(u32::from_le_bytes([win[0], win[1], win[2], win[3]]));
    }
    out
}

fn jaccard_4grams(a: &HashSet<u32>, b: &HashSet<u32>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let inter = small.iter().filter(|g| large.contains(g)).count();
    let union = a.len() + b.len() - inter;
    if union == 0 {
        0.0
    } else {
        inter as f64 / union as f64
    }
}

/// Pass 4 (`--emulate`): checks non-byte-identical vendor functions against open targets
/// using the 5,000-seed 100%-coverage Unicorn emulator (`emulation_check::check`). Uses the exact
/// same [`resolve_library_symbols_from`] map that `rebyte verify` uses so every accepted match
/// is guaranteed to verify cleanly.
#[allow(clippy::too_many_arguments)]
pub(super) fn emulate_remaining_targets(
    image: &Arc<OrigImage>,
    export: &Path,
    cache_dir: &Path,
    targets: &HashMap<u64, (u64, Vec<u8>)>,
    candidates: &[Candidate],
    coffs: &HashMap<String, Arc<ObjectFile>>,
    matched: &mut HashMap<u64, MatchedRow>,
    sym_to_vas: &HashMap<String, HashSet<u64>>,
    known_rows: &mut Vec<LibraryRowEntry>,
    vtables_by_va: &HashMap<u64, String>,
    options: &MatchOptions,
) -> Result<usize, crate::Error> {
    if coffs.is_empty() {
        return Ok(0);
    }
    // Pre-index candidates that belong to compiled `--source-dir` objects (excluding EH funclets).
    let mut source_cands: Vec<(usize, HashSet<u32>)> = Vec::new();
    let mut cands_by_sym: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut cands_by_vftable: HashMap<&str, Vec<usize>> = HashMap::new();
    for (idx, cand) in candidates.iter().enumerate() {
        if !coffs.contains_key(&cand.source_tag) || is_eh_funclet(&cand.symbol) {
            continue;
        }
        source_cands.push((idx, byte_4grams(&cand.code)));
        cands_by_sym
            .entry(cand.symbol.as_str())
            .or_default()
            .push(idx);
        for r in &cand.relocs {
            if r.target_name.starts_with("??_7") {
                cands_by_vftable
                    .entry(r.target_name.as_str())
                    .or_default()
                    .push(idx);
            }
        }
    }
    if source_cands.is_empty() {
        return Ok(0);
    }

    // Build reverse map: target_va -> pinned symbol names from Pass 1/2 call graph.
    let mut pinned_syms_for_va: HashMap<u64, Vec<String>> = HashMap::new();
    for (sym, vas) in sym_to_vas {
        for &va in vas {
            pinned_syms_for_va.entry(va).or_default().push(sym.clone());
        }
    }
    for syms in pinned_syms_for_va.values_mut() {
        syms.sort();
        syms.dedup();
    }

    // Collect open targets within size cap.
    let mut open_addrs: Vec<u64> = targets
        .iter()
        .filter(|(va, (raw_bytes, _))| {
            !matched.contains_key(va) && *raw_bytes <= options.emulate_max_bytes
        })
        .map(|(&va, _)| va)
        .collect();
    open_addrs.sort_unstable();
    if open_addrs.is_empty() {
        return Ok(0);
    }

    // Precompute target 4-grams and referenced data VAs for fast candidate ranking.
    let target_meta: HashMap<u64, (HashSet<u32>, Vec<u64>)> = open_addrs
        .par_iter()
        .map(|&va| {
            let (raw_bytes, trimmed) = &targets[&va];
            let grams = byte_4grams(trimmed);
            let refs = disasm::references(image, va, *raw_bytes as usize).unwrap_or_default();
            (va, (grams, refs))
        })
        .collect();

    let fast_opts = emulation_check::Options {
        runs: 40,
        min_runs: 40,
        min_coverage: 0.0,
        seconds: 2.0,
        strict_float: false,
    };
    let full_opts = emulation_check::Options {
        runs: check_types::RUNS,
        min_runs: check_types::RUNS,
        min_coverage: 1.0,
        seconds: options.emulate_seconds.max(1.0),
        strict_float: false,
    };

    let mut total_added = 0usize;
    let mut tried_pairs: HashSet<(u64, usize)> = HashSet::new();
    let mut undecorated: HashMap<String, String> = HashMap::new();
    let emu_pool = rayon::ThreadPoolBuilder::new()
        .num_threads(options.jobs.clamp(1, 4))
        .build()
        .expect("library emulate pool");

    for _round in 0..2 {
        if rebyte_core::job_context::is_stop_requested() {
            break;
        }
        let used_syms: HashSet<String> = matched.values().map(|m| m.symbol.clone()).collect();
        let remaining: Vec<u64> = open_addrs
            .iter()
            .copied()
            .filter(|va| !matched.contains_key(va))
            .collect();
        if remaining.is_empty() {
            break;
        }

        // Build top candidate shortlist for each remaining target.
        let mut work: Vec<(u64, Vec<usize>)> = Vec::new();
        for va in remaining {
            let (_raw_bytes, trimmed) = &targets[&va];
            let tlen = trimmed.len();
            let (ref tgrams, ref trefs) = target_meta[&va];
            let mut shortlist: Vec<usize> = Vec::new();
            let mut seen_idx: HashSet<usize> = HashSet::new();

            // 1. Call-graph pinned symbols (highest priority).
            if let Some(pinned) = pinned_syms_for_va.get(&va) {
                for sym in pinned {
                    if let Some(idxs) = cands_by_sym.get(sym.as_str()) {
                        for &idx in idxs {
                            if seen_idx.insert(idx) {
                                shortlist.push(idx);
                            }
                        }
                    }
                }
            }

            // 2. Vftable-pinned candidates.
            for rva in trefs {
                if let Some(cls) = vtables_by_va.get(rva) {
                    for (&vft_sym, idxs) in &cands_by_vftable {
                        if vftable_symbol_matches_class(vft_sym, cls) {
                            for &idx in idxs {
                                let clen = candidates[idx].code.len();
                                if clen.abs_diff(tlen) <= tlen.max(48) && seen_idx.insert(idx) {
                                    shortlist.push(idx);
                                }
                            }
                        }
                    }
                }
            }

            // 3. Size + 4-gram similarity (and shared literal bonus) among unmatched symbols.
            let mut scored: Vec<(f64, usize)> = Vec::new();
            let lo = (tlen * 65 / 100).min(tlen.saturating_sub(48));
            let hi = (tlen * 145 / 100).max(tlen + 48);
            for (idx, cgrams) in &source_cands {
                if seen_idx.contains(idx) {
                    continue;
                }
                let cand = &candidates[*idx];
                if used_syms.contains(&cand.symbol) {
                    continue;
                }
                let clen = cand.code.len();
                if clen < lo || clen > hi {
                    continue;
                }
                let mut score = jaccard_4grams(tgrams, cgrams);
                // Bonus if any distinctive literal (>= 6 bytes) matches a referenced address.
                for r in &cand.relocs {
                    if let Some(ref lit) = r.literal
                        && lit.len() >= 6
                        && trefs.iter().any(|&rva| image.bytes_eq(rva, lit))
                    {
                        score += 0.5;
                    }
                }
                if score >= 0.25 {
                    scored.push((score, *idx));
                }
            }
            scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            for (_, idx) in scored.into_iter().take(3) {
                if seen_idx.insert(idx) {
                    shortlist.push(idx);
                }
            }
            shortlist.retain(|&idx| tried_pairs.insert((va, idx)));
            if !shortlist.is_empty() {
                work.push((va, shortlist));
            }
        }
        if work.is_empty() {
            break;
        }

        // Only resolve symbols and demangle names for COFFs referenced by `work`.
        let mut needed_srcs: HashSet<&str> = HashSet::new();
        for (_, shortlist) in &work {
            for &idx in shortlist {
                needed_srcs.insert(candidates[idx].source_tag.as_str());
            }
        }
        let mut new_mangled: Vec<String> = Vec::new();
        for &src in &needed_srcs {
            if let Some(coff) = coffs.get(src) {
                for sym in coff.symbols.iter().flatten() {
                    if sym.name.starts_with('?') && !undecorated.contains_key(&sym.name) {
                        new_mangled.push(sym.name.clone());
                    }
                }
            }
        }
        if !new_mangled.is_empty() {
            new_mangled.sort_unstable();
            new_mangled.dedup();
            undecorated.extend(msvc::demangle(&new_mangled)?);
        }
        let round_symbols: HashMap<String, HashMap<String, u64>> = needed_srcs
            .into_iter()
            .filter_map(|src| {
                coffs.get(src).map(|coff| {
                    (
                        src.to_string(),
                        resolve_library_symbols_from(image, coff, src, known_rows),
                    )
                })
            })
            .collect();

        // Emulate candidate shortlists with bounded outer parallelism (`emulation_check::check` already
        // shards seeds across cores).
        let parent_ctx = rebyte_core::job_context::capture();
        let round_hits: Vec<(u64, MatchedRow)> = emu_pool.install(|| {
            work.par_iter()
                .filter_map(|(va, shortlist)| {
                    rebyte_core::job_context::with_context(parent_ctx.clone(), || {
                        if rebyte_core::job_context::is_stop_requested() {
                            return None;
                        }
                        let (raw_bytes, _) = &targets[va];
                        for &idx in shortlist {
                            if rebyte_core::job_context::is_stop_requested() {
                                return None;
                            }
                            let cand = &candidates[idx];
                            let Some(coff) = coffs.get(&cand.source_tag) else {
                                continue;
                            };
                            let base_symbols = &round_symbols[&cand.source_tag];
                            let filtered_symbols: HashMap<String, u64>;
                            let symbols = if base_symbols.contains_key(&cand.symbol) {
                                let mut cloned = base_symbols.clone();
                                cloned.remove(&cand.symbol);
                                filtered_symbols = cloned;
                                &filtered_symbols
                            } else {
                                base_symbols
                            };
                            let fast = emulation_check::check(
                                coff,
                                image,
                                &emulation_check::Target {
                                    address: *va,
                                    size: *raw_bytes as usize,
                                    decorated: &cand.symbol,
                                    symbols,
                                    undecorated: &undecorated,
                                    export,
                                    cache: None,
                                    options: &fast_opts,
                                    progress: None,
                                },
                            );
                            let Ok(fast_rep) = fast else {
                                continue;
                            };
                            if fast_rep.stopped == "cancelled" {
                                return None;
                            }
                            if fast_rep.verdict == "differs"
                                || fast_rep.verdict == "no-function"
                                || fast_rep.runs == 0
                            {
                                continue;
                            }
                            let full = emulation_check::check(
                                coff,
                                image,
                                &emulation_check::Target {
                                    address: *va,
                                    size: *raw_bytes as usize,
                                    decorated: &cand.symbol,
                                    symbols,
                                    undecorated: &undecorated,
                                    export,
                                    cache: Some(cache_dir),
                                    options: &full_opts,
                                    progress: None,
                                },
                            );
                            if let Ok(rep) = full
                                && rep.verdict == "equivalent"
                                && rep.stopped != check_types::TIME_BUDGET
                                && rep.stopped != "cancelled"
                            {
                                return Some((
                                    *va,
                                    MatchedRow {
                                        source_tag: cand.source_tag.clone(),
                                        symbol: cand.symbol.clone(),
                                        flags: cand.flags.clone(),
                                        bytes: *raw_bytes,
                                        pass: MatchPass::EmulatorProof,
                                    },
                                ));
                            }
                        }
                        None
                    })
                })
                .collect()
        });

        if round_hits.is_empty() {
            break;
        }
        let mut sorted_hits = round_hits;
        sorted_hits.sort_by_key(|(va, _)| *va);
        for (va, hit) in sorted_hits {
            known_rows.push((hit.source_tag.clone(), hit.symbol.clone(), va, hit.bytes));
            matched.insert(va, hit);
            total_added += 1;
        }
    }
    Ok(total_added)
}
