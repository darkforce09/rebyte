//! `rebyte claim` command execution (`list`, `free`, `add`, `drop`).

use std::collections::BTreeSet;

use rebyte_core::{job_context, units, workspace as paths};
use rebyte_storage::ClaimRecord as ClaimRow;

use super::inventory::{ClaimOptions, inventory};
use super::inventory_text::{inventory_json, render_inventory};
use super::rules::{conflicts_for_rows, engine_set, same_area_other_bands_rows};
use super::saved_claims::{load, save};

/// Runs `rebyte claim`. Returns the process exit code, matching Python's `main`.
pub fn run(options: &ClaimOptions) -> Result<i32, crate::Error> {
    let (lo, hi) = (options.min_bytes, options.max_bytes);
    if hi <= lo {
        job_context::emit_stdout(format!(
            "error: invalid byte range [{lo}, {hi}): require 0 <= min_bytes < max_bytes"
        ));
        return Ok(1);
    }

    if options.action == "list" || options.action == "free" {
        let inv = inventory(lo, hi)?;
        if options.json {
            job_context::emit_stdout(inventory_json(&inv, options.action == "free")?);
            return Ok(0);
        }
        let rendered = render_inventory(&inv, options.action == "free", options.target_functions);
        if let Some(body) = rendered.strip_suffix('\n') {
            job_context::emit_stdout(body);
        } else if !rendered.is_empty() {
            job_context::emit_stdout(rendered);
        }
        return Ok(0);
    }

    let root = paths::root()?;
    let raw = options.owner.clone().unwrap_or_default();
    let owner = if raw.is_empty() {
        paths::owner_for(&root)
    } else {
        raw
    }
    .trim()
    .to_string();
    if owner.is_empty() {
        job_context::emit_stdout(
            "error: no owner specified; run `rebyte setup --owner <NAME>` (stored in `.rebyte/config/config.json`) or pass `--owner NAME`",
        );
        return Ok(2);
    }
    if options.areas.is_empty() {
        job_context::emit_stdout(format!(
            "error: `claim {}` requires at least one area name (or `all-engine`)",
            options.action
        ));
        return Ok(1);
    }

    let all = units::areas()?;
    for area in &options.areas {
        if area != "all-engine" && area != "*" && !all.contains(area) {
            job_context::emit_stdout(format!("error: unknown area `{area}`"));
            return Ok(1);
        }
    }

    let mut rows = load()?;
    let engine = engine_set(&all);
    if options.action == "add" {
        let mut clashes = Vec::new();
        for area in &options.areas {
            clashes.extend(conflicts_for_rows(&owner, area, lo, hi, &rows, &engine));
        }
        if !clashes.is_empty() && !options.force {
            job_context::emit_stdout("CONFLICT — overlapping claim(s) already held:");
            for clash in &clashes {
                job_context::emit_stdout(format!(
                    "  - {} holds {} [{}, {}) B ({}: {})",
                    clash.owner,
                    clash.area,
                    clash.min_bytes,
                    clash.max_bytes,
                    clash.status,
                    clash.note
                ));
            }
            return Ok(3);
        }
        let mut warnings = Vec::new();
        for area in &options.areas {
            warnings.extend(same_area_other_bands_rows(
                &owner, area, lo, hi, &rows, &engine,
            ));
        }
        for warn in warnings.iter().take(5) {
            job_context::emit_stdout(format!(
                "note: {} is actively working {} [{}, {}) B — concurrent edits to the same class `.h`/`.cpp` can conflict on merge unless one band merges first.",
                warn.owner, warn.area, warn.min_bytes, warn.max_bytes
            ));
        }
        for area in &options.areas {
            rows.retain(|row| {
                !(row.owner.eq_ignore_ascii_case(&owner)
                    && row.area == *area
                    && row.min_bytes == lo
                    && row.max_bytes == hi)
            });
            rows.push(ClaimRow {
                owner: owner.clone(),
                area: area.clone(),
                min_bytes: lo,
                max_bytes: hi,
                status: options.status.clone(),
                note: options.note.clone(),
            });
        }
        save(&rows)?;
        let summary = format!("Claim {} [{lo}, {hi}) B: {owner}", options.areas.join(", "));
        job_context::emit_stdout(&summary);
        return Ok(0);
    }

    if options.action == "drop" {
        let before = rows.len();
        let targets: BTreeSet<&str> = options.areas.iter().map(String::as_str).collect();
        rows.retain(|row| {
            !(row.owner.eq_ignore_ascii_case(&owner)
                && targets.contains(row.area.as_str())
                && row.min_bytes == lo
                && row.max_bytes == hi)
        });
        save(&rows)?;
        let removed = before - rows.len();
        let summary = format!(
            "Release claim {} [{lo}, {hi}) B: {owner} ({removed} removed)",
            options.areas.join(", ")
        );
        job_context::emit_stdout(&summary);
        return Ok(0);
    }

    Ok(1)
}
