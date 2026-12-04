//! Human-readable table and JSON rendering for `rebyte claim list` and `rebyte claim free`.

use rebyte_core::{number_text::commas, units};

use super::inventory::{AreaEntry, Inventory};

/// Renders the `claim list` / `claim free` table exactly like Python's `_print_inventory`.
pub fn render_inventory(inv: &Inventory, only_free: bool, target_fns: Option<u64>) -> String {
    let mut out = String::new();
    let [lo, hi] = inv.band;
    let want = target_fns.unwrap_or(0);
    if !only_free {
        let me = if inv.owner.is_empty() {
            "(unset — run `rebyte setup --owner <NAME>`)".to_string()
        } else {
            inv.owner.clone()
        };
        out.push_str(&format!(
            "Machine owner: {me} | Inspecting band: [{lo}, {hi}) B\n\n"
        ));
        out.push_str("=== 1. CLAIMED RANGES ===\n");
        out.push_str(&format!(
            "{:<10}  {:<16}  {:<14}  {:<10}  Note\n",
            "Owner", "Area", "Band (B)", "Status"
        ));
        out.push_str(&format!("{}\n", "-".repeat(76)));
        for row in &inv.claims {
            let band = format!("[{}, {})", row.min_bytes, row.max_bytes);
            out.push_str(&format!(
                "{:<10}  {:<16}  {:<14}  {:<10}  {}\n",
                row.owner, row.area, band, row.status, row.note
            ));
        }
        out.push('\n');
    }

    let unclaimed: Vec<&AreaEntry> = inv
        .areas
        .iter()
        .filter(|entry| entry.category == "engine" && entry.unclaimed_open > 0)
        .collect();
    let fully_claimed: Vec<&AreaEntry> = inv
        .areas
        .iter()
        .filter(|entry| entry.category == "engine" && entry.unclaimed_open == 0)
        .collect();
    let section = if only_free {
        "UNCLAIMED"
    } else {
        "2. UNCLAIMED"
    };
    out.push_str(&format!(
        "=== {section} ENGINE AREAS IN [{lo}, {hi}) B ({} areas, {} unclaimed open functions) ===\n",
        unclaimed.len(),
        commas(inv.unclaimed_engine_functions)
    ));
    out.push_str(&format!(
        "{:<18}  {:>14}  {:>6}  {:>7}  Existing Band Claims on Area\n",
        "Area", "Unclaimed Open", "Done", "Total"
    ));
    out.push_str(&format!("{}\n", "-".repeat(82)));
    let mut picked: Vec<&str> = Vec::new();
    let mut picked_fns = 0u64;
    for entry in &unclaimed {
        let bands = if entry.claimed_bands.is_empty() {
            "(completely unclaimed)".to_string()
        } else {
            entry.claimed_bands.join(", ")
        };
        out.push_str(&format!(
            "{:<18}  {:>14}  {:>6}  {:>7}  {bands}\n",
            entry.area,
            commas(entry.unclaimed_open),
            commas(entry.done),
            commas(entry.total_in_band)
        ));
        if want > 0 && picked_fns < want && entry.claimed_bands.is_empty() {
            picked.push(&entry.area);
            picked_fns += entry.unclaimed_open;
        }
    }

    if !only_free && !fully_claimed.is_empty() {
        let summary = fully_claimed
            .iter()
            .map(|entry| {
                let holders = entry.holders.join(",");
                format!(
                    "{} ({})",
                    entry.area,
                    if holders.is_empty() { "done" } else { &holders }
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(
            "\nFully claimed / done engine areas in [{lo}, {hi}) B ({}): {summary}\n",
            fully_claimed.len()
        ));
        let mut library_areas = units::library_areas();
        library_areas.sort();
        out.push_str(&format!(
            "Skipped Track L1/L2 library areas ({}): {}\n",
            library_areas.len(),
            library_areas.join(", ")
        ));
    }

    if want > 0 && !picked.is_empty() {
        out.push_str(&format!(
            "\nSuggested unclaimed batch (~{} open functions in [{lo}, {hi}) B, {} areas):\n",
            commas(picked_fns),
            picked.len()
        ));
        out.push_str(&format!(
            "  rebyte claim add {} --min-bytes {lo} --max-bytes {hi} --pull --commit --push\n",
            picked.join(" ")
        ));
    }
    out
}

/// Serializes the inventory exactly like Python's `json.dumps(inv, indent=2)`.
/// `free` filters the areas to unclaimed engine areas (totals stay global).
pub fn inventory_json(inv: &Inventory, only_free: bool) -> Result<String, crate::Error> {
    let mut view = inv.clone();
    if only_free {
        view.areas
            .retain(|entry| entry.category == "engine" && entry.unclaimed_open > 0);
    }
    serde_json::to_string_pretty(&view).map_err(|error| crate::Error::Service(error.to_string()))
}
