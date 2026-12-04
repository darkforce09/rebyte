//! Implements `waive list`: prints signed waivers and audits unit files for unsigned waivers.

use std::collections::{HashMap, HashSet};

use super::super::ledger::{format_addr_list, load_ledger, unit_key};
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Lists signed waivers and audits the units for unsigned waiver cells, exiting `1` if any
/// unsigned waivers are found.
pub fn list_cmd(json: bool) -> Result<i32, crate::Error> {
    let root = paths::root()?;
    let entries = load_ledger(&root)?;
    let mut signed_map: HashMap<(u64, String), Vec<HashSet<u64>>> = HashMap::new();
    for e in &entries {
        signed_map
            .entry((e.address, e.unit.clone()))
            .or_default()
            .push(e.instructions.iter().copied().collect());
    }

    let mut unsigned: Vec<(String, u64, String)> = Vec::new();
    for unit in recipe::units(None)? {
        let ukey = unit_key(&unit);
        for row in &unit.rows {
            if row.waiver.is_empty() {
                continue;
            }
            let end = row.address.saturating_add(row.bytes);
            let in_bounds = row.waiver.iter().all(|&a| a >= row.address && a < end);
            let covered = in_bounds
                && signed_map
                    .get(&(row.address, ukey.clone()))
                    .is_some_and(|sets| {
                        sets.iter().any(|signed_set| {
                            signed_set.iter().all(|&a| a >= row.address && a < end)
                                && row.waiver.iter().all(|a| signed_set.contains(a))
                        })
                    });
            if !covered {
                unsigned.push((ukey.clone(), row.address, format_addr_list(&row.waiver)));
            }
        }
    }

    if json {
        let payload = serde_json::json!({
            "waivers": entries,
            "unsigned": unsigned.iter().map(|(u, a, w)| {
                serde_json::json!({"unit": u, "address": format!("{a:#x}"), "waiver": w})
            }).collect::<Vec<_>>(),
        });
        rebyte_core::job_context::emit_stdout(
            serde_json::to_string_pretty(&payload).unwrap_or_default(),
        );
    } else {
        if entries.is_empty() {
            rebyte_core::job_context::emit_stdout("no signed waivers");
        } else {
            for e in &entries {
                rebyte_core::job_context::emit_stdout(format!(
                    "{:#x}  {:28}  {}  [{} {}]  {}",
                    e.address,
                    e.unit,
                    format_addr_list(&e.instructions),
                    e.signer,
                    e.date,
                    e.reason
                ));
            }
            rebyte_core::job_context::emit_stdout(format!("{} signed waiver(s)", entries.len()));
        }
        for (u, a, w) in &unsigned {
            rebyte_core::job_context::emit_stdout(format!("UNSIGNED waiver in {u} {a:#x}: {w}"));
        }
    }
    Ok(i32::from(!unsigned.is_empty()))
}
