//! The `run` command's arguments (clap and daemon job parameters alike), the resolved run
//! options, and per-unit worker jobs.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use clap::Args;
use clap::builder::RangedU64ValueParser;
use serde::{Deserialize, Serialize};

use crate::engines::llm::catalog::{Ladder, LadderSelection};
use crate::systems::selection::{FunctionFilter, Selection};

/// Shared cross-wave handoff table storing each unsolved function's formatted prior-wave summary
/// (best draft + verification feedback) and fast-aborted addresses so Wave N+1 builds on Wave N
/// instead of starting blind or retrying proven 0%-yield clashes.
#[derive(Debug, Clone, Default)]
pub struct PriorSummaries {
    summaries: Arc<Mutex<HashMap<u64, String>>>,
    aborted: Arc<Mutex<HashSet<u64>>>,
}

impl PriorSummaries {
    /// Returns the stored prior-wave summary for `address`, if any.
    pub fn get(&self, address: u64) -> Option<String> {
        self.summaries
            .lock()
            .ok()
            .and_then(|map| map.get(&address).cloned())
    }

    /// Records the formatted prior-wave summary for `address` so later waves build on it.
    pub fn insert(&self, address: u64, summary: String) {
        if let Ok(mut map) = self.summaries.lock() {
            map.insert(address, summary);
        }
    }

    /// Removes any stored prior-wave summary once `address` has been accepted.
    pub fn remove(&self, address: u64) {
        if let Ok(mut map) = self.summaries.lock() {
            map.remove(&address);
        }
    }

    /// Marks `address` as fast-aborted so subsequent staged waves skip it at zero tokens.
    pub fn mark_aborted(&self, address: u64) {
        if let Ok(mut set) = self.aborted.lock() {
            set.insert(address);
        }
    }

    /// Returns `true` if an earlier staged wave fast-aborted `address`.
    pub fn is_aborted(&self, address: u64) -> bool {
        self.aborted
            .lock()
            .ok()
            .is_some_and(|set| set.contains(&address))
    }
}

/// Arguments of `rebyte run`, parsed by clap and carried unchanged as the job's parameters.
#[derive(Args, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunArgs {
    #[command(flatten)]
    #[serde(flatten)]
    pub selection: Selection,
    #[command(flatten)]
    #[serde(flatten)]
    pub ladder: LadderSelection,
    /// Start at this step of those that apply to a function's size (1 = the first).
    #[arg(long, value_name = "N", default_value_t = 1, value_parser = RangedU64ValueParser::<u64>::new().range(1..))]
    pub from_step: u64,
    /// Escalate functions the model steps leave unsolved to the ladder's agent stage.
    #[arg(long, overrides_with = "no_agent")]
    pub agent: bool,
    /// Leave unsolved functions to the next run (the default).
    #[arg(long, overrides_with = "agent")]
    #[serde(skip)]
    pub no_agent: bool,
    /// Max checker runs per function in the agent stage (default: the ladder's budget).
    #[arg(long, value_name = "N", value_parser = RangedU64ValueParser::<u64>::new().range(1..))]
    pub agent_budget: Option<u64>,
    /// Units worked at the same time.
    #[arg(long, value_name = "N", default_value_t = 1, value_parser = RangedU64ValueParser::<usize>::new().range(1..))]
    pub jobs: usize,
    /// Functions worked in parallel inside one unit.
    #[arg(long, value_name = "N", default_value_t = 1, value_parser = RangedU64ValueParser::<usize>::new().range(1..))]
    pub unit_jobs: usize,
    /// Stop starting new work after this long.
    #[arg(long)]
    pub hours: Option<f64>,
    /// Stop after this many output tokens.
    #[arg(long)]
    pub token_budget: Option<u64>,
    /// Commit each area's files at the end (never pushes).
    #[arg(long)]
    pub commit: bool,
}

impl RunArgs {
    /// The run these arguments describe, its ladder checked against the catalog.
    pub fn options(&self) -> Result<RunOptions, crate::Error> {
        let mut ladder = self.ladder.resolve_active()?;
        if let Some(budget) = self.agent_budget {
            ladder.agent.budget = budget;
        }
        Ok(RunOptions {
            selection: self.selection.clone(),
            from_step: self.from_step,
            jobs: self.jobs,
            unit_jobs: self.unit_jobs,
            ladder,
            agent: self.agent,
            hours: self.hours,
            token_budget: self.token_budget,
            deadline: None,
            calls_offset: None,
            commit: self.commit,
            prior_summaries: PriorSummaries::default(),
        })
    }
}

/// Options for running the model loop over one selection.
#[derive(Debug, Clone)]
pub struct RunOptions {
    pub selection: Selection,
    /// First step (1-based) of those that apply to a function's size.
    pub from_step: u64,
    pub jobs: usize,
    /// Functions worked in parallel inside one unit (1 = serial).
    pub unit_jobs: usize,
    /// Model steps, header and agent stages, and stage switches of the run.
    pub ladder: Ladder,
    /// Escalate functions the model steps leave unsolved to the ladder's agent stage.
    pub agent: bool,
    pub hours: Option<f64>,
    pub token_budget: Option<u64>,
    /// Optional shared Unix-epoch deadline (overrides `hours` when provided by `band_sweep`).
    pub deadline: Option<f64>,
    /// Optional shared `calls.id` baseline (overrides `current_call_id()` when provided by `band_sweep`).
    pub calls_offset: Option<u64>,
    pub commit: bool,
    /// Cross-wave prior-step summaries and fast-abort markers shared across staged waves.
    pub prior_summaries: PriorSummaries,
}

/// Resolved per-unit worker options.
#[derive(Clone)]
pub struct JobOptions {
    pub filter: FunctionFilter,
    /// First step index (0-based) of those that apply to a function's size.
    pub first_step: usize,
    /// Outer parallel job count (`jobs.max(unit_jobs)`); enables one bounded uncontended
    /// emulator retry when a candidate times out under heavy parallel load.
    pub parallel_jobs: usize,
    pub unit_jobs: usize,
    pub ladder: Ladder,
    pub agent: bool,
    pub owner: String,
    pub deadline: Option<f64>,
    pub token_budget: Option<u64>,
    pub calls_offset: u64,
    pub prior_summaries: PriorSummaries,
}

/// One unit's work item submitted to the worker pool.
pub struct Job {
    pub area: String,
    pub stem: String,
    pub options: JobOptions,
}
