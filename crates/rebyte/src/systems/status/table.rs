//! Fixed-width `rebyte status` table rendering and summary reporting.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use rebyte_core::db_access::log_cache::StaleFunction;
use rebyte_core::job_context::emit_stdout;
use rebyte_core::units::{FunctionState, UnitFile, find, units};

#[derive(Default)]
struct StateTotals {
    counts: [u64; 7],
    bytes: [u64; 7],
}

impl StateTotals {
    fn index(state: FunctionState) -> usize {
        match state {
            FunctionState::Open => 0,
            FunctionState::Identical => 1,
            FunctionState::Equivalent => 2,
            FunctionState::Generated => 3,
            FunctionState::Library => 4,
            FunctionState::Review => 5,
            FunctionState::Parked => 6,
        }
    }

    fn add_row(&mut self, state: FunctionState, bytes: u64) {
        let idx = Self::index(state);
        self.counts[idx] += 1;
        self.bytes[idx] += bytes;
    }

    fn merge(&mut self, other: &Self) {
        for idx in 0..7 {
            self.counts[idx] += other.counts[idx];
            self.bytes[idx] += other.bytes[idx];
        }
    }

    fn count(&self, state: FunctionState) -> u64 {
        self.counts[Self::index(state)]
    }

    fn byte_total(&self, state: FunctionState) -> u64 {
        self.bytes[Self::index(state)]
    }

    fn all_bytes(&self) -> u64 {
        self.bytes.iter().sum()
    }

    fn done_bytes(&self) -> u64 {
        FunctionState::ALL
            .iter()
            .enumerate()
            .filter(|(_, state)| state.is_done())
            .map(|(idx, _)| self.bytes[idx])
            .sum()
    }
}

/// `rebyte status [name]`: functions and bytes per state. Returns the process exit code.
pub fn status_main(name: Option<&str>) -> Result<i32, crate::Error> {
    let units = match name {
        Some(name) => find(name)?,
        None => units(None)?,
    };
    let mut out = String::new();
    let code = status_render(&units, name, &mut out);
    if code == 0 {
        let root = rebyte_core::workspace::root()?;
        let shown: std::collections::BTreeSet<(&str, &str)> = units
            .iter()
            .map(|u| (u.area.as_str(), u.stem.as_str()))
            .collect();
        let stale: Vec<_> = rebyte_core::db_access::log_cache::stale_functions(&root)?
            .into_iter()
            .filter(|f| shown.contains(&(f.area.as_str(), f.stem.as_str())))
            .collect();
        stale_render(&stale, &mut out);
    }
    if let Some(body) = out.strip_suffix('\n') {
        emit_stdout(body);
    } else if !out.is_empty() {
        emit_stdout(out);
    }
    Ok(code)
}

/// Formats the per-area/class function and byte status table into `out`.
pub fn status_render(units: &[UnitFile], name: Option<&str>, out: &mut String) -> i32 {
    if units.is_empty() {
        let _ = writeln!(out, "no area or class named {}", name.unwrap_or("None"));
        return 1;
    }
    let by_unit_name = name.is_some() && units.len() < 40;
    let mut groups: BTreeMap<&str, StateTotals> = BTreeMap::new();
    for unit in units {
        if unit.rows.is_empty() {
            continue;
        }
        let key = if by_unit_name {
            unit.name.as_str()
        } else {
            unit.area.as_str()
        };
        let entry = groups.entry(key).or_default();
        for row in &unit.rows {
            entry.add_row(row.state, row.bytes);
        }
    }
    let shown: Vec<FunctionState> = FunctionState::ALL
        .iter()
        .copied()
        .filter(|&state| groups.values().any(|totals| totals.count(state) > 0))
        .collect();
    let _ = write!(out, "{:28}", "");
    for state in &shown {
        let _ = write!(out, "{:>18}", state.as_str());
    }
    let _ = writeln!(out, "{:>10}", "done");
    let mut grand = StateTotals::default();
    for (key, totals) in &groups {
        grand.merge(totals);
        write_status_line(key, totals, &shown, out);
    }
    if groups.len() > 1 {
        write_status_line("TOTAL", &grand, &shown, out);
    }
    0
}

fn write_status_line(name: &str, totals: &StateTotals, shown: &[FunctionState], out: &mut String) {
    let truncated: String = name.chars().take(27).collect();
    let _ = write!(out, "{truncated:28}");
    for &state in shown {
        let count = totals.count(state);
        let bytes = totals.byte_total(state);
        let _ = write!(out, "{:>7} {:>8.1}kB", count, bytes as f64 / 1000.0);
    }
    let total = totals.all_bytes();
    let done = totals.done_bytes() as f64 / total.max(1) as f64;
    let _ = writeln!(out, "{:>9.2}%", 100.0 * done);
}

/// Appends the stale functions when there are any.
fn stale_render(stale: &[StaleFunction], out: &mut String) {
    if stale.is_empty() {
        return;
    }
    let bytes: u64 = stale.iter().map(|f| f.bytes).sum();
    let classes: BTreeMap<String, usize> = stale.iter().fold(BTreeMap::new(), |mut acc, f| {
        *acc.entry(format!("{}/{}", f.area, f.stem)).or_default() += 1;
        acc
    });
    let _ = writeln!(
        out,
        "stale: {} functions ({:.1}kB) have no verdict for their current source (done ones count as review); run `rebyte verify <Class> --update`",
        stale.len(),
        bytes as f64 / 1000.0
    );
    for (class, count) in classes {
        let _ = writeln!(out, "  {class}: {count}");
    }
}
