//! Independently versioned unit (`UnitIndex`) and call (`CallIndex`) indexes joined in [`UiIndex`].

pub mod call_index;
pub mod call_row;
pub mod unit_index;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub use call_index::{CallIndex, TryInfo};
pub use call_row::{CallRow, RecentCall};
pub use unit_index::{
    AreaOverview, ClassInfo, FunctionInfo, IndexedRow, UnitIndex, UnitRowRef, hex_contains,
};

use crate::FunctionState;
use crate::ui_data::snapshot::DoneUnit;

/// Combined UI data index pairing independently versioned unit and call projections.
#[derive(Clone, Debug, Default)]
pub struct UiIndex {
    /// Immutable unit and function projection (`Arc`-shared across call-only refreshes).
    pub units: Arc<UnitIndex>,
    /// Immutable model-call history index (`Arc`-shared across unit-only refreshes).
    pub calls: Arc<CallIndex>,
}

impl UiIndex {
    /// Call rows already logged for one ladder unit: the function's rows, or for
    /// the class-header ladder (`addr == 0`) the class's header-stage rows.
    pub fn recorded_tries(&self, area: &str, stem: &str, addr: u64) -> usize {
        if addr != 0 {
            return self.calls.tries_for_addr(addr);
        }
        self.units
            .class_name_of(area, stem)
            .map_or(0, |class_name| self.calls.header_tries(class_name))
    }

    /// Returns total USD cost summed per area across all recorded calls with an indexed address.
    pub fn area_costs(&self) -> HashMap<String, f64> {
        let mut costs: HashMap<u32, f64> = HashMap::new();
        for call in self.calls.all_calls() {
            let (Some(addr), Some(cost)) = (call.addr, call.cost_usd) else {
                continue;
            };
            if let Some(area_id) = self.units.area_id_of(addr) {
                *costs.entry(area_id).or_insert(0.0) += cost;
            }
        }
        let areas = self.units.areas();
        costs
            .into_iter()
            .map(|(id, cost)| (areas[id as usize].area.clone(), cost))
            .collect()
    }

    /// Returns up to `limit` newest call rows (newest first), resolving `(area, stem)` in `O(1)`.
    pub fn recent_calls(&self, limit: usize) -> Vec<RecentCall> {
        self.calls
            .last_calls(limit)
            .iter()
            .rev()
            .map(|call| {
                let (area, stem) = call
                    .addr
                    .and_then(|addr| self.units.find_address(addr))
                    .map(|(area, stem)| (Some(area.to_string()), Some(stem.to_string())))
                    .unwrap_or((None, None));
                RecentCall {
                    class: call.class.clone(),
                    address: call.address.clone(),
                    addr: call.addr,
                    area,
                    stem,
                    bytes: call.bytes,
                    level: call.level.clone(),
                    try_no: call.try_no,
                    model: call.model.clone(),
                    outcome: call.outcome.clone(),
                    logged_at: call.logged_at,
                }
            })
            .collect()
    }

    /// Derives recently finalized non-open units purely from in-memory call history (zero disk
    /// I/O), deduplicated newest-first within `max_age_secs` of `now_unix`.
    pub fn recent_done_units(&self, now_unix: i64, max_age_secs: i64) -> Vec<DoneUnit> {
        const CLOCK_SKEW_SLACK_SECS: i64 = 60;
        let cutoff = now_unix.saturating_sub(max_age_secs);
        let mut seen: HashSet<u64> = HashSet::new();
        let mut out = Vec::new();
        for call in self.calls.all_calls().iter().rev() {
            if call.logged_at < cutoff {
                if call.logged_at == 0
                    || cutoff.saturating_sub(call.logged_at) > CLOCK_SKEW_SLACK_SECS
                {
                    break;
                }
                continue;
            }
            let Some(addr) = call.addr else {
                continue;
            };
            if addr == 0 || !seen.insert(addr) {
                continue;
            }
            let Some((area, stem, state)) = self.units.loc_of(addr) else {
                continue;
            };
            if state == FunctionState::Open {
                continue;
            }
            out.push(DoneUnit {
                area: area.to_string(),
                stem: stem.to_string(),
                addr,
                state,
                tries: self.calls.tries_for_addr(addr),
            });
        }
        out
    }
}
