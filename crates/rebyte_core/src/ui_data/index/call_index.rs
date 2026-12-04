//! Independently versioned in-memory model-call history index (`CallIndex`).

use std::collections::HashMap;

use crate::CallStage;

use super::call_row::CallRow;

/// Single model-call attempt summary displayed in the function inspector.
#[derive(Clone, Debug, PartialEq)]
pub struct TryInfo {
    pub level: String,
    pub try_no: Option<i64>,
    pub model: String,
    pub outcome: String,
    pub output_tokens: Option<i64>,
    pub model_seconds: Option<f64>,
}

/// Immutable index over `calls` rows with `O(1)` address and class-header lookup tables.
#[derive(Clone, Debug, Default)]
pub struct CallIndex {
    /// Call rows in chronological log order (`id ASC`).
    calls: Vec<CallRow>,
    /// Positions in `calls` per parsed function address, oldest first.
    calls_by_addr: HashMap<u64, Vec<usize>>,
    /// Pre-indexed header-stage attempt counts keyed by class name.
    header_tries_by_class: HashMap<String, usize>,
    /// Cumulative USD cost for case-sensitive `*muse*` models, skipping `None` costs.
    muse_usd: f64,
}

impl CallIndex {
    /// Builds a [`CallIndex`] from chronologically ordered [`CallRow`] entries.
    pub fn from_calls(calls: Vec<CallRow>) -> Self {
        let mut calls_by_addr: HashMap<u64, Vec<usize>> = HashMap::new();
        let mut header_tries_by_class: HashMap<String, usize> = HashMap::new();
        let mut muse_usd = 0.0f64;

        for (pos, call) in calls.iter().enumerate() {
            if let Some(addr) = call.addr {
                calls_by_addr.entry(addr).or_default().push(pos);
            }
            if CallStage::parse(&call.level) == CallStage::Header {
                *header_tries_by_class.entry(call.class.clone()).or_insert(0) += 1;
            }
            if let Some(cost) = call.cost_usd
                && call.model.contains("muse")
            {
                muse_usd += cost;
            }
        }

        Self {
            calls,
            calls_by_addr,
            header_tries_by_class,
            muse_usd,
        }
    }

    /// Returns the number of indexed call rows.
    pub fn call_count(&self) -> i64 {
        self.calls.len() as i64
    }

    /// Returns the total number of call lines loaded from `rebyte.db`.
    pub fn calls_total_lines(&self) -> i64 {
        self.calls.len() as i64
    }

    /// Returns cumulative USD cost for `*muse*` model calls.
    pub fn muse_usd(&self) -> f64 {
        self.muse_usd
    }

    /// Returns the newest `n` call rows, oldest first.
    pub fn last_calls(&self, n: usize) -> &[CallRow] {
        let start = self.calls.len().saturating_sub(n);
        &self.calls[start..]
    }

    /// Returns all indexed call rows in chronological (`id ASC`) order.
    pub fn all_calls(&self) -> &[CallRow] {
        &self.calls
    }

    /// Returns recorded call attempts for `addr`, oldest first.
    pub fn calls_for(&self, addr: u64) -> Vec<TryInfo> {
        self.calls_by_addr
            .get(&addr)
            .map(|positions| {
                positions
                    .iter()
                    .map(|&pos| {
                        let call = &self.calls[pos];
                        TryInfo {
                            level: call.level.clone(),
                            try_no: call.try_no,
                            model: call.model.clone(),
                            outcome: call.outcome.clone(),
                            output_tokens: call.output_tokens,
                            model_seconds: call.model_seconds,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Returns total USD cost across recorded calls for `addr`.
    pub fn function_cost(&self, addr: u64) -> f64 {
        self.calls_by_addr
            .get(&addr)
            .map(|positions| {
                positions
                    .iter()
                    .filter_map(|&pos| self.calls[pos].cost_usd)
                    .sum()
            })
            .unwrap_or(0.0)
    }

    /// Returns the number of recorded header-stage (`H`) attempts for `class_name` in `O(1)`.
    pub fn header_tries(&self, class_name: &str) -> usize {
        self.header_tries_by_class
            .get(class_name)
            .copied()
            .unwrap_or(0)
    }

    /// Returns the number of recorded call rows for function `addr` in `O(1)`.
    pub fn tries_for_addr(&self, addr: u64) -> usize {
        self.calls_by_addr.get(&addr).map_or(0, Vec::len)
    }
}
