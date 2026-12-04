//! Ordering of a unit's hits and re-writing of accepted generated functions that declare a hit.
//!
//! A generated function declares each function it calls with a generic signature. When the
//! callee is defined in the same file with its real signature, the object holds two names for
//! one address and the overload guard rejects it. So a callee is written before its callers,
//! and a caller the generator accepted earlier is written again, after the callee, where
//! [`render_block`](super::render_block::render_block) calls the callee through its own
//! declaration.

use std::collections::{HashMap, HashSet};

use super::super::{GeneratedFn, MAX_RECOGNIZE_BYTES, recognize_decoded};
use super::decoded_insn::{self, fn_name};
use super::render_block::{defines_free_function, mentions_symbol};
use crate::engines::binary::orig_image::OrigImage;
use rebyte_core::source_sections;
use rebyte_core::units as recipe;

/// One recognised function: `(address, bytes, generated_fn)`.
pub(in crate::systems::pattern_generator) type Hit = (u64, u64, GeneratedFn);

/// Orders `hits` so that a function another hit declares comes before that hit. Hits that
/// declare each other in a cycle keep their given order.
pub(in crate::systems::pattern_generator) fn targets_first(hits: Vec<Hit>) -> Vec<Hit> {
    let names: HashSet<String> = hits.iter().map(|(addr, _, _)| fn_name(*addr)).collect();
    let mut placed: HashSet<String> = HashSet::new();
    let mut pending = hits;
    let mut ordered = Vec::with_capacity(pending.len());
    while !pending.is_empty() {
        let (ready, waiting): (Vec<Hit>, Vec<Hit>) =
            pending.into_iter().partition(|(addr, _, generated)| {
                let own = fn_name(*addr);
                generated.decls.iter().all(|ext| {
                    ext.symbol == own
                        || !names.contains(&ext.symbol)
                        || placed.contains(&ext.symbol)
                })
            });
        if ready.is_empty() {
            ordered.extend(waiting);
            break;
        }
        placed.extend(ready.iter().map(|(addr, _, _)| fn_name(*addr)));
        ordered.extend(ready);
        pending = waiting;
    }
    ordered
}

/// Recognises an accepted generated function of `unit` again from the game's bytes, so it can
/// be rendered again. `None` for a function `mine` says the running owner may not write.
fn recognised_again(
    image: &OrigImage,
    row: &recipe::UnitFunction,
    mine: &dyn Fn(u64) -> bool,
) -> Option<GeneratedFn> {
    if row.state != recipe::FunctionState::Generated
        || row.bytes == 0
        || row.bytes > MAX_RECOGNIZE_BYTES
        || !mine(row.bytes)
    {
        return None;
    }
    let insns = decoded_insn::decode(image, row.address, row.bytes as usize)?;
    recognize_decoded(image, row.address, &insns)
}

/// The unit's accepted generated functions whose section in `source` still declares, with the
/// generator's generic signature, a function that `source` defines at file scope.
pub(super) fn stale_callers(
    image: &OrigImage,
    unit: &recipe::UnitFile,
    source: &str,
    mine: &dyn Fn(u64) -> bool,
) -> Vec<Hit> {
    let sections: HashMap<u64, String> = source_sections::parse_cpp_sections(source)
        .into_iter()
        .collect();
    let mut found = Vec::new();
    for row in &unit.rows {
        let Some(section) = sections.get(&row.address) else {
            continue;
        };
        if !section.contains("FUN_") {
            continue;
        }
        let Some(generated) = recognised_again(image, row, mine) else {
            continue;
        };
        if generated
            .decls
            .iter()
            .any(|ext| section.contains(&ext.decl) && defines_free_function(source, &ext.symbol))
        {
            found.push((row.address, row.bytes, generated));
        }
    }
    found
}

/// The unit's accepted generated functions whose section in `source` declares one of `hits`.
/// Each is recognised again from the game's bytes, so it can be rendered after its target.
pub(super) fn dependents(
    image: &OrigImage,
    unit: &recipe::UnitFile,
    source: &str,
    hits: &[Hit],
    mine: &dyn Fn(u64) -> bool,
) -> Vec<Hit> {
    let targets: HashSet<String> = hits.iter().map(|(addr, _, _)| fn_name(*addr)).collect();
    let staged: HashSet<u64> = hits.iter().map(|(addr, _, _)| *addr).collect();
    let sections: HashMap<u64, String> = source_sections::parse_cpp_sections(source)
        .into_iter()
        .collect();
    let mut found = Vec::new();
    for row in &unit.rows {
        if staged.contains(&row.address) {
            continue;
        }
        let Some(section) = sections.get(&row.address) else {
            continue;
        };
        if !targets.iter().any(|name| mentions_symbol(section, name)) {
            continue;
        }
        let Some(generated) = recognised_again(image, row, mine) else {
            continue;
        };
        if generated
            .decls
            .iter()
            .any(|ext| targets.contains(&ext.symbol))
        {
            found.push((row.address, row.bytes, generated));
        }
    }
    found
}

/// Returns `source` without the `// ---- 0x<addr>` sections of `addrs`.
pub(in crate::systems::pattern_generator) fn without_sections(
    source: &str,
    addrs: &HashSet<u64>,
) -> String {
    let source = source.replace("\r\n", "\n");
    let mut kept: Vec<&str> = Vec::new();
    let mut dropping = false;
    for line in source.lines() {
        if let Some(hex) = line.trim().strip_prefix("// ---- 0x") {
            dropping = u64::from_str_radix(hex.trim(), 16).is_ok_and(|addr| addrs.contains(&addr));
        }
        if !dropping {
            kept.push(line);
        }
    }
    let mut text = kept.join("\n").trim_end().to_string();
    text.push('\n');
    text
}
