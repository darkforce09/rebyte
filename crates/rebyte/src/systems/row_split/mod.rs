//! Cuts unit function rows whose byte range wrongly includes a separate jumped-to block of code.

use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};

use crate::engines::binary::disasm;
use crate::engines::binary::orig_image::OrigImage;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

#[cfg(test)]
mod tests;

/// The compiler's filler between functions.
const PADDING: u8 = 0xcc;

/// Division of a row's byte range into its own contiguous run and a separate jumped-to block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockSplit {
    /// Bytes of the row's own run, from its address.
    pub own: u64,
    /// Where the block starts that a jump of the row leads to.
    pub block: u64,
    /// Bytes of that block.
    pub block_bytes: u64,
}

/// What [`plan`] finds for one row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The row's bytes end before the next row starts.
    Whole,
    /// The row runs into the next one and its bytes divide into two runs.
    Split(BlockSplit),
    /// The row runs into the next one and the reason it stays as it is.
    Refused(String),
}

/// Every function row across all units indexed by address with its recorded byte count.
#[derive(Debug, Clone, Default)]
pub struct RowExtents(BTreeMap<u64, u64>);

impl RowExtents {
    /// Builds a row-extent map covering every function in `units`.
    pub fn of(units: &[recipe::UnitFile]) -> Self {
        Self(
            units
                .iter()
                .flat_map(|unit| unit.rows.iter().map(|row| (row.address, row.bytes)))
                .collect(),
        )
    }

    /// Where the next row after an address starts.
    fn next(&self, address: u64) -> Option<u64> {
        self.0
            .range((Excluded(address), Unbounded))
            .next()
            .map(|(start, _)| *start)
    }

    /// Whether an address lies in the run of a row: from the row's address to the end of its
    /// bytes, or to the next row where the bytes reach past it.
    fn holds(&self, address: u64) -> bool {
        self.0
            .range(..=address)
            .next_back()
            .is_some_and(|(start, bytes)| {
                let end = start + bytes;
                address < self.next(*start).map_or(end, |next| end.min(next))
            })
    }
}

/// Divides the bytes of a row that runs into the next row.
///
/// The row's own run goes from its address to the first padding or to the next row. Exactly one
/// jump of that run must lead to code no row holds, and the bytes left over must be a whole
/// block there: on a 16-byte boundary, whole instructions, ending with a return or a jump,
/// followed by padding or a row, clear of every other row, and never jumping back.
pub fn plan(
    image: &OrigImage,
    rows: &RowExtents,
    address: u64,
    bytes: u64,
) -> Result<Outcome, crate::Error> {
    let Some(next) = rows.next(address) else {
        return Ok(Outcome::Whole);
    };
    if address + bytes <= next {
        return Ok(Outcome::Whole);
    }
    let refused = |why: String| Ok(Outcome::Refused(why));

    let run = disasm::decode_jumps(image, address, next - address)?;
    let own: Vec<&disasm::JumpStep> = run
        .iter()
        .take_while(|step| step.mnemonic != "int3")
        .collect();
    let Some(last) = own.last() else {
        return refused("no code at its address".to_string());
    };
    if !last.leaves() {
        return refused(format!(
            "its run to {:#x} does not end with a return or a jump",
            last.end()
        ));
    }
    let own_end = last.end();
    let block_bytes = bytes - (own_end - address);

    let mut targets: Vec<u64> = own
        .iter()
        .filter_map(|step| step.jump)
        .filter(|target| !(address..own_end).contains(target) && !rows.holds(*target))
        .collect();
    targets.sort_unstable();
    targets.dedup();
    let block = match targets.as_slice() {
        [] => return refused("no jump of it leads to code without a row".to_string()),
        [block] => *block,
        several => {
            return refused(format!(
                "{} jumps of it lead to code without a row",
                several.len()
            ));
        }
    };

    if block % 16 != 0 {
        return refused(format!(
            "the code at {block:#x} does not start on a 16-byte boundary"
        ));
    }
    let block_end = block + block_bytes;
    if let Some(after) = rows.next(block)
        && block_end > after
    {
        return refused(format!(
            "{block_bytes} bytes at {block:#x} would run into the row at {after:#x}"
        ));
    }
    let steps = disasm::decode_jumps(image, block, block_bytes)?;
    let whole = steps.last().is_some_and(|step| step.end() == block_end)
        && steps.iter().all(|step| step.mnemonic != "int3");
    if !whole {
        return refused(format!(
            "the {block_bytes} bytes at {block:#x} are not whole instructions"
        ));
    }
    if !steps.last().is_some_and(disasm::JumpStep::leaves) {
        return refused(format!(
            "the {block_bytes} bytes at {block:#x} do not end with a return or a jump"
        ));
    }
    let followed = image.read(block_end, 1) == [PADDING] || rows.0.contains_key(&block_end);
    if !followed {
        return refused(format!(
            "code goes on behind the {block_bytes} bytes at {block:#x}"
        ));
    }
    if steps
        .iter()
        .filter_map(|step| step.jump)
        .any(|target| (address..own_end).contains(&target))
    {
        return refused(format!(
            "the code at {block:#x} jumps back into the function"
        ));
    }
    Ok(Outcome::Split(BlockSplit {
        own: own_end - address,
        block,
        block_bytes,
    }))
}

/// Writes a block split into `unit`: the original row keeps its own run and state, and the
/// separated block becomes a new `open` row of the same unit.
pub fn apply(unit: &mut recipe::UnitFile, rows: &mut RowExtents, address: u64, split: &BlockSplit) {
    if let Some(row) = unit.row_mut(address) {
        row.bytes = split.own;
    }
    unit.rows.push(recipe::UnitFunction::new(
        split.block,
        split.block_bytes,
        recipe::FunctionState::Open,
    ));
    unit.sort_rows();
    rows.0.insert(address, split.own);
    rows.0.insert(split.block, split.block_bytes);
}

/// Splits every row of the named areas or classes whose byte range runs into the next row.
pub fn split_cmd(names: &[String], dry_run: bool) -> Result<i32, crate::Error> {
    let root = paths::root()?;
    let ctx = rebyte_core::CoreContext::for_root(&root);
    let image = OrigImage::load_cached(&paths::executable()?)?;
    let mut rows = RowExtents::of(&recipe::units(None)?);
    let mut units: BTreeMap<(String, String), recipe::UnitFile> = BTreeMap::new();
    for name in names {
        let found = recipe::find(name)?;
        if found.is_empty() {
            return Err(crate::Error::Service(format!(
                "no area or class is named `{name}`"
            )));
        }
        for unit in found {
            units
                .entry((unit.area.clone(), unit.stem.clone()))
                .or_insert(unit);
        }
    }
    let (mut split_rows, mut refused_rows) = (0usize, 0usize);
    for mut unit in units.into_values() {
        let mut changed = false;
        let candidates: Vec<(u64, u64)> = unit
            .rows
            .iter()
            .map(|row| (row.address, row.bytes))
            .collect();
        for (address, bytes) in candidates {
            match plan(&image, &rows, address, bytes)? {
                Outcome::Whole => {}
                Outcome::Refused(why) => {
                    refused_rows += 1;
                    rebyte_core::job_context::emit_stdout(format!(
                        "{}/{} {address:#x} ({bytes} B): not split, {why}",
                        unit.area, unit.stem
                    ));
                }
                Outcome::Split(split) => {
                    split_rows += 1;
                    rebyte_core::job_context::emit_stdout(format!(
                        "{}/{} {address:#x}: {bytes} B -> {} B; new row {:#x}, {} B",
                        unit.area, unit.stem, split.own, split.block, split.block_bytes
                    ));
                    apply(&mut unit, &mut rows, address, &split);
                    changed = true;
                }
            }
        }
        if changed && !dry_run {
            rebyte_core::units::save_unit(&unit, &ctx)?;
        }
    }
    if split_rows > 0 && !dry_run {
        rebyte_core::db_access::record_dirty_units(&root)?;
    }
    rebyte_core::job_context::emit_stdout(format!(
        "{split_rows} rows split, {refused_rows} left as they are{}",
        if dry_run {
            " (dry run: nothing written)"
        } else {
            ""
        }
    ));
    Ok(0)
}
