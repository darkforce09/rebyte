//! Deterministic 256-seed IEEE-754 corner-case bank for strict floating-point audits.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use super::emulation_threads::run_on_emulation_threads;
use super::report::{Options, ProgressCallback, Report};
use super::run_accumulator::RunAccumulator;
use super::seed_eval::{SeedContext, SeedOutcome, eval_seed_with_overrides};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::LinkedRecomp;
use crate::engines::binary::signature::{Signature, SlotKind};
use crate::engines::emulator::seeded_values::Rng;
use crate::engines::emulator::{Emulator, Overrides};

/// Number of deterministic IEEE-754 corner-case seeds exercised in strict-float audit mode.
pub const STRICT_FLOAT_BANK_SEEDS: usize = 256;

/// Base seed namespace for strict-float corner-bank runs (disjoint from random `1..=5000` seeds).
const BANK_SEED_BASE: u64 = 0x7f54_0000;

/// Single-precision IEEE-754 corner values covering signed zeros, subnormals, extremes,
/// infinities, quiet/signaling NaN payloads, rounding boundaries, and cancellation operands.
const F32_CORNERS: [u32; 32] = [
    0x0000_0000, // +0.0f
    0x8000_0000, // -0.0f
    0x0000_0001, // +min subnormal (~1.4e-45f)
    0x8000_0001, // -min subnormal
    0x0000_0047, // +subnormal (~1e-40f)
    0x8000_0047, // -subnormal (~-1e-40f)
    0x0080_0000, // +FLT_MIN
    0x8080_0000, // -FLT_MIN
    0x7f7f_ffff, // +FLT_MAX
    0xff7f_ffff, // -FLT_MAX
    0x7f80_0000, // +Inf
    0xff80_0000, // -Inf
    0x7fc0_0000, // +qNaN canonical
    0xffc0_0000, // -qNaN
    0x7fc0_0001, // qNaN payload=1
    0x7f80_0001, // sNaN payload=1
    0x3f80_0000, // +1.0f
    0xbf80_0000, // -1.0f
    0x3f80_0001, // 1.0f + 2^-23
    0x3380_0000, // 2^-24 (half-ULP rounding boundary at 1.0f)
    0x3f7f_ffff, // 1.0f - 2^-24
    0x4b18_9680, // +1e7f (cancellation / reassociation)
    0xcb18_9680, // -1e7f
    0x3dcc_cccd, // +0.1f
    0x3eaa_aaab, // 1.0f / 3.0f
    0x4040_0000, // 3.0f
    0x3f00_0000, // 0.5f
    0x4000_0000, // 2.0f
    0x4b7f_ffff, // 2^24 - 1 (exact integer boundary)
    0x4b80_0000, // 2^24 (rounding boundary)
    0x3400_0000, // 2^-23 (1 ULP at 1.0f)
    0xb380_0000, // -2^-24
];

/// Double-precision IEEE-754 corner values matching [`F32_CORNERS`] in 64-bit precision.
const F64_CORNERS: [u64; 32] = [
    0x0000_0000_0000_0000, // +0.0
    0x8000_0000_0000_0000, // -0.0
    0x0000_0000_0000_0001, // +min subnormal
    0x8000_0000_0000_0001, // -min subnormal
    0x0000_0000_0001_3587, // +subnormal (~1e-310)
    0x8000_0000_0001_3587, // -subnormal (~-1e-310)
    0x0010_0000_0000_0000, // +DBL_MIN
    0x8010_0000_0000_0000, // -DBL_MIN
    0x7fef_ffff_ffff_ffff, // +DBL_MAX
    0xffef_ffff_ffff_ffff, // -DBL_MAX
    0x7ff0_0000_0000_0000, // +Inf
    0xfff0_0000_0000_0000, // -Inf
    0x7ff8_0000_0000_0000, // +qNaN canonical
    0xfff8_0000_0000_0000, // -qNaN
    0x7ff8_0000_0000_0001, // qNaN payload=1
    0x7ff0_0000_0000_0001, // sNaN payload=1
    0x3ff0_0000_0000_0000, // +1.0
    0xbff0_0000_0000_0000, // -1.0
    0x3ff0_0000_0000_0001, // 1.0 + 2^-52
    0x3ca0_0000_0000_0000, // 2^-53 (half-ULP rounding boundary at 1.0)
    0x3fef_ffff_ffff_ffff, // 1.0 - 2^-53
    0x430c_6bf5_2634_0000, // +1e15 (cancellation / reassociation)
    0xc30c_6bf5_2634_0000, // -1e15
    0x3fb9_9999_9999_999a, // +0.1
    0x3fd5_5555_5555_5555, // 1.0 / 3.0
    0x4008_0000_0000_0000, // 3.0
    0x3fe0_0000_0000_0000, // 0.5
    0x4000_0000_0000_0000, // 2.0
    0x3e70_0000_0000_0000, // 2^-24 (f32 boundary in f64)
    0x3ff0_0000_2000_0000, // 1.0 + 2^-24
    0x3cb0_0000_0000_0000, // 2^-52
    0xbca0_0000_0000_0000, // -2^-53
];

/// Curated pair indices into `F32_CORNERS`/`F64_CORNERS` targeting signed-zero, rounding
/// boundary (`1.0 + 2^-24`), near-cancellation, NaN propagation, and overflow/underflow.
const CORNER_PAIRS: [(usize, usize); 16] = [
    (0, 1),   // (+0.0, -0.0)
    (1, 0),   // (-0.0, +0.0)
    (1, 1),   // (-0.0, -0.0)
    (16, 19), // (1.0, 2^-24) rounding boundary
    (16, 31), // (1.0, -2^-24)
    (18, 19), // (1.0 + ULP, half-ULP)
    (21, 23), // (1e7, 0.1) near-cancellation / reassociation
    (21, 22), // (1e7, -1e7) exact cancellation
    (8, 8),   // (MAX, MAX) overflow
    (8, 9),   // (MAX, -MAX)
    (4, 5),   // (+subnormal, -subnormal)
    (24, 25), // (1/3, 3.0) reciprocal-mul drift
    (12, 16), // (qNaN, 1.0)
    (16, 14), // (1.0, qNaN payload=1)
    (15, 16), // (sNaN, 1.0)
    (10, 11), // (+Inf, -Inf) -> NaN
];

/// Curated triple indices into `F32_CORNERS`/`F64_CORNERS` targeting FMA contraction
/// (`a * b + c`) and non-associative reassociation (`(a + b) + c` vs `a + (b + c)`).
const CORNER_TRIPLES: [(usize, usize, usize); 16] = [
    (18, 20, 17), // (1 + 2^-23, 1 - 2^-24, -1.0) FMA cancellation
    (21, 22, 23), // (1e7, -1e7, 0.1) non-associative
    (23, 21, 22), // (0.1, 1e7, -1e7)
    (24, 25, 17), // (1/3, 3.0, -1.0) FMA vs mul+add
    (8, 26, 8),   // (MAX, 0.5, MAX) intermediate scaling
    (4, 27, 5),   // (+subnormal, 2.0, -subnormal)
    (16, 19, 19), // (1.0, 2^-24, 2^-24) double rounding
    (19, 19, 16), // (2^-24, 2^-24, 1.0) reassociation changes rounding
    (1, 16, 0),   // (-0.0, 1.0, +0.0) signed-zero FMA
    (0, 17, 1),   // (+0.0, -1.0, -0.0)
    (28, 16, 26), // (2^24-1, 1.0, 0.5) tie-to-even boundary
    (29, 16, 26), // (2^24, 1.0, 0.5)
    (6, 26, 2),   // (MIN_NORMAL, 0.5, min_subnormal)
    (10, 0, 16),  // (+Inf, +0.0, 1.0) -> NaN
    (12, 13, 14), // (qNaN, -qNaN, qNaN payload)
    (16, 30, 19), // (1.0, 1 ULP, 0.5 ULP)
];

/// Builds extra memory-seeding float constants so pointer-based float/SSE functions also receive
/// IEEE-754 corner values in memory slots during strict-float audits.
pub(super) fn strict_extra_floats(base: &[f64]) -> Vec<f64> {
    const MEM_CORNERS: [f64; 14] = [
        0.0,
        -0.0,
        1e-40,
        -1e-40,
        f32::MIN_POSITIVE as f64,
        f32::MAX as f64,
        f32::MIN as f64,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        1.0 + 5.960_464_477_539_063e-8, // 1.0 + 2^-24
        1e7,
        0.1,
        1.0 / 3.0,
    ];
    let mut out = Vec::with_capacity(base.len() + MEM_CORNERS.len());
    out.extend_from_slice(base);
    out.extend_from_slice(&MEM_CORNERS);
    out
}

/// Returns the deterministic `(seed, overrides)` pair for corner-bank index `idx` in `0..256`.
pub fn bank_seed_overrides(idx: usize, own: Option<&Signature>) -> (u64, Overrides) {
    let seed = BANK_SEED_BASE + (idx as u64);
    let Some(sig) = own else {
        return (seed, Overrides::default());
    };
    let float_slots: Vec<(usize, u32)> = sig
        .slots
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot.kind == SlotKind::Float)
        .map(|(pos, slot)| (pos, slot.bits))
        .collect();
    if float_slots.is_empty() {
        return (seed, Overrides::default());
    }
    let corner_bits = |corner_idx: usize, bits: u32| -> u64 {
        let i = corner_idx % F32_CORNERS.len();
        if bits <= 32 {
            u64::from(F32_CORNERS[i])
        } else {
            F64_CORNERS[i]
        }
    };
    let mut rng = Rng::new(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(17));
    let mut args = Vec::with_capacity(float_slots.len());
    if idx < 32 {
        // Direct single-value sweep across every IEEE-754 corner value.
        for (k, &(pos, bits)) in float_slots.iter().enumerate() {
            let ci = (idx + k * 7) % F32_CORNERS.len();
            args.push((pos, corner_bits(ci, bits)));
        }
    } else if idx < 96 {
        // Rounding-boundary, signed-zero, and cancellation pairs rotated across slots.
        let pair_idx = (idx - 32) % CORNER_PAIRS.len();
        let rot = (idx - 32) / CORNER_PAIRS.len();
        let (a, b) = CORNER_PAIRS[pair_idx];
        for (k, &(pos, bits)) in float_slots.iter().enumerate() {
            let ci = match (k + rot) % 3 {
                0 => a,
                1 => b,
                _ => (a + b + rot) % F32_CORNERS.len(),
            };
            args.push((pos, corner_bits(ci, bits)));
        }
    } else if idx < 160 {
        // FMA-sensitive and non-associative triples `(a, b, c)` rotated across slots.
        let triple_idx = (idx - 96) % CORNER_TRIPLES.len();
        let rot = (idx - 96) / CORNER_TRIPLES.len();
        let (a, b, c) = CORNER_TRIPLES[triple_idx];
        for (k, &(pos, bits)) in float_slots.iter().enumerate() {
            let ci = match (k + rot) % 3 {
                0 => a,
                1 => b,
                _ => c,
            };
            args.push((pos, corner_bits(ci, bits)));
        }
    } else {
        // Deterministic multi-slot cross-combinations of corner values.
        for &(pos, bits) in &float_slots {
            let ci = rng.below(F32_CORNERS.len() as u64) as usize;
            args.push((pos, corner_bits(ci, bits)));
        }
    }
    (
        seed,
        Overrides {
            args,
            ..Overrides::default()
        },
    )
}

/// Executes all [`STRICT_FLOAT_BANK_SEEDS`] deterministic IEEE-754 corner-case inputs.
/// Returns `Ok(Some(report))` on the first divergence, otherwise updates `acc` (and sets
/// `*done = true` on timeout or cancellation) and returns `Ok(None)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_strict_float_bank(
    orig: &Arc<OrigImage>,
    linked: &LinkedRecomp,
    ctx: &SeedContext<'_>,
    own: Option<&Signature>,
    symbols: &HashMap<String, u64>,
    undecorated: &HashMap<String, String>,
    options: &Options,
    started: Instant,
    acc: &mut RunAccumulator<'_>,
    progress: Option<ProgressCallback<'_>>,
    done: &mut bool,
) -> Result<Option<Report>, crate::Error> {
    let parent_ctx = rebyte_core::job_context::capture();
    let results: Result<Vec<(Overrides, SeedOutcome)>, crate::Error> =
        run_on_emulation_threads(|| {
            rebyte_core::job_context::with_context(parent_ctx, || {
                Emulator::with_cached(orig.clone(), linked, |emulator| {
                    let mut out = Vec::with_capacity(STRICT_FLOAT_BANK_SEEDS);
                    for idx in 0..STRICT_FLOAT_BANK_SEEDS {
                        if rebyte_core::job_context::is_immediate_stop() {
                            break;
                        }
                        if idx & 15 == 0 && started.elapsed().as_secs_f64() > options.seconds {
                            break;
                        }
                        let (seed, overrides) = bank_seed_overrides(idx, own);
                        let ov_ref = (!overrides.is_empty()).then_some(&overrides);
                        let outcome = eval_seed_with_overrides(emulator, ctx, seed, ov_ref, true);
                        let is_diff = matches!(outcome, SeedOutcome::Differs { .. });
                        out.push((overrides, outcome));
                        if is_diff {
                            break;
                        }
                    }
                    out
                })
            })
        });
    let pairs = results?;
    let ran = pairs.len();
    for (overrides, outcome) in pairs {
        match outcome {
            SeedOutcome::Differs { seed, detail } => {
                let ov_ref = (!overrides.is_empty()).then_some(&overrides);
                let divergence = super::super::divergence::diagnose_seed_with_overrides(
                    orig,
                    ctx,
                    seed,
                    ov_ref,
                    symbols,
                    undecorated,
                )
                .ok();
                return Ok(Some(acc.build_diff_report(
                    seed,
                    detail,
                    "strict-float corner bank divergence",
                    started.elapsed().as_secs_f64(),
                    own,
                    divergence,
                )));
            }
            SeedOutcome::Skipped { status, .. } => {
                acc.record_status(status);
                acc.skipped += 1;
            }
            SeedOutcome::Agreed {
                seed,
                status,
                covered,
            } => {
                acc.record_status(status);
                acc.counted += 1;
                if acc.tracker.add_blocks(&covered) && acc.corpus_seeds.len() < 128 {
                    acc.corpus_seeds.push((seed, covered));
                }
            }
        }
    }
    if let Some(tick) = progress {
        tick.0(acc.counted as u64, options.runs);
    }
    if ran < STRICT_FLOAT_BANK_SEEDS {
        if rebyte_core::job_context::is_immediate_stop() {
            acc.stopped = "cancelled";
            *done = true;
        } else if started.elapsed().as_secs_f64() > options.seconds {
            acc.stopped = "time budget";
            *done = true;
        }
    }
    Ok(None)
}
