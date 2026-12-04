//! Three-stage coverage search strategies: pointer bursts, frontier mutations, and random edits.

use std::collections::HashMap;

use super::search::{
    GuidedDiff, GuidedRunner, MAX_HAVOC_RUNS, MAX_MUTATIONS_PER_CANDIDATE, MAX_OVERRIDE_DEPTH,
    active_frontiers, covers_offset, encode_int_le, has_reached_indirect_jump,
};
use super::targeted_mutations::{build_targeted_mutations, callee_wide_mutations, collect_hints};
use crate::engines::binary::disasm::{CondBranch, FunctionCfg};
use crate::engines::binary::signature::SlotKind;
use crate::engines::emulator::seeded_values::{ARENA, Rng, float_bits};
use crate::engines::emulator::{
    CallOverride, Emulator, Overrides, TracedRun, ValueSourceBias, is_overridable_mem,
};
use crate::systems::verify::emulation_check::SeedContext;

fn ptr_entry_slots(ctx: &SeedContext<'_>) -> Vec<usize> {
    let mut slots: Vec<usize> = if let Some(own) = ctx.own {
        own.slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == SlotKind::Int && s.bits == 64)
            .map(|(i, _)| i)
            .collect()
    } else {
        vec![0, 1, 2, 3]
    };
    // Try non-`this` pointer args first (e.g. `rdx` in RTTI `IsKindOf(const TypeInfo*)`) so we
    // don't needlessly point `this` at a read-only static descriptor.
    if slots.len() > 1 && slots[0] == 0 {
        slots.rotate_left(1);
    }
    slots
}

pub(super) fn pointer_burst_stage(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
) -> Option<GuidedDiff> {
    let base_seed = runner.options.runs.saturating_add(1);

    // 1. Direct injection of RIP-relative `lea` targets into 64-bit pointer entry args.
    let mut batch: Vec<(u64, Overrides)> = Vec::new();
    if !runner.ctx.extra_ptrs.is_empty() {
        let slots = ptr_entry_slots(runner.ctx);
        for &ptr in runner.ctx.extra_ptrs.iter().take(16) {
            for &slot_idx in &slots {
                let mut ov = Overrides::default();
                ov.args.push((slot_idx, ptr));
                batch.push((1, ov));
            }
        }
        // Pool burst with `use_extra_ptrs = true` (covers pointer comparisons read from memory).
        for offset in 0..24u64 {
            let mut ov = Overrides::default();
            ov.value_bias.use_extra_ptrs = true;
            batch.push((base_seed + offset, ov));
        }
    }
    if let Some(diff) = runner.try_run_batch(emulator, batch) {
        return Some(diff);
    }
    if !runner.budget_left() {
        return None;
    }

    // 2. Extreme ValueSourceBias profiles (zero-heavy, non-zero ints, real vs seeded globals).
    let profiles: [(u64, ValueSourceBias); 20] = [
        (
            100,
            ValueSourceBias {
                zero_pct: Some(100),
                real_globals: Some(false),
                ..ValueSourceBias::default()
            },
        ),
        (
            101,
            ValueSourceBias {
                zero_pct: Some(100),
                real_globals: Some(false),
                ..ValueSourceBias::default()
            },
        ),
        (
            102,
            ValueSourceBias {
                zero_pct: Some(100),
                real_globals: Some(true),
                ..ValueSourceBias::default()
            },
        ),
        (
            103,
            ValueSourceBias {
                zero_pct: Some(100),
                real_globals: Some(true),
                ..ValueSourceBias::default()
            },
        ),
        (
            104,
            ValueSourceBias {
                zero_pct: Some(80),
                real_globals: Some(false),
                ..ValueSourceBias::default()
            },
        ),
        (
            105,
            ValueSourceBias {
                zero_pct: Some(80),
                real_globals: Some(false),
                ..ValueSourceBias::default()
            },
        ),
        (
            106,
            ValueSourceBias {
                zero_pct: Some(80),
                real_globals: Some(true),
                ..ValueSourceBias::default()
            },
        ),
        (
            107,
            ValueSourceBias {
                zero_pct: Some(80),
                real_globals: Some(true),
                ..ValueSourceBias::default()
            },
        ),
        (
            108,
            ValueSourceBias {
                zero_pct: Some(50),
                ptr_pct: Some(0),
                real_globals: Some(false),
                use_extra_ptrs: false,
            },
        ),
        (
            109,
            ValueSourceBias {
                zero_pct: Some(50),
                ptr_pct: Some(0),
                real_globals: Some(true),
                use_extra_ptrs: false,
            },
        ),
        (
            110,
            ValueSourceBias {
                zero_pct: Some(0),
                ptr_pct: Some(0),
                real_globals: Some(false),
                use_extra_ptrs: false,
            },
        ),
        (
            111,
            ValueSourceBias {
                zero_pct: Some(0),
                ptr_pct: Some(0),
                real_globals: Some(false),
                use_extra_ptrs: false,
            },
        ),
        (
            112,
            ValueSourceBias {
                zero_pct: Some(0),
                ptr_pct: Some(0),
                real_globals: Some(true),
                use_extra_ptrs: false,
            },
        ),
        (
            113,
            ValueSourceBias {
                zero_pct: Some(0),
                ptr_pct: Some(0),
                real_globals: Some(true),
                use_extra_ptrs: false,
            },
        ),
        (
            114,
            ValueSourceBias {
                zero_pct: Some(0),
                ptr_pct: Some(100),
                real_globals: Some(false),
                use_extra_ptrs: !runner.ctx.extra_ptrs.is_empty(),
            },
        ),
        (
            115,
            ValueSourceBias {
                zero_pct: Some(0),
                ptr_pct: Some(100),
                real_globals: Some(true),
                use_extra_ptrs: !runner.ctx.extra_ptrs.is_empty(),
            },
        ),
        (
            116,
            ValueSourceBias {
                zero_pct: Some(90),
                ptr_pct: Some(100),
                real_globals: Some(false),
                use_extra_ptrs: false,
            },
        ),
        (
            117,
            ValueSourceBias {
                zero_pct: Some(90),
                ptr_pct: Some(100),
                real_globals: Some(true),
                use_extra_ptrs: false,
            },
        ),
        (
            118,
            ValueSourceBias {
                zero_pct: Some(25),
                ptr_pct: Some(80),
                real_globals: Some(false),
                use_extra_ptrs: !runner.ctx.extra_ptrs.is_empty(),
            },
        ),
        (
            119,
            ValueSourceBias {
                zero_pct: Some(25),
                ptr_pct: Some(80),
                real_globals: Some(true),
                use_extra_ptrs: !runner.ctx.extra_ptrs.is_empty(),
            },
        ),
    ];
    let mut profile_batch: Vec<(u64, Overrides)> = profiles
        .into_iter()
        .map(|(offset, bias)| {
            (
                base_seed + offset,
                Overrides {
                    value_bias: bias,
                    ..Overrides::default()
                },
            )
        })
        .collect();
    // When Phase 1 faulted >40% of runs (deep pointer-chain functions like `+0xc40`), add an
    // 8-seed high-pointer burst to bootstrap non-faulting corpus entries immediately.
    let faults = runner.acc.fault_count();
    let total = runner.acc.counted.saturating_add(runner.acc.skipped);
    if total >= 16 && faults.saturating_mul(5) > total.saturating_mul(2) {
        let use_extra = !runner.ctx.extra_ptrs.is_empty();
        for offset in 0..8u64 {
            profile_batch.push((
                base_seed + 130 + offset,
                Overrides {
                    value_bias: ValueSourceBias {
                        zero_pct: Some(0),
                        ptr_pct: Some(100),
                        real_globals: Some(offset % 2 == 1),
                        use_extra_ptrs: use_extra,
                    },
                    ..Overrides::default()
                },
            ));
        }
    }
    if let Some(diff) = runner.try_run_batch(emulator, profile_batch) {
        return Some(diff);
    }
    super::valid_seed_boost::high_fault_corpus_bootstrap(runner, emulator)
}

pub(super) fn frontier_mutation_stage(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    cfg: &FunctionCfg,
    traced_cache: &mut Vec<(usize, TracedRun)>,
) -> Option<GuidedDiff> {
    let mut branch_attempts: HashMap<u64, usize> = HashMap::new();
    while runner.budget_left() {
        let frontiers = active_frontiers(cfg, &runner.acc.tracker);
        let has_ind = has_reached_indirect_jump(cfg, &runner.acc.tracker);
        if frontiers.is_empty() && !has_ind {
            break;
        }
        let mut best: Option<(usize, usize, usize, usize)> = None; // (min_attempts, is_seeded, depth, idx)
        for (idx, entry) in runner.corpus.iter().enumerate() {
            if entry.explored || entry.overrides.depth() >= MAX_OVERRIDE_DEPTH {
                continue;
            }
            let min_att = frontiers
                .iter()
                .filter(|b| covers_offset(&entry.covered, b.offset))
                .map(|b| branch_attempts.get(&b.offset).copied().unwrap_or(0))
                .min();
            let hits_ind = has_ind
                && cfg
                    .indirect_jumps
                    .iter()
                    .any(|&off| covers_offset(&entry.covered, off));
            let score = match (min_att, hits_ind) {
                (Some(a), _) => a,
                (None, true) => 1000,
                (None, false) => continue,
            };
            let is_seeded = usize::from(entry.overrides.is_empty());
            let key = (score, is_seeded, entry.overrides.depth(), idx);
            if best.is_none_or(|b| key < b) {
                best = Some(key);
            }
        }
        let Some((_, _, _, chosen_idx)) = best else {
            break;
        };
        runner.corpus[chosen_idx].explored = true;
        let seed = runner.corpus[chosen_idx].seed;
        let base_ov = runner.corpus[chosen_idx].overrides.clone();
        let hit_frontiers: Vec<&CondBranch> = frontiers
            .into_iter()
            .filter(|b| covers_offset(&runner.corpus[chosen_idx].covered, b.offset))
            .collect();
        for b in &hit_frontiers {
            *branch_attempts.entry(b.offset).or_insert(0) += 1;
        }
        let hints = collect_hints(&hit_frontiers);
        let traced = runner.trace_game(emulator, seed, &base_ov);
        let callee_wide: Vec<(u64, Overrides)> = callee_wide_mutations(&base_ov, &traced)
            .into_iter()
            .map(|ov| (seed, ov))
            .collect();
        if let Some(diff) = runner.try_run_granted(emulator, callee_wide) {
            return Some(diff);
        }
        let mut mutations = super::concolic::build_concolic_overrides(
            runner.orig,
            runner.ctx,
            &base_ov,
            &traced,
            &hit_frontiers,
        );
        mutations.extend(build_targeted_mutations(
            runner.orig,
            runner.ctx,
            &base_ov,
            &traced,
            &hints,
        ));
        if traced_cache.len() < 16 {
            traced_cache.push((chosen_idx, traced));
        }
        let batch: Vec<(u64, Overrides)> = mutations
            .into_iter()
            .take(MAX_MUTATIONS_PER_CANDIDATE)
            .map(|ov| (seed, ov))
            .collect();
        if let Some(diff) = runner.try_run_batch(emulator, batch) {
            return Some(diff);
        }
    }
    None
}

pub(super) fn random_edit_stage(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    cfg: &FunctionCfg,
    traced_cache: &[(usize, TracedRun)],
) -> Option<GuidedDiff> {
    if traced_cache.is_empty() {
        return None;
    }
    let mut rng = Rng::new(0x00C0_FEBA_BE00_0001u64 ^ runner.ctx.address);
    let mut attempts = 0usize;
    while runner.budget_left() && attempts < MAX_HAVOC_RUNS {
        let frontiers = active_frontiers(cfg, &runner.acc.tracker);
        if frontiers.is_empty() && !has_reached_indirect_jump(cfg, &runner.acc.tracker) {
            break;
        }
        let hints = collect_hints(&frontiers);
        let wave_count = (MAX_HAVOC_RUNS - attempts).min(16);
        let mut wave: Vec<(u64, Overrides)> = Vec::with_capacity(wave_count);
        for _ in 0..wave_count {
            let (idx, traced) = rng.pick(traced_cache);
            let seed = runner.corpus[*idx].seed;
            let mut ov = runner.corpus[*idx].overrides.clone();
            let edits = 2 + (rng.below(2) as usize);
            for _ in 0..edits {
                match rng.below(4) {
                    0 if !traced.run.calls.is_empty() => {
                        let call_idx = rng.below(traced.run.calls.len() as u64) as usize;
                        if !ov.calls.iter().any(|(i, _)| *i == call_idx) {
                            let rax = match rng.below(6) {
                                0 => Some(0),
                                1 => Some(1),
                                2 => Some(u64::MAX),
                                3 => Some(ARENA + 0x1_0000),
                                4 if !hints.ints.is_empty() => Some(*rng.pick(&hints.ints) as u64),
                                _ if !runner.ctx.extra_ptrs.is_empty() => {
                                    Some(*rng.pick(runner.ctx.extra_ptrs))
                                }
                                _ => Some(0),
                            };
                            ov.calls.push((
                                call_idx,
                                CallOverride {
                                    rax,
                                    ..CallOverride::default()
                                },
                            ));
                        }
                    }
                    1 if !traced.reads.is_empty() => {
                        let read = rng.pick(&traced.reads);
                        if is_overridable_mem(runner.orig, read.address, read.size)
                            && !ov.mem.iter().any(|(a, _)| *a == read.address)
                        {
                            let val: u64 = if read.size == 8
                                && !runner.ctx.extra_ptrs.is_empty()
                                && rng.chance(0.4)
                            {
                                *rng.pick(runner.ctx.extra_ptrs)
                            } else if read.size == 4
                                && hints.any_float_cmp
                                && !hints.floats.is_empty()
                                && rng.chance(0.5)
                            {
                                (*rng.pick(&hints.floats) as f32).to_bits() as u64
                            } else if !hints.ints.is_empty() && rng.chance(0.5) {
                                *rng.pick(&hints.ints) as u64
                            } else {
                                *rng.pick(&[0u64, 1, 2, u64::MAX, ARENA + 0x3_0000])
                            };
                            ov.mem.push((read.address, encode_int_le(val, read.size)));
                        }
                    }
                    2 if !traced.inputs.is_empty() => {
                        let arg = rng.pick(&traced.inputs);
                        if !ov.args.iter().any(|(i, _)| *i == arg.index) {
                            let val = if arg.kind == SlotKind::Float {
                                let f = if !hints.floats.is_empty() && rng.chance(0.5) {
                                    *rng.pick(&hints.floats)
                                } else {
                                    *rng.pick(&[0.0, 1.0, -1.0, 0.5, 2.0, f64::NAN])
                                };
                                float_bits(f, arg.bits)
                            } else if arg.bits == 64
                                && !runner.ctx.extra_ptrs.is_empty()
                                && rng.chance(0.5)
                            {
                                *rng.pick(runner.ctx.extra_ptrs)
                            } else if !hints.ints.is_empty() && rng.chance(0.5) {
                                *rng.pick(&hints.ints) as u64
                            } else {
                                *rng.pick(&[0u64, 1, 2, u64::MAX, ARENA + 0x4_0000])
                            };
                            ov.args.push((arg.index, val));
                        }
                    }
                    _ => {
                        ov.value_bias.zero_pct = Some(*rng.pick(&[0, 50, 80, 100]));
                        ov.value_bias.real_globals = Some(rng.chance(0.5));
                        ov.value_bias.use_extra_ptrs =
                            !runner.ctx.extra_ptrs.is_empty() && rng.chance(0.5);
                    }
                }
            }
            wave.push((seed, ov));
            attempts += 1;
        }
        if let Some(diff) = runner.try_run_batch(emulator, wave) {
            return Some(diff);
        }
    }
    None
}
