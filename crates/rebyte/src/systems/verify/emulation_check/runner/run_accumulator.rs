//! Aggregates per-seed outcomes into coverage counts, status totals, and first-difference reports.

use std::collections::{HashMap, HashSet};

use super::coverage_tracker::CoverageTracker;
use super::report::{Options, ProgressCallback, Report};
use super::seed_eval::SeedOutcome;
use super::seed_loop::round3;
use crate::engines::binary::signature::Signature;
use crate::engines::emulator::Status;

pub(crate) struct RunAccumulator<'a> {
    pub(crate) tracker: CoverageTracker<'a>,
    pub(crate) counted: usize,
    pub(crate) skipped: usize,
    statuses: [usize; 3],
    pub(crate) stopped: &'static str,
    pub(crate) diff_report: Option<Report>,
    pub(crate) corpus_seeds: Vec<(u64, HashSet<(u64, u32)>)>,
}

impl<'a> RunAccumulator<'a> {
    pub(super) fn new(starts: &'a [u64]) -> Self {
        Self {
            tracker: CoverageTracker::new(starts),
            counted: 0,
            skipped: 0,
            statuses: [0; 3],
            stopped: "all runs done",
            diff_report: None,
            corpus_seeds: Vec::new(),
        }
    }

    pub(crate) fn record_status(&mut self, status: Status) {
        let idx = match status {
            Status::Ok => 0,
            Status::Hang => 1,
            Status::Fault => 2,
        };
        self.statuses[idx] += 1;
    }

    pub(crate) fn fault_count(&self) -> usize {
        self.statuses[2]
    }

    pub(super) fn statuses_map(&self) -> HashMap<String, usize> {
        const NAMES: [&str; 3] = ["ok", "hang", "fault"];
        let mut out = HashMap::new();
        for (name, &count) in NAMES.iter().zip(self.statuses.iter()) {
            if count > 0 {
                out.insert((*name).to_string(), count);
            }
        }
        out
    }

    pub(super) fn build_diff_report(
        &self,
        seed: u64,
        detail: Vec<String>,
        stopped: &str,
        elapsed_secs: f64,
        own: Option<&Signature>,
        divergence: Option<super::report::Divergence>,
    ) -> Report {
        Report {
            verdict: "differs".to_string(),
            seed,
            detail,
            runs: self.counted,
            skipped: self.skipped,
            coverage: round3(self.tracker.ratio()),
            missed: Vec::new(),
            missed_total: 0,
            statuses: self.statuses_map(),
            stopped: stopped.to_string(),
            seconds: (elapsed_secs * 10.0).round() / 10.0,
            signature: own.map(|sig| sig.text.clone()).unwrap_or_default(),
            cached: false,
            divergence,
        }
    }

    pub(super) fn apply(
        &mut self,
        outcome: SeedOutcome,
        options: &Options,
        own: Option<&Signature>,
        progress: Option<ProgressCallback<'_>>,
    ) -> bool {
        match outcome {
            SeedOutcome::Skipped { seed, status, .. } => {
                self.record_status(status);
                self.skipped += 1;
                if seed % 250 == 0
                    && let Some(tick) = progress
                {
                    tick.0(seed, options.runs);
                }
            }
            SeedOutcome::Agreed {
                seed,
                status,
                covered,
            } => {
                self.record_status(status);
                self.counted += 1;
                if self.tracker.add_blocks(&covered) && self.corpus_seeds.len() < 128 {
                    self.corpus_seeds.push((seed, covered));
                }
                if self.tracker.all_reached() && self.counted as u64 >= options.min_runs {
                    self.stopped = "every instruction reached";
                    return true;
                }
                if seed % 250 == 0
                    && let Some(tick) = progress
                {
                    tick.0(seed, options.runs);
                }
            }
            SeedOutcome::Differs { seed, detail } => {
                self.diff_report = Some(Report {
                    verdict: "differs".to_string(),
                    seed,
                    detail,
                    runs: self.counted,
                    skipped: 0,
                    coverage: round3(self.tracker.ratio()),
                    missed: Vec::new(),
                    missed_total: 0,
                    statuses: HashMap::new(),
                    stopped: String::new(),
                    seconds: 0.0,
                    signature: own.map(|own| own.text.clone()).unwrap_or_default(),
                    cached: false,
                    divergence: None,
                });
                return true;
            }
        }
        false
    }
}
