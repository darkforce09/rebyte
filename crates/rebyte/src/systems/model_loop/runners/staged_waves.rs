//! Decoupled pure per-model/effort wave execution (ladder `staged_waves`) to eliminate both
//! head-of-line blocking on slow high/xhigh tail stragglers and cross-effort warm-session thrashing:
//!
//! - **Pure Effort Waves (`Wave 1 = low`, `Wave 2 = medium`, `Wave 3 = high`, ...):** Contiguous
//!   steps share a wave only when they run the exact same `(provider, model, effort)`. Every wave
//!   therefore runs its step at `step_idx == 0`, granting `medium` (and `high`/`xhigh`) the same
//!   cross-unit warm session reuse as `low` instead of discarding warm sessions mid-unit.
//! - **Between Waves:** Runs a zero-token clone propagation pass across the target units after
//!   early waves and resets worker warm sessions cleanly before switching effort tiers.
//! - **Final Wave:** Attaches optional agent escalation and git commit on the last wave.

use super::super::state::{RunOptions, bump_worker_warm_epoch};
use super::run::run_single_pass;
use crate::engines::llm::catalog::LadderStep;
use crate::systems::pattern_generator::{self, GenOptions, MAX_CLONE_BYTES};
use crate::systems::selection::Picked;

fn describe_steps(steps: &[LadderStep]) -> String {
    steps
        .iter()
        .map(|step| {
            let cap = step
                .max_bytes
                .map_or_else(|| "*".to_string(), |max| max.to_string());
            format!("{} {}:{}@{cap}", step.stored_label, step.model, step.tries)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Partitions `steps` into ordered pure per-`ModelRef` waves preserving every step's exact size
/// bounds, tries, and `stored_label`:
/// - Contiguous steps with the identical `(provider, model, effort)` remain in one wave.
/// - Any switch in model or effort starts a new wave so every effort tier executes at
///   `step_idx == 0` with full cross-unit warm session reuse (no mid-unit `low -> medium` thrash).
pub(in crate::systems::model_loop) fn partition_waves(
    steps: &[LadderStep],
) -> Vec<Vec<LadderStep>> {
    if steps.len() <= 1 {
        return vec![steps.to_vec()];
    }
    let mut waves: Vec<Vec<LadderStep>> = Vec::with_capacity(steps.len());
    for step in steps {
        if let Some(last_wave) = waves.last_mut()
            && last_wave
                .first()
                .is_some_and(|first| first.model == step.model)
        {
            last_wave.push(step.clone());
        } else {
            waves.push(vec![step.clone()]);
        }
    }
    waves
}

/// Runs decoupled effort-tiered waves when the ladder has `>= 2` distinct model/effort waves.
pub(super) fn run_staged_waves(options: &RunOptions, picked: &Picked) -> Result<i32, crate::Error> {
    let waves = partition_waves(&options.ladder.steps);
    if waves.len() <= 1 {
        return run_single_pass(options, picked);
    }

    // Share one cross-wave handoff table across all waves so Wave N+1 receives Wave N's
    // draft + verification feedback and skips functions proven unfixable in earlier waves.
    let shared_prior = options.prior_summaries.clone();
    let last_idx = waves.len() - 1;
    let mut last_rc = 0;
    for (idx, wave_steps) in waves.into_iter().enumerate() {
        let is_first = idx == 0;
        let is_last = idx == last_idx;
        let mut wave_opts = options.clone();
        wave_opts.prior_summaries = shared_prior.clone();
        wave_opts.ladder.steps = wave_steps;
        wave_opts.agent = is_last && options.agent;
        wave_opts.commit = is_last && options.commit;
        let phase = if is_first {
            "fast pass, zero HOL blocking"
        } else {
            "pure effort wave"
        };
        rebyte_core::job_context::emit_stdout(format!(
            "=== Staged Wave {} ({phase}): {} ===",
            idx + 1,
            describe_steps(&wave_opts.ladder.steps)
        ));
        bump_worker_warm_epoch();
        last_rc = run_single_pass(&wave_opts, picked)?;
        if last_rc != 0 || rebyte_core::job_context::is_stop_requested() {
            return Ok(last_rc);
        }
        // Zero-token clone cascade after early waves so newly solved exemplars propagate before
        // spending higher-effort tokens on identical/constant-varying siblings.
        if !is_last
            && idx <= 1
            && pattern_generator::clones_on()
            && !options.selection.names.is_empty()
        {
            let gen_opts = GenOptions {
                max_bytes: picked.filter.max_bytes.min(MAX_CLONE_BYTES),
                jobs: options.jobs.max(4),
                dry_run: false,
                no_clones: false,
            };
            let _ = pattern_generator::run_gen(&options.selection.names, &gen_opts);
        }
    }
    Ok(last_rc)
}
