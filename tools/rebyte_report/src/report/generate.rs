//! Command body for `rebyte-report`, validating counts and writing the four status SVGs.

use std::collections::BTreeMap;
use std::path::Path;

use rebyte_core::project::{self, ProjectConfig};
use rebyte_core::{db_access, units};

use super::checks::{ListedItem, build_lists, check_lists};
use super::counts::{Counts, count};
use crate::svg;

/// Draws the four status pictures into `dir` under `root`. Returns the exit code.
pub(crate) fn run(root: &Path, dir: &Path) -> Result<i32, String> {
    let manifest = project::load_for(root).map_err(|e| e.to_string())?;
    let (db, wt) = db_access::open_ro_fresh(root).map_err(|e| e.to_string())?;
    let docs = db
        .units()
        .load_all_docs(&wt, None)
        .map_err(|e| e.to_string())?;
    let units_list: Vec<units::UnitFile> = docs.into_iter().map(units::from_unit_doc).collect();
    let claims = db.claims().list(&wt).map_err(|e| e.to_string())?;

    let mut problems = Vec::new();
    let counts = count(&units_list);
    check_lists(&counts, &manifest, &mut problems);
    if !problems.is_empty() {
        eprintln!("status pictures not drawn:\n  {}", problems.join("\n  "));
        return Ok(1);
    }
    let (areas, libraries) = build_lists(&manifest, &claims);
    let out_dir = if dir.is_absolute() {
        dir.to_path_buf()
    } else {
        root.join(dir)
    };
    std::fs::create_dir_all(&out_dir)
        .map_err(|e| format!("creating directory {}: {e}", out_dir.display()))?;
    write_pictures(&out_dir, &manifest, &counts, &areas, &libraries)?;
    Ok(0)
}

pub(crate) fn write_pictures(
    dir: &Path,
    manifest: &ProjectConfig,
    counts: &BTreeMap<String, Counts>,
    areas: &[ListedItem],
    libraries: &[ListedItem],
) -> Result<(), String> {
    use svg::{commas, percent};
    let done_functions: u64 = counts.values().map(Counts::done).sum();
    let total_functions: u64 = counts.values().map(Counts::total).sum();
    let done_bytes: u64 = counts.values().map(|counts| counts.bytes_done).sum();
    let total_bytes: u64 = counts.values().map(|counts| counts.bytes_total).sum();
    let finished_areas = areas
        .iter()
        .filter(|item| counts[item.name.as_str()].finished())
        .count();
    let title = if manifest.project.display_title.is_empty() {
        manifest.project.name.as_str()
    } else {
        manifest.project.display_title.as_str()
    };
    svg::draw_badges(
        &dir.join("status-badges.svg"),
        title,
        &manifest.report.subtitle,
        &[
            (
                "functions",
                format!(
                    "{} / {} done · {}",
                    commas(done_functions),
                    commas(total_functions),
                    percent(done_functions, total_functions)
                ),
            ),
            (
                "bytes",
                format!(
                    "{} / {} done · {}",
                    commas(done_bytes),
                    commas(total_bytes),
                    percent(done_bytes, total_bytes)
                ),
            ),
            (
                "engine areas",
                format!("{finished_areas} / {} finished", areas.len()),
            ),
        ],
    )?;
    let checklist: Vec<svg::ChecklistRow> = areas
        .iter()
        .map(|item| {
            let counts = &counts[item.name.as_str()];
            svg::ChecklistRow {
                name: &item.name,
                layer: &item.layer,
                claim: &item.claim,
                buckets: counts.buckets(),
                bytes_done: counts.bytes_done,
                bytes_total: counts.bytes_total,
            }
        })
        .collect();
    svg::draw_checklist(&dir.join("status-checklist.svg"), &checklist)?;
    let libs: Vec<svg::LibraryRow> = libraries
        .iter()
        .map(|item| {
            let counts = &counts[item.name.as_str()];
            svg::LibraryRow {
                name: &item.name,
                method: &item.method,
                claim: &item.claim,
                done: counts.done(),
                total: counts.total(),
            }
        })
        .collect();
    svg::draw_libraries(
        &dir.join("status-libraries.svg"),
        &libs,
        &manifest.report.libraries_footnote,
    )?;
    let treemap: Vec<svg::TreemapArea> = areas
        .iter()
        .map(|item| svg::TreemapArea {
            name: &item.name,
            buckets: counts[item.name.as_str()].buckets(),
        })
        .collect();
    svg::draw_treemap(&dir.join("status-treemap.svg"), &treemap)
}
