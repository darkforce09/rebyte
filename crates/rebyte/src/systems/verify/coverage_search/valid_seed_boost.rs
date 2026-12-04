//! Valid-seed boost pass for high-fault-rate functions that reached 100% instruction coverage
//! with fewer than `min_runs.min(200)` non-skipped runs, plus high-fault corpus bootstrapping.
//!
//! **Soundness invariant:** Every boosted input executes `orig` and `recomp` side by side via
//! [`eval_seed_with_overrides`]; any single behavioral divergence immediately returns
//! [`CoverageOutcome::Diff`].

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use super::search::{CoverageOutcome, GuidedDiff, GuidedRunner, MAX_CORPUS, canonical_overrides};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::signature::SlotKind;
use crate::engines::emulator::{Emulator, Overrides, ValueSourceBias};
use crate::systems::verify::emulation_check::{
    Options, RunAccumulator, SeedContext, SeedOutcome, eval_seed_with_overrides,
};

/// Maximum additional twin-runs executed by [`boost_valid_runs`].
const MAX_BOOST_ATTEMPTS: usize = 1200;
/// Base seed offset isolating valid-seed boost runs from Phase 1 and Phase 2 seed numbers.
const BOOST_SEED_BASE: u64 = 10_000;

const SCALAR_INT_PROBES: &[u64] = &[
    0,
    1,
    2,
    3,
    7,
    15,
    32,
    0x7f,
    0xff,
    0x100,
    0x1000,
    0xffff_ffff,
];
const SCALAR_F32_PROBES: &[u64] = &[
    0x0000_0000, // 0.0f
    0x3f80_0000, // 1.0f
    0xbf80_0000, // -1.0f
    0x3f00_0000, // 0.5f
    0x4020_0000, // 2.5f
    0x42c8_0000, // 100.0f
];
const SCALAR_F64_PROBES: &[u64] = &[
    0x0000_0000_0000_0000, // 0.0
    0x3ff0_0000_0000_0000, // 1.0
    0xbff0_0000_0000_0000, // -1.0
    0x3fe0_0000_0000_0000, // 0.5
    0x4004_0000_0000_0000, // 2.5
    0x4059_0000_0000_0000, // 100.0
];

/// When Phase 1 reached every instruction (`coverage == 1.0`) yet accumulated fewer than
/// `min_runs.min(200)` valid (non-faulting, non-hanging) runs, runs deterministic non-null
/// pointer-biased and corpus-perturbed twin-runs to verify behavioral equivalence across at
/// least `min_runs.min(200)` agreed executions.
pub(crate) fn boost_valid_runs<'a>(
    orig: &'a Arc<OrigImage>,
    ctx: &'a SeedContext<'a>,
    options: &'a Options,
    started: Instant,
    acc: &mut RunAccumulator<'a>,
) -> Result<CoverageOutcome, crate::Error> {
    let target_runs = options.min_runs.min(200) as usize;
    if acc.counted >= target_runs {
        return Ok(CoverageOutcome::Finished);
    }
    if rebyte_core::job_context::is_immediate_stop() {
        return Ok(CoverageOutcome::Cancelled);
    }
    if started.elapsed().as_secs_f64() > options.seconds {
        return Ok(CoverageOutcome::TimedOut);
    }

    let valid_seeds: Vec<u64> = acc
        .corpus_seeds
        .iter()
        .map(|(seed, _)| *seed)
        .take(32)
        .collect();
    let use_extra = !ctx.extra_ptrs.is_empty();

    // Build deterministic non-faulting bias profiles (high valid pointer density, non-zero
    // fields, alternating real vs seeded globals) that avoid null/unaligned dereference traps
    // while exercising diverse concrete values across all inputs.
    let profiles: [ValueSourceBias; 8] = [
        ValueSourceBias {
            zero_pct: Some(0),
            ptr_pct: Some(100),
            real_globals: Some(false),
            use_extra_ptrs: use_extra,
        },
        ValueSourceBias {
            zero_pct: Some(0),
            ptr_pct: Some(100),
            real_globals: Some(true),
            use_extra_ptrs: use_extra,
        },
        ValueSourceBias {
            zero_pct: Some(10),
            ptr_pct: Some(95),
            real_globals: Some(false),
            use_extra_ptrs: use_extra,
        },
        ValueSourceBias {
            zero_pct: Some(10),
            ptr_pct: Some(95),
            real_globals: Some(true),
            use_extra_ptrs: use_extra,
        },
        ValueSourceBias {
            zero_pct: Some(25),
            ptr_pct: Some(90),
            real_globals: Some(false),
            use_extra_ptrs: false,
        },
        ValueSourceBias {
            zero_pct: Some(25),
            ptr_pct: Some(90),
            real_globals: Some(true),
            use_extra_ptrs: false,
        },
        ValueSourceBias {
            zero_pct: Some(50),
            ptr_pct: Some(100),
            real_globals: Some(false),
            use_extra_ptrs: use_extra,
        },
        ValueSourceBias {
            zero_pct: Some(0),
            ptr_pct: Some(80),
            real_globals: Some(true),
            use_extra_ptrs: false,
        },
    ];

    let mut candidates: Vec<(u64, Overrides)> = Vec::with_capacity(MAX_BOOST_ATTEMPTS);
    let mut seen: HashSet<(u64, Overrides)> = HashSet::new();

    // 0. Witness-preserving scalar perturbations: keep each passing witness seed's valid pointer
    //    graph intact while varying non-pointer scalar arguments across distinct concrete probes.
    if let Some(sig) = ctx.own {
        let scalar_slots: Vec<(usize, SlotKind, u32)> = sig
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| matches!(s.kind, SlotKind::Int | SlotKind::Float))
            .map(|(idx, s)| (idx, s.kind, s.bits))
            .collect();
        for &witness in &valid_seeds {
            for &(slot_idx, kind, bits) in &scalar_slots {
                let probes = match kind {
                    SlotKind::Float if bits <= 32 => SCALAR_F32_PROBES,
                    SlotKind::Float => SCALAR_F64_PROBES,
                    _ => SCALAR_INT_PROBES,
                };
                for &val in probes {
                    if candidates.len() >= MAX_BOOST_ATTEMPTS {
                        break;
                    }
                    let ov = canonical_overrides(Overrides {
                        args: vec![(slot_idx, val)],
                        ..Overrides::default()
                    });
                    if seen.insert((witness, ov.clone())) {
                        candidates.push((witness, ov));
                    }
                }
            }
        }
    }

    // 1. Re-seed around known non-faulting Phase 1 witness seeds with pointer-heavy biases.
    for &witness in &valid_seeds {
        for bias in &profiles {
            if candidates.len() >= MAX_BOOST_ATTEMPTS {
                break;
            }
            let ov = canonical_overrides(Overrides {
                value_bias: *bias,
                ..Overrides::default()
            });
            if seen.insert((witness, ov.clone())) {
                candidates.push((witness, ov));
            }
        }
    }

    // 2. Fresh deterministic seeds under non-null pointer-heavy biases up to MAX_BOOST_ATTEMPTS.
    let base = options.runs.saturating_add(BOOST_SEED_BASE);
    let mut idx = 0u64;
    while candidates.len() < MAX_BOOST_ATTEMPTS {
        let bias = profiles[(idx as usize) % profiles.len()];
        let seed = base.saturating_add(idx);
        let ov = canonical_overrides(Overrides {
            value_bias: bias,
            ..Overrides::default()
        });
        if seen.insert((seed, ov.clone())) {
            candidates.push((seed, ov));
        }
        idx += 1;
    }

    let mut timed_out = false;
    let mut cancelled = false;
    let diff: Option<GuidedDiff> = Emulator::with_cached(orig.clone(), ctx.linked, |emulator| {
        for (i, (seed, ov)) in candidates.into_iter().enumerate() {
            if acc.counted >= target_runs {
                break;
            }
            if rebyte_core::job_context::is_immediate_stop() {
                cancelled = true;
                break;
            }
            if (i & 7) == 0 && started.elapsed().as_secs_f64() > options.seconds {
                timed_out = true;
                break;
            }
            let ov_ref = (!ov.is_empty()).then_some(&ov);
            match eval_seed_with_overrides(emulator, ctx, seed, ov_ref, false) {
                SeedOutcome::Skipped { status, .. } => {
                    acc.record_status(status);
                    acc.skipped += 1;
                }
                SeedOutcome::Agreed { status, .. } => {
                    acc.record_status(status);
                    acc.counted += 1;
                }
                SeedOutcome::Differs { seed, detail } => {
                    return Some(GuidedDiff {
                        seed,
                        overrides: ov,
                        detail,
                    });
                }
            }
        }
        None
    })?;

    if let Some(d) = diff {
        return Ok(CoverageOutcome::Diff(d));
    }
    if cancelled || rebyte_core::job_context::is_immediate_stop() {
        return Ok(CoverageOutcome::Cancelled);
    }
    if timed_out && acc.counted < target_runs {
        return Ok(CoverageOutcome::TimedOut);
    }
    Ok(CoverageOutcome::Finished)
}

/// High-fault corpus bootstrap invoked inside `pointer_burst_stage` when Phase 1 skipped/faulted
/// `> 66%` of runs and left `< 8` valid corpus seeds on a `not-covered` function. Runs 16
/// deterministic non-null pointer-biased seeds so Stage B frontier mutation has valid witnesses.
pub(super) fn high_fault_corpus_bootstrap(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
) -> Option<GuidedDiff> {
    if runner.corpus.len() >= 8 || runner.corpus.len() >= MAX_CORPUS || !runner.budget_left() {
        return None;
    }
    let total = runner.acc.counted.saturating_add(runner.acc.skipped);
    if total < 16 || runner.acc.skipped.saturating_mul(3) <= total.saturating_mul(2) {
        return None;
    }
    let base = runner.options.runs.saturating_add(BOOST_SEED_BASE + 2_000);
    let use_extra = !runner.ctx.extra_ptrs.is_empty();
    let batch: Vec<(u64, Overrides)> = (0..16u64)
        .map(|i| {
            (
                base + i,
                Overrides {
                    value_bias: ValueSourceBias {
                        zero_pct: Some(if i % 4 == 0 { 10 } else { 0 }),
                        ptr_pct: Some(100),
                        real_globals: Some(i % 2 == 1),
                        use_extra_ptrs: use_extra && (i % 3 != 0),
                    },
                    ..Overrides::default()
                },
            )
        })
        .collect();
    runner.try_run_batch(emulator, batch)
}
