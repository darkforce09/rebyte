//! Read-only diff of one rebuilt function against the game: exact bytes, fuzzy instruction
//! match, call-anchored regions, a shift-invariant structural audit (calls, frame, opcodes,
//! read-only constants), and a Kuna-vs-Kuna decompiled diff (`rebyte diff`, agent `audit`).

mod analysis;
mod calls;
mod constants;
mod decoded;
mod frame;
mod kuna_view;
mod regions;
mod render;
mod report;
mod target;

#[cfg(test)]
mod tests;

pub use analysis::{Analysis, RegionStats, Side};
pub use kuna_view::{KunaReport, kuna_report, kuna_text};
pub use regions::{RegionSpec, parse_ranges, parse_region_count};
pub use render::{AUDIT_PARTS, audit_part_text, audit_text, fn_text};
pub use report::{AuditReport, FnReport, WindowRequest, audit_report, fn_report};
pub use target::{CompileInfo, DiffSource, Target, load_target, target_from_object};

use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use decoded::{OrigReferences, RecompReferences, decode};

/// Decodes both sides of function `symbol` in `section` of `coff` against the game's
/// `size` bytes at `address`, and splits them into regions by `spec`.
pub fn analyze_parts(
    image: &OrigImage,
    address: u64,
    size: usize,
    coff: &ObjectFile,
    symbol: usize,
    section: usize,
    spec: &RegionSpec,
) -> Analysis {
    let orig_code = image.read(address, size);
    let orig_insns = decode(
        &orig_code,
        address,
        &OrigReferences {
            image,
            start: address,
            size: size as u64,
        },
    );
    let recomp_code = coff.code_of(symbol, section);
    let references = RecompReferences::new(image, coff, symbol, section);
    let recomp_insns = decode(&recomp_code, 0, &references);
    Analysis::new(
        Side::new(orig_code, orig_insns),
        Side::new(recomp_code, recomp_insns),
        spec,
    )
}

/// [`analyze_parts`] for a loaded [`Target`].
pub fn analyze(target: &Target, spec: &RegionSpec) -> Analysis {
    analyze_parts(
        &target.image,
        target.address,
        target.size,
        &target.coff,
        target.symbol,
        target.section,
        spec,
    )
}
