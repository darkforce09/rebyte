//! Per-area function and byte counts by reconstruction state.

use std::collections::BTreeMap;

use rebyte_core::units::{self, FunctionState};

/// One area's functions per picture bucket, plus its bytes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    /// `identical` + `equivalent` + `generated`.
    pub(super) accepted: u64,
    pub(super) library: u64,
    pub(super) review: u64,
    pub(super) parked: u64,
    pub(super) open: u64,
    pub(crate) bytes_done: u64,
    pub(crate) bytes_total: u64,
}

impl Counts {
    /// Total functions considered complete (`accepted + library`).
    pub(crate) fn done(&self) -> u64 {
        self.accepted + self.library
    }

    /// Total functions across every state bucket.
    pub(crate) fn total(&self) -> u64 {
        self.accepted + self.library + self.review + self.parked + self.open
    }

    /// True when no functions remain in `review`, `parked`, or `open`.
    pub(crate) fn finished(&self) -> bool {
        self.review == 0 && self.parked == 0 && self.open == 0
    }

    /// Bucket counts in bar order: `[accepted, library, review, parked, open]`.
    pub(crate) fn buckets(&self) -> [u64; 5] {
        [
            self.accepted,
            self.library,
            self.review,
            self.parked,
            self.open,
        ]
    }

    fn add_row(&mut self, state: FunctionState, bytes: u64) {
        match state {
            FunctionState::Identical | FunctionState::Equivalent | FunctionState::Generated => {
                self.accepted += 1;
            }
            FunctionState::Library => self.library += 1,
            FunctionState::Review => self.review += 1,
            FunctionState::Parked => self.parked += 1,
            FunctionState::Open => self.open += 1,
        }
        if state.is_done() {
            self.bytes_done += bytes;
        }
        self.bytes_total += bytes;
    }
}

/// Every area's counts by reconstruction state.
pub(crate) fn count(units_list: &[units::UnitFile]) -> BTreeMap<String, Counts> {
    let mut counts: BTreeMap<String, Counts> = BTreeMap::new();
    for unit in units_list {
        let entry = counts.entry(unit.area.clone()).or_default();
        for row in &unit.rows {
            entry.add_row(row.state, row.bytes);
        }
    }
    counts
}
