//! Size-band definitions, compound sweep groups, and contributor cost estimation
//! loaded from the project configuration and shared by the band sweep and UI data.

use std::path::Path;

use crate::resources::project;
pub use crate::resources::project::{SizeBand, SizeBandGroup};

/// Returns the ordered size bands configured for the active checkout.
pub fn size_bands() -> Vec<SizeBand> {
    project::active().size_bands.bands.clone()
}

/// Returns the ordered size bands configured for `root`.
pub fn size_bands_for(root: &Path) -> Vec<SizeBand> {
    project::load_for_or_default(root).size_bands.bands.clone()
}

/// Returns the ordered size-band ids configured for the active checkout.
pub fn size_band_ids() -> Vec<String> {
    project::active()
        .size_bands
        .bands
        .iter()
        .map(|band| band.id.clone())
        .collect()
}

/// Returns the compound sweep groups configured for the active checkout.
pub fn size_band_groups() -> Vec<SizeBandGroup> {
    project::active().size_bands.groups.clone()
}

/// Finds a size-band definition by id configured for the active checkout.
pub fn size_band(id: &str) -> Option<SizeBand> {
    project::active().size_band(id).cloned()
}

/// Expands a size band or compound group target into the ordered list of size-band ids.
pub fn sequence(target: &str) -> Vec<String> {
    project::active().size_band_sequence(target)
}

/// Order-of-magnitude contributor-tier USD estimate for remaining open functions and headers.
pub fn estimate_band_usd(open_fns: u64, new_headers: u64, lo: u64) -> f64 {
    let tries = if lo < 50 {
        1.15
    } else if lo < 150 {
        1.8
    } else if lo < 200 {
        2.6
    } else {
        4.2
    };
    let in_tok_per_try = if lo < 150 { 32_000.0 } else { 42_000.0 };
    let out_tok_per_try = if lo < 50 {
        2_800.0
    } else if lo < 200 {
        4_500.0
    } else {
        11_000.0
    };
    let fn_usd = open_fns as f64 * tries * (in_tok_per_try * 0.10e-6 + out_tok_per_try * 0.20e-6);
    let hdr_usd = new_headers as f64 * 1.3 * (36_000.0 * 0.10e-6 + 18_000.0 * 0.20e-6);
    fn_usd + hdr_usd
}
