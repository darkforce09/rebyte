//! Tracks reached orig instructions across emulation runs.

use std::collections::HashSet;

/// How many unreached instructions a report lists (`missed_total` counts them all). A waiver
/// needs the whole list, and a stretch of dead code can be longer than a screen.
pub(crate) const MISSED_LISTED: usize = 256;

pub(crate) struct CoverageTracker<'a> {
    starts: &'a [u64],
    covered: HashSet<(u64, u32)>,
    reached: Vec<bool>,
    reached_count: usize,
}

impl<'a> CoverageTracker<'a> {
    pub(super) fn new(starts: &'a [u64]) -> Self {
        Self {
            starts,
            covered: HashSet::new(),
            reached: vec![false; starts.len()],
            reached_count: 0,
        }
    }

    pub(crate) fn all_reached(&self) -> bool {
        self.reached_count == self.starts.len()
    }

    pub(crate) fn is_reached(&self, offset: u64) -> bool {
        self.starts
            .binary_search(&offset)
            .is_ok_and(|idx| self.reached[idx])
    }

    pub(crate) fn missed_count(&self) -> usize {
        self.starts.len().saturating_sub(self.reached_count)
    }

    pub(super) fn ratio(&self) -> f64 {
        self.reached_count as f64 / self.starts.len().max(1) as f64
    }

    pub(crate) fn has_unreached_in(&self, blocks: &HashSet<(u64, u32)>) -> bool {
        if self.all_reached() {
            return false;
        }
        for &(start, len) in blocks {
            let end = start + u64::from(len);
            let mut idx = self.starts.partition_point(|&s| s < start);
            while idx < self.starts.len() && self.starts[idx] < end {
                if !self.reached[idx] {
                    return true;
                }
                idx += 1;
            }
        }
        false
    }

    pub(crate) fn add_blocks(&mut self, blocks: &HashSet<(u64, u32)>) -> bool {
        if self.all_reached() {
            return false;
        }
        let before = self.reached_count;
        for &(start, len) in blocks {
            if !self.covered.insert((start, len)) {
                continue;
            }
            let end = start + u64::from(len);
            let mut idx = self.starts.partition_point(|&s| s < start);
            while idx < self.starts.len() && self.starts[idx] < end {
                if !self.reached[idx] {
                    self.reached[idx] = true;
                    self.reached_count += 1;
                }
                idx += 1;
            }
        }
        self.reached_count > before
    }

    pub(super) fn missed(&self, base: u64) -> Vec<String> {
        self.starts
            .iter()
            .zip(self.reached.iter())
            .filter(|(_, hit)| !**hit)
            .take(MISSED_LISTED)
            .map(|(start, _)| format!("{:#x}", base + start))
            .collect()
    }
}
