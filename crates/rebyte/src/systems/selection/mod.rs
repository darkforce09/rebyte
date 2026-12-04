//! The functions a command works on: areas or classes, explicit addresses, states, a size range
//! and a count limit. Shared by `run`, `agent` and `llm prompt`, parsed by clap and carried
//! unchanged in daemon job parameters; resolved against the unit files when the work starts.

use std::collections::BTreeSet;

use clap::{Args, ValueEnum};
use serde::{Deserialize, Serialize};

use crate::engines::ghidra_data;
use rebyte_core::units::{self as recipe, FunctionState, UnitFile, UnitFunction};
use rebyte_core::{db_access as store, workspace as paths};

#[cfg(test)]
mod tests;

/// A function state a model or agent may work on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum WorkState {
    Open,
    Parked,
    Review,
}

impl WorkState {
    /// Every workable state.
    pub const ALL: [Self; 3] = [Self::Open, Self::Parked, Self::Review];

    /// The stored function state.
    pub const fn state(self) -> FunctionState {
        match self {
            Self::Open => FunctionState::Open,
            Self::Parked => FunctionState::Parked,
            Self::Review => FunctionState::Review,
        }
    }
}

fn parse_address(text: &str) -> Result<u64, String> {
    rebyte_core::number_text::parse_hex(text)
        .ok_or_else(|| format!("`{text}` is not a hexadecimal address"))
}

/// Which functions a command works on.
#[derive(Args, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    /// Areas, `all-engine`, or classes.
    #[arg(value_name = "NAME", required_unless_present_any = ["functions", "requeued"])]
    pub names: Vec<String>,
    /// One function by address (repeatable). Its unit is found from the address, and the
    /// state and size filters are off unless given.
    #[arg(
        long = "fn",
        value_name = "ADDRESS",
        value_parser = parse_address,
        conflicts_with = "names"
    )]
    pub functions: Vec<u64>,
    /// Select `review`/`parked` functions flagged in `cache.work_queue` after a checker or
    /// generator digest bump (optionally narrowed by area/class names).
    #[arg(long)]
    #[serde(default)]
    pub requeued: bool,
    /// States to work, comma-separated (default `open`; with `--fn`, all three).
    #[arg(
        long = "state",
        value_enum,
        value_delimiter = ',',
        value_name = "STATE"
    )]
    pub states: Vec<WorkState>,
    /// Configured size band (its byte range; its areas are not used).
    #[arg(long, value_name = "ID", conflicts_with_all = ["min_bytes", "max_bytes"])]
    pub band: Option<String>,
    /// Leave smaller functions alone.
    #[arg(long, value_name = "N")]
    pub min_bytes: Option<u64>,
    /// Leave functions of this many bytes or more alone.
    #[arg(long, value_name = "N")]
    pub max_bytes: Option<u64>,
    /// Work at most this many functions (in unit order, compiler-written ones skipped).
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    pub limit: Option<u64>,
}

/// What a command takes when the selection does not say.
#[derive(Debug, Clone, Copy)]
pub struct SelectionDefaults {
    pub states: &'static [WorkState],
    pub min_bytes: u64,
    pub max_bytes: u64,
}

/// `run`: open functions under 1000 B.
pub const RUN_DEFAULTS: SelectionDefaults = SelectionDefaults {
    states: &[WorkState::Open],
    min_bytes: 0,
    max_bytes: 1000,
};

/// `agent`: open functions of 1000 B and more.
pub const AGENT_DEFAULTS: SelectionDefaults = SelectionDefaults {
    states: &[WorkState::Open],
    min_bytes: 1000,
    max_bytes: 1_000_000,
};

/// `llm prompt`: every workable function of any size.
pub const PROMPT_DEFAULTS: SelectionDefaults = SelectionDefaults {
    states: &WorkState::ALL,
    min_bytes: 0,
    max_bytes: u64::MAX,
};

/// The per-function test a resolved selection applies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FunctionFilter {
    pub states: Vec<FunctionState>,
    pub min_bytes: u64,
    pub max_bytes: u64,
    /// Only these addresses (`--fn`, or the first `--limit` functions); `None` takes every
    /// function the other filters pass.
    pub only: Option<BTreeSet<u64>>,
    /// Addresses named by `--fn`: worked even when the compiler wrote them.
    pub named: BTreeSet<u64>,
}

impl FunctionFilter {
    /// Whether the function's state and address are selected (its size is checked apart).
    pub fn wants(&self, row: &UnitFunction) -> bool {
        self.states.contains(&row.state)
            && self
                .only
                .as_ref()
                .is_none_or(|only| only.contains(&row.address))
    }

    /// Whether `bytes` lies in the selected size range.
    pub fn fits(&self, bytes: u64) -> bool {
        self.min_bytes <= bytes && bytes < self.max_bytes
    }

    /// Whether the function is selected.
    pub fn takes(&self, row: &UnitFunction) -> bool {
        self.wants(row) && self.fits(row.bytes)
    }

    /// The size range as log lines print it.
    pub fn size_text(&self) -> String {
        match (self.min_bytes, self.max_bytes) {
            (0, u64::MAX) => "any size".to_string(),
            (min, u64::MAX) => format!("from {min} B"),
            (0, max) => format!("under {max} B"),
            (min, max) => format!("in [{min}, {max}) B"),
        }
    }
}

/// A selection resolved against the unit files.
#[derive(Debug, Clone, Default)]
pub struct Picked {
    /// Units holding selected functions, each once, in name order.
    pub units: Vec<UnitFile>,
    pub filter: FunctionFilter,
}

impl Picked {
    /// Number of functions the filter takes across the units.
    pub fn function_count(&self) -> usize {
        self.units
            .iter()
            .flat_map(|unit| &unit.rows)
            .filter(|row| self.filter.takes(row))
            .count()
    }
}

impl Selection {
    /// One function, every state and size.
    pub fn function(address: u64) -> Self {
        Self {
            functions: vec![address],
            ..Self::default()
        }
    }

    /// The size range the selection asks for, `defaults` filling what it leaves open.
    fn size_range(&self, defaults: SelectionDefaults) -> Result<(u64, u64), crate::Error> {
        if let Some(id) = &self.band {
            let band = rebyte_core::size_bands::size_bands()
                .into_iter()
                .find(|band| &band.id == id)
                .ok_or_else(|| {
                    crate::Error::Service(format!(
                        "no size band `{id}` (known: {})",
                        rebyte_core::size_bands::size_band_ids().join(", ")
                    ))
                })?;
            return Ok((band.min_bytes, band.max_bytes));
        }
        let (min, max) = if self.functions.is_empty() {
            (defaults.min_bytes, defaults.max_bytes)
        } else {
            (0, u64::MAX)
        };
        let range = (self.min_bytes.unwrap_or(min), self.max_bytes.unwrap_or(max));
        if range.0 >= range.1 {
            return Err(crate::Error::Service(format!(
                "--min-bytes {} is not below --max-bytes {}",
                range.0, range.1
            )));
        }
        Ok(range)
    }

    fn states(&self, defaults: SelectionDefaults) -> Vec<FunctionState> {
        let states: &[WorkState] = if !self.states.is_empty() {
            &self.states
        } else if !self.functions.is_empty() || self.requeued {
            &WorkState::ALL
        } else {
            defaults.states
        };
        states.iter().map(|state| state.state()).collect()
    }

    fn units_of_functions(&self) -> Result<Vec<UnitFile>, crate::Error> {
        let root = paths::root()?;
        let (db, worktree) = store::open_ro_fresh(&root)?;
        let mut units = Vec::new();
        for &address in &self.functions {
            let Some((area, stem, _)) = db.units().find_function(&worktree, address)? else {
                return Err(crate::Error::Service(format!(
                    "no function at {address:#x} in worktree `{worktree}`"
                )));
            };
            units.push(recipe::load_unit(&area, &stem)?);
        }
        Ok(units)
    }

    /// Finds the units and builds the filter; `defaults` fill the states and sizes left open.
    /// Explicit functions outside the filter are reported on stderr.
    pub fn resolve(&self, defaults: SelectionDefaults) -> Result<Picked, crate::Error> {
        let (min_bytes, max_bytes) = self.size_range(defaults)?;
        let mut named: BTreeSet<u64> = self.functions.iter().copied().collect();
        let requeued_addrs: Option<BTreeSet<u64>> = if self.requeued {
            let rows = crate::systems::call_graph::requeued_rows(None, None, 10_000)?;
            let set: BTreeSet<u64> = rows.into_iter().map(|r| r.address).collect();
            named.extend(set.iter().copied());
            Some(set)
        } else {
            None
        };
        let only = match (self.functions.is_empty(), requeued_addrs) {
            (true, None) => None,
            (false, None) => Some(self.functions.iter().copied().collect()),
            (true, Some(req)) => Some(req),
            (false, Some(req)) => {
                let explicit: BTreeSet<u64> = self.functions.iter().copied().collect();
                Some(explicit.intersection(&req).copied().collect())
            }
        };
        let mut filter = FunctionFilter {
            states: self.states(defaults),
            min_bytes,
            max_bytes,
            only,
            named,
        };
        let mut found = if !self.names.is_empty() {
            let mut units = Vec::new();
            for name in &self.names {
                units.extend(recipe::find(name)?);
            }
            units
        } else if !self.functions.is_empty() {
            self.units_of_functions()?
        } else if let Some(ref only_addrs) = filter.only {
            let root = paths::root()?;
            let (db, worktree) = store::open_ro_fresh(&root)?;
            let mut units = Vec::new();
            for &address in only_addrs {
                if let Some((area, stem, _)) = db.units().find_function(&worktree, address)? {
                    units.push(recipe::load_unit(&area, &stem)?);
                }
            }
            units
        } else {
            Vec::new()
        };
        let mut seen = BTreeSet::new();
        found.retain(|unit| seen.insert((unit.area.clone(), unit.stem.clone())));
        for unit in &found {
            for row in unit
                .rows
                .iter()
                .filter(|row| filter.named.contains(&row.address))
            {
                if !filter.takes(row) {
                    rebyte_core::job_context::emit_stderr(format!(
                        "  {:#x} ({}, {} B) is outside the selected states or sizes",
                        row.address,
                        row.state.as_str(),
                        row.bytes
                    ));
                }
            }
        }
        if let Some(limit) = self.limit {
            filter.only = Some(first_functions(&found, &filter, limit)?);
        }
        Ok(Picked {
            units: found,
            filter,
        })
    }
}

/// The first `limit` selected functions in unit order, compiler-written ones not named by
/// `--fn` skipped as the workers skip them.
fn first_functions(
    units: &[UnitFile],
    filter: &FunctionFilter,
    limit: u64,
) -> Result<BTreeSet<u64>, crate::Error> {
    let rows: Vec<(u64, u64)> = units
        .iter()
        .flat_map(|unit| &unit.rows)
        .filter(|row| filter.takes(row))
        .map(|row| (row.address, row.bytes))
        .collect();
    let unnamed: Vec<(u64, u64)> = rows
        .iter()
        .copied()
        .filter(|(address, _)| !filter.named.contains(address))
        .collect();
    let synthetic = ghidra_data::synthetic_reasons_batch(&unnamed)?;
    Ok(rows
        .into_iter()
        .map(|(address, _)| address)
        .filter(|address| filter.named.contains(address) || !synthetic.contains_key(address))
        .take(limit as usize)
        .collect())
}
