//! Applies `verify --update` state promotions and safe source reopening to unit files.

use std::collections::HashSet;
use std::path::Path;

use super::check_unit::Line;
use super::settle::Settle;
use super::source_block::{marker, without_block, without_definition};
use crate::systems::verify::unit_check;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Reads a source file and normalises CRLF line endings to LF.
pub(super) fn read_source(path: &Path) -> Result<String, crate::Error> {
    std::fs::read_to_string(path)
        .map(|text| text.replace("\r\n", "\n"))
        .map_err(|source| crate::Error::Read {
            path: path.to_path_buf(),
            source,
        })
}

/// Writes `text` to `path`, creating parent folders as needed.
pub(super) fn write_source(path: &Path, text: &str) -> Result<(), crate::Error> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|source| crate::Error::Read {
            path: folder.to_path_buf(),
            source,
        })?;
    }
    std::fs::write(path, text).map_err(|source| crate::Error::Read {
        path: path.to_path_buf(),
        source,
    })
}

/// What a reopened function left behind in its unit's `.cpp` file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reopened {
    /// Its whole marker block was removed.
    Nothing,
    /// Its source file or marker block was already absent (`no-function`).
    AlreadyAbsent,
    /// Its block stayed for shared declarations, with the function reduced to a prototype.
    Prototype,
    /// Its block stayed for shared declarations, without the class member definition.
    Declarations,
}

/// Checks `others` against a trial copy of `source`, returning the first sibling that regresses
/// (or still fails when `every` is true).
pub(super) fn first_broken(
    unit: &recipe::UnitFile,
    address: u64,
    others: &[u64],
    lines: &[Line],
    source: &str,
    tag: &str,
    every: bool,
) -> Result<Option<String>, crate::Error> {
    if others.is_empty() {
        return Ok(None);
    }
    let root = paths::root()?;
    let trial = paths::unit_trials_in(&paths::trials()?, &unit.area, &unit.stem)
        .join(format!("{address:x}"))
        .join(tag)
        .join(unit.source_path(&root).file_name().unwrap_or_default());
    write_source(&trial, source)?;
    let results = unit_check::judge(
        unit,
        &trial,
        Some(others),
        &[],
        Some(&format!("{}__{tag}_{address:x}", unit.stem)),
        unit_check::RUNS,
    )?;
    for other in others {
        let held = lines
            .iter()
            .any(|line| line.address == *other && line.holds);
        let state = unit.row(*other).map_or("", |row| row.state.as_str());
        let verdict = results
            .get(other)
            .map_or("", |result| result.verdict.as_str());
        if (held || every) && !unit_check::holds(state, verdict) {
            return Ok(Some(format!("{other:#x} is {verdict}, recorded {state}")));
        }
    }
    Ok(None)
}

/// Reopens one differing function to `open` with no source after verifying that its sibling
/// functions still build and hold without its block or without its definition.
pub(super) fn reopen(
    unit: &mut recipe::UnitFile,
    address: u64,
    lines: &[Line],
) -> Result<Result<Reopened, String>, crate::Error> {
    let root = paths::root()?;
    let ctx = rebyte_core::CoreContext::for_root(&root);
    let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let source_path = unit.source_path(&root);
    let is_no_function = lines
        .iter()
        .any(|line| line.address == address && line.verdict == "no-function");
    if is_no_function && !source_path.exists() {
        if let Some(row) = unit.row_mut(address) {
            row.state = recipe::FunctionState::Open;
            row.source = String::new();
        }
        rebyte_core::units::save_unit(unit, &ctx)?;
        return Ok(Ok(Reopened::AlreadyAbsent));
    }
    let text = read_source(&source_path)?;
    let Some(shorter) = without_block(&text, address) else {
        if is_no_function {
            if let Some(row) = unit.row_mut(address) {
                row.state = recipe::FunctionState::Open;
                row.source = String::new();
            }
            rebyte_core::units::save_unit(unit, &ctx)?;
            return Ok(Ok(Reopened::AlreadyAbsent));
        }
        return Ok(Err(format!("{relative} has no `{}` line", marker(address))));
    };
    let others: Vec<u64> = unit
        .rows
        .iter()
        .filter(|row| row.source == relative && row.address != address)
        .map(|row| row.address)
        .collect();
    let every = lines
        .iter()
        .any(|line| line.address == address && line.verdict == "no-build");
    let without = first_broken(unit, address, &others, lines, &shorter, "reopen", every)?;
    let (left, source) = match without {
        None => (Reopened::Nothing, shorter),
        Some(without_block) => {
            let Some((declared, left)) = without_definition(&text, address) else {
                return Ok(Err(format!(
                    "without its block {without_block}, and the block has no single definition \
                     of `FUN_{address:x}` to take out alone"
                )));
            };
            match first_broken(
                unit,
                address,
                &others,
                lines,
                &declared,
                "reopen_body",
                every,
            )? {
                None => (left, declared),
                Some(without_body) => {
                    return Ok(Err(format!(
                        "without its block {without_block}; without its definition {without_body}"
                    )));
                }
            }
        }
    };
    write_source(&source_path, &source)?;
    if let Some(row) = unit.row_mut(address) {
        row.state = recipe::FunctionState::Open;
        row.source = String::new();
    }
    rebyte_core::units::save_unit(unit, &ctx)?;
    Ok(Ok(left))
}

/// Counts of promotions, reopens, and stale-review hash refreshes applied by `verify --update`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Updated {
    pub accepted: usize,
    pub reopened: usize,
    pub refreshed: usize,
}

/// Applies the `Settle` decisions in `lines` to the unit `(area, stem)` and reports each change.
pub(super) fn update_unit(
    area: &str,
    stem: &str,
    lines: &[Line],
    stale_addrs: &HashSet<u64>,
) -> Result<Updated, crate::Error> {
    let mut done = Updated::default();
    let stale_reviews_holding = lines
        .iter()
        .filter(|line| {
            line.holds
                && line.state == "review"
                && line.settles == Settle::Keep
                && stale_addrs.contains(&line.address)
        })
        .count();
    if lines.iter().all(|line| line.settles == Settle::Keep) && stale_reviews_holding == 0 {
        return Ok(done);
    }
    let sibling_broken = lines
        .iter()
        .any(|line| !line.holds && !matches!(line.state.as_str(), "open" | "parked"));
    let default_source = format!("src/{area}/{stem}.cpp");
    let ctx = rebyte_core::CoreContext::discover()?;
    let mut unit = recipe::load_unit(area, stem)?;
    for line in lines {
        match line.settles {
            Settle::Accept(state) => {
                if let Some(row) = unit.row_mut(line.address)
                    && row.state == recipe::FunctionState::Review
                {
                    row.state = recipe::FunctionState::parse(state)?;
                    done.accepted += 1;
                    rebyte_core::job_context::emit_stdout(format!(
                        "  updated {:#x}: review -> {state}",
                        line.address
                    ));
                }
            }
            Settle::AcceptOpen(state) => {
                if sibling_broken {
                    rebyte_core::job_context::emit_stdout(format!(
                        "  not accepted {:#x}: sibling function in {area}/{stem} is broken",
                        line.address
                    ));
                } else if let Some(row) = unit.row_mut(line.address)
                    && matches!(
                        row.state,
                        recipe::FunctionState::Open | recipe::FunctionState::Parked
                    )
                {
                    let prev = row.state.as_str();
                    row.state = recipe::FunctionState::parse(state)?;
                    row.source = default_source.clone();
                    done.accepted += 1;
                    rebyte_core::job_context::emit_stdout(format!(
                        "  updated {:#x}: {prev} -> {state}",
                        line.address
                    ));
                }
            }
            Settle::Keep | Settle::Reopen => {}
        }
    }
    done.refreshed = stale_reviews_holding;
    if done.accepted > 0 || done.refreshed > 0 {
        rebyte_core::units::save_unit(&unit, &ctx)?;
    }
    for line in lines.iter().filter(|line| line.settles == Settle::Reopen) {
        match reopen(&mut unit, line.address, lines)? {
            Ok(left) => {
                done.reopened += 1;
                rebyte_core::job_context::emit_stdout(format!(
                    "  updated {:#x}: {} -> open{}",
                    line.address,
                    line.state,
                    match left {
                        Reopened::Nothing => "",
                        Reopened::AlreadyAbsent => " (already absent from source)",
                        Reopened::Prototype => " (its block stays, the function as a prototype)",
                        Reopened::Declarations => " (its block stays, without the function)",
                    }
                ));
            }
            Err(reason) => rebyte_core::job_context::emit_stdout(format!(
                "  not reopened {:#x}: {reason}",
                line.address
            )),
        }
    }
    Ok(done)
}
