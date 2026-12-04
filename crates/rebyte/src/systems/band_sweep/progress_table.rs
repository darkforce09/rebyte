//! Size-band progress snapshot collection and table rendering for `rebyte sweep list`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use rebyte_core::job_context::emit_stdout;
use rebyte_core::number_text;
use rebyte_core::project;
use rebyte_core::size_bands::estimate_band_usd;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;
use rebyte_storage::FunctionState;

use super::skipped_functions::{engine_areas_from_db, skipped_addresses_with_db};
use crate::Error;

/// Progress counters for one function-size band.
#[derive(Debug, Clone, Default)]
pub struct BandStats {
    pub id: String,
    pub band: String,
    pub desc: String,
    pub all_engine: bool,
    pub open: u64,
    pub done: u64,
    pub identical: u64,
    pub equivalent: u64,
    pub review: u64,
    pub parked: u64,
    pub new_headers: u64,
    pub lo: u64,
    pub hi: u64,
    pub est_usd: f64,
    pub pct: f64,
}

/// Sweep progress snapshot across size bands and areas for `rebyte sweep list`.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub checkout: String,
    pub stopped: String,
    pub overall_identical: u64,
    pub overall_equivalent: u64,
    pub overall_review: u64,
    pub overall_parked: u64,
    pub overall_open: u64,
    pub overall_total: u64,
    pub phases: Vec<BandStats>,
    pub engine_areas: usize,
}

/// Collects the snapshot `rebyte sweep list` prints.
pub fn collect_snapshot() -> Result<Snapshot, Error> {
    let root = paths::root()?;
    let main_root = paths::main_checkout(&root);
    let db_path = rebyte_core::db_access::db_path_for(&root);
    let (db, wt) = rebyte_core::db_access::open_ro_fresh(&root)?;
    let docs = db.units().load_all_docs(&wt, None)?;
    let eng_areas = engine_areas_from_db(&root, &db, &wt)?;
    let skipped = skipped_addresses_with_db(&db_path, &db, &wt, &eng_areas, Some(&docs))?;
    let checkout_root = if wt != "main" && root == main_root {
        paths::resolve_worktree_checkout(&main_root, &wt).unwrap_or_else(|_| root.clone())
    } else {
        root.clone()
    };
    let mut snap = collect_snapshot_in(&docs, &checkout_root, &main_root, &eng_areas, &skipped)?;
    if snap.checkout == "main" && wt != "main" {
        snap.checkout = wt;
    }
    Ok(snap)
}

pub(super) fn collect_snapshot_in(
    docs: &[rebyte_storage::UnitDoc],
    checkout_root: &Path,
    main_root: &Path,
    eng_areas: &BTreeSet<String>,
    skipped: &BTreeSet<u64>,
) -> Result<Snapshot, Error> {
    let manifest = project::load_for_or_default(checkout_root);
    let configured_bands = &manifest.size_bands.bands;
    let mut bands: BTreeMap<String, BandStats> = BTreeMap::new();
    for band in configured_bands {
        bands.insert(
            band.id.clone(),
            BandStats {
                id: band.id.clone(),
                band: format!("[{}, {})", band.min_bytes, band.max_bytes),
                desc: band.description.clone(),
                all_engine: band.all_engine,
                lo: band.min_bytes,
                hi: band.max_bytes,
                ..BandStats::default()
            },
        );
    }
    let include_root = paths::engine_include_dir(checkout_root);
    let mut seen_scoped_hdr: BTreeMap<&str, HashSet<(&str, &str)>> = BTreeMap::new();
    let mut seen_all_eng_hdr: HashSet<(&str, &str)> = HashSet::new();
    let (mut identical, mut equivalent, mut review, mut parked, mut open, mut total) =
        (0, 0, 0, 0, 0, 0);
    for doc in docs {
        let area = doc.area.as_str();
        let stem = doc.stem.as_str();
        let in_eng = eng_areas.contains(area);
        let needs_header = !stem.starts_with(recipe::FREE)
            && !include_root.join(area).join(format!("{stem}.h")).exists();
        for row in &doc.rows {
            let addr = row.address;
            let sz = row.bytes;
            total += 1;
            match row.state {
                FunctionState::Identical => identical += 1,
                FunctionState::Equivalent | FunctionState::Generated | FunctionState::Library => {
                    equivalent += 1;
                }
                FunctionState::Review => review += 1,
                FunctionState::Parked => parked += 1,
                FunctionState::Open => open += 1,
            }
            if skipped.contains(&addr) || sz >= 1000 {
                continue;
            }
            for band in configured_bands.iter().filter(|b| !b.all_engine) {
                if band.min_bytes <= sz
                    && sz < band.max_bytes
                    && band.includes_area_btree(area, eng_areas)
                    && let Some(bs) = bands.get_mut(band.id.as_str())
                {
                    let seen = seen_scoped_hdr.entry(band.id.as_str()).or_default();
                    count_band_row(bs, seen, (area, stem), needs_header, row.state);
                }
            }
            if in_eng {
                for band in configured_bands.iter().filter(|b| b.all_engine) {
                    if band.min_bytes <= sz && sz < band.max_bytes {
                        if let Some(bs) = bands.get_mut(band.id.as_str()) {
                            count_band_row(
                                bs,
                                &mut seen_all_eng_hdr,
                                (area, stem),
                                needs_header,
                                row.state,
                            );
                        }
                        break;
                    }
                }
            }
        }
    }
    let mut phases_out = Vec::new();
    for band in configured_bands {
        if let Some(bs) = bands.get_mut(band.id.as_str()) {
            bs.est_usd = (estimate_band_usd(bs.open, bs.new_headers, band.min_bytes) * 100.0)
                .round()
                / 100.0;
            let tot = bs.open + bs.done;
            bs.pct = if tot > 0 {
                (100.0 * bs.done as f64 / tot as f64 * 100.0).round() / 100.0
            } else {
                100.0
            };
            phases_out.push(bs.clone());
        }
    }
    let pool_notes: Vec<String> = crate::runtime::quota_outage::list_caller_pool_outages()
        .into_iter()
        .map(|(pool, reason)| {
            let first = reason.lines().next().unwrap_or("").trim();
            format!("[{pool}] {}", number_text::head(first, 80))
        })
        .collect();
    let stopped_banner = number_text::head(&pool_notes.join("; "), 160).to_string();
    Ok(Snapshot {
        checkout: if checkout_root != main_root {
            checkout_root
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "main".to_string())
        } else {
            "main".to_string()
        },
        stopped: stopped_banner,
        overall_identical: identical,
        overall_equivalent: equivalent,
        overall_review: review,
        overall_parked: parked,
        overall_open: open,
        overall_total: total,
        phases: phases_out,
        engine_areas: eng_areas.len(),
    })
}

fn count_band_row<'a>(
    bs: &mut BandStats,
    seen_hdr: &mut HashSet<(&'a str, &'a str)>,
    unit_key: (&'a str, &'a str),
    needs_header: bool,
    state: FunctionState,
) {
    match state {
        FunctionState::Open => {
            bs.open += 1;
            if needs_header && seen_hdr.insert(unit_key) {
                bs.new_headers += 1;
            }
        }
        FunctionState::Parked => {
            bs.parked += 1;
        }
        FunctionState::Identical => {
            bs.done += 1;
            bs.identical += 1;
        }
        FunctionState::Equivalent | FunctionState::Generated | FunctionState::Library => {
            bs.done += 1;
            bs.equivalent += 1;
        }
        FunctionState::Review => {
            bs.done += 1;
            bs.review += 1;
        }
    }
}

/// Renders the `rebyte sweep list` table.
pub fn render_table(snapshot: &Snapshot) -> String {
    let skip = recipe::skip_sweep_areas();
    let skip_list: Vec<&str> = skip.iter().map(String::as_str).collect();
    let mut out = format!(
        "Active checkout: {} | Engine sweep scope: {} areas (skipping {}: {})\n\n",
        snapshot.checkout,
        snapshot.engine_areas,
        skip.len(),
        skip_list.join(", ")
    );
    out += &format!(
        "{:10}  {:11}  {:>7}  {:>8}  {:>6}  {:>8}  {:>9}  Description\n",
        "Phase", "Band (B)", "Open", "Done/Rev", "Pct", "New Hdrs", "Est. USD"
    );
    out += &format!("{}\n", "-".repeat(104));
    let (mut tot_open, mut tot_done, mut tot_hdrs) = (0, 0, 0);
    let mut tot_usd = 0.0;
    for bs in &snapshot.phases {
        if bs.all_engine {
            tot_open += bs.open;
            tot_done += bs.done;
            tot_hdrs += bs.new_headers;
            tot_usd += bs.est_usd;
        }
        out += &format!(
            "{:10}  {:11}  {:>7}  {:>8}  {:5.1}%  {:>8}  ${:8.2}  {}\n",
            bs.id,
            bs.band,
            number_text::commas(bs.open),
            number_text::commas(bs.done),
            bs.pct,
            number_text::commas(bs.new_headers),
            bs.est_usd,
            bs.desc
        );
    }
    let tot_pct = if tot_open + tot_done > 0 {
        100.0 * tot_done as f64 / (tot_open + tot_done) as f64
    } else {
        100.0
    };
    out += &format!("{}\n", "-".repeat(104));
    out += &format!(
        "{:10}  {:11}  {:>7}  {:>8}  {:5.1}%  {:>8}  ${:8.2}  All {} engine areas < 1,000 B\n",
        "P2 TOTAL",
        "[0, 1000)",
        number_text::commas(tot_open),
        number_text::commas(tot_done),
        tot_pct,
        number_text::commas(tot_hdrs),
        tot_usd,
        snapshot.engine_areas
    );
    out
}

/// Prints the `rebyte sweep list` table.
pub fn show_table() -> Result<i32, Error> {
    let snapshot = collect_snapshot()?;
    let out = render_table(&snapshot);
    if let Some(body) = out.strip_suffix('\n') {
        emit_stdout(body);
    } else if !out.is_empty() {
        emit_stdout(out);
    }
    Ok(0)
}
