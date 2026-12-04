//! Single-seed execution outcome evaluation for orig and recomp.

use std::collections::{HashMap, HashSet};
use std::ops::Deref;
use std::sync::{Arc, OnceLock};

use super::orig_cache::{self, OrigRunKey};
use super::run_diff::differences_with_options;
use crate::engines::binary::call_sites::CallSites;
use crate::engines::binary::recomp_link::LinkedRecomp;
use crate::engines::binary::signature::Signature;
use crate::engines::emulator::{
    BLOCK_LIMIT, Call, Emulator, IndirectHint, Overrides, Run, RunSpec, Status,
};

pub(crate) enum SeedOutcome {
    Skipped {
        seed: u64,
        status: Status,
        covered: HashSet<(u64, u32)>,
    },
    Agreed {
        seed: u64,
        status: Status,
        covered: HashSet<(u64, u32)>,
    },
    Differs {
        seed: u64,
        detail: Vec<String>,
    },
}

impl SeedOutcome {
    #[inline]
    pub(super) fn seed(&self) -> u64 {
        match *self {
            Self::Skipped { seed, .. } | Self::Agreed { seed, .. } | Self::Differs { seed, .. } => {
                seed
            }
        }
    }
}

pub(crate) struct SeedContext<'a> {
    pub(crate) address: u64,
    pub(crate) size: usize,
    pub(crate) linked: &'a LinkedRecomp,
    pub(crate) own: Option<&'a Signature>,
    pub(crate) signatures: &'a Arc<HashMap<u64, Signature>>,
    pub(crate) preserved_volatiles: &'a Arc<HashMap<u64, u16>>,
    pub(crate) probes: &'a [u64],
    pub(crate) noreturn: &'a [u64],
    pub(crate) field_offsets: &'a [u64],
    pub(crate) call_sites: &'a Arc<CallSites>,
    pub(crate) extra_ints: &'a [i64],
    pub(crate) extra_floats: &'a [f64],
    pub(crate) extra_ptrs: &'a [u64],
    pub(crate) extra_pointers: &'a [u64],
    pub(crate) signed_results: bool,
    /// The function updates a counter with a locked instruction (`lock xadd`, `lock dec`, `lock inc`):
    /// the first words of seeded objects then hold small counts often enough to reach "count hits zero".
    pub(crate) counted_objects: bool,
    pub(crate) strict_float: bool,
    pub(crate) orig_context: u128,
}

enum OrigRun {
    Owned(Run),
    Cached(Arc<Run>),
}

impl Deref for OrigRun {
    type Target = Run;

    #[inline]
    fn deref(&self) -> &Run {
        match self {
            Self::Owned(run) => run,
            Self::Cached(arc) => arc,
        }
    }
}

impl OrigRun {
    #[inline]
    fn take_covered(self) -> HashSet<(u64, u32)> {
        match self {
            Self::Owned(run) => run.covered,
            Self::Cached(arc) => match Arc::try_unwrap(arc) {
                Ok(run) => run.covered,
                Err(shared) => shared.covered.clone(),
            },
        }
    }
}

pub(super) fn eval_seed(
    emulator: &mut Emulator,
    ctx: &SeedContext<'_>,
    seed: u64,
    need_coverage: bool,
) -> SeedOutcome {
    eval_seed_with_overrides(emulator, ctx, seed, None, need_coverage)
}

pub(crate) fn indirect_hints_from_calls(calls: &[Call]) -> Vec<Option<IndirectHint>> {
    calls
        .iter()
        .map(|call| {
            call.site_known.then(|| IndirectHint {
                target: call.target,
                slots: call.site_arguments.clone(),
                stack_write_caps: call.site_stack_write_caps.clone(),
            })
        })
        .collect()
}

/// Runs `orig` at `block_limit`, bypassing the global `orig_cache` mutex on fast native `FastVM`
/// runs while still caching expensive Unicorn fallbacks and hangs for retries.
fn run_orig_maybe_cached(
    emulator: &mut Emulator,
    ctx: &SeedContext<'_>,
    spec: &RunSpec<'_>,
    block_limit: u64,
) -> OrigRun {
    if spec.overrides.is_some() {
        return OrigRun::Owned(emulator.run(spec));
    }
    let key = if orig_cache::is_populated() {
        let k = OrigRunKey {
            context: ctx.orig_context,
            seed: spec.seed,
            hints_hash: orig_cache::hash_indirect_hints(spec.indirect_hints),
            block_limit,
        };
        if let Some(hit) = orig_cache::get(k, spec.need_coverage) {
            return OrigRun::Cached(hit);
        }
        Some(k)
    } else {
        None
    };
    let run = emulator.run(spec);
    if emulator.last_used_unicorn() || run.status == Status::Hang {
        let k = key.unwrap_or_else(|| OrigRunKey {
            context: ctx.orig_context,
            seed: spec.seed,
            hints_hash: orig_cache::hash_indirect_hints(spec.indirect_hints),
            block_limit,
        });
        let arc = Arc::new(run);
        orig_cache::insert(k, Arc::clone(&arc), spec.need_coverage);
        return OrigRun::Cached(arc);
    }
    OrigRun::Owned(run)
}

/// Whether objects are seeded with reference counts for a function that counts references
/// (`found`): yes, unless `REBYTE_NO_COUNT_SEEDING` is set.
pub(crate) fn count_seeding(found: bool) -> bool {
    static OFF: OnceLock<bool> = OnceLock::new();
    found && !*OFF.get_or_init(|| rebyte_core::config::env().no_count_seeding)
}

pub(crate) fn eval_seed_with_overrides(
    emulator: &mut Emulator,
    ctx: &SeedContext<'_>,
    seed: u64,
    overrides: Option<&Overrides>,
    need_coverage: bool,
) -> SeedOutcome {
    let (base_game_spec, our_spec) = seed_specs(ctx, seed, overrides, need_coverage);
    let outcome = compare_runs(emulator, ctx, &base_game_spec, &our_spec);
    super::seed_trace::trace_seed(emulator, &base_game_spec, &our_spec, &outcome);
    outcome
}

/// The two runs of one seed: the game's code and ours, on the same inputs.
fn seed_specs<'a>(
    ctx: &SeedContext<'a>,
    seed: u64,
    overrides: Option<&'a Overrides>,
    need_coverage: bool,
) -> (RunSpec<'a>, RunSpec<'a>) {
    let linked = ctx.linked;
    let indirect_stack_slots = ctx.call_sites.max_arity.saturating_sub(4);
    let our_call_sites = (!ctx.call_sites.is_empty()).then_some(ctx.call_sites);
    let preserved = (!ctx.preserved_volatiles.is_empty()).then_some(ctx.preserved_volatiles);
    let base_game_spec = RunSpec {
        entry: ctx.address,
        low: ctx.address,
        high: ctx.address + ctx.size as u64,
        extra: &[],
        seed,
        own: ctx.own,
        signatures: ctx.signatures,
        preserved_volatiles: preserved,
        probes: ctx.probes,
        noreturn: ctx.noreturn,
        field_offsets: ctx.field_offsets,
        extra_ints: ctx.extra_ints,
        extra_floats: ctx.extra_floats,
        extra_ptrs: ctx.extra_ptrs,
        extra_pointers: ctx.extra_pointers,
        signed_results: ctx.signed_results,
        counted_objects: ctx.counted_objects,
        overrides,
        call_sites: None,
        indirect_hints: &[],
        indirect_stack_slots,
        need_coverage,
    };
    let our_spec = RunSpec {
        entry: linked.entry,
        low: ctx.address,
        high: ctx.address,
        extra: &linked.code,
        seed,
        own: ctx.own,
        signatures: ctx.signatures,
        preserved_volatiles: preserved,
        probes: ctx.probes,
        noreturn: ctx.noreturn,
        field_offsets: ctx.field_offsets,
        extra_ints: ctx.extra_ints,
        extra_floats: ctx.extra_floats,
        extra_ptrs: ctx.extra_ptrs,
        extra_pointers: ctx.extra_pointers,
        signed_results: ctx.signed_results,
        counted_objects: ctx.counted_objects,
        overrides,
        call_sites: our_call_sites,
        indirect_hints: &[],
        indirect_stack_slots,
        need_coverage: false,
    };
    (base_game_spec, our_spec)
}

/// Runs both versions of one seed and judges them: skipped, agreed, or differs.
fn compare_runs(
    emulator: &mut Emulator,
    ctx: &SeedContext<'_>,
    base_game_spec: &RunSpec<'_>,
    our_spec: &RunSpec<'_>,
) -> SeedOutcome {
    let base_game_spec = *base_game_spec;
    let seed = base_game_spec.seed;
    let overrides = base_game_spec.overrides;
    let need_coverage = base_game_spec.need_coverage;
    let our_call_sites = our_spec.call_sites;
    let (mut orig, mut recomp) = if our_call_sites.is_some() {
        let recomp = emulator.run(our_spec);
        let hints = indirect_hints_from_calls(&recomp.calls);
        let game_spec = RunSpec {
            indirect_hints: &hints,
            ..base_game_spec
        };
        let orig = run_orig_maybe_cached(emulator, ctx, &game_spec, BLOCK_LIMIT);
        (orig, recomp)
    } else {
        (
            run_orig_maybe_cached(emulator, ctx, &base_game_spec, BLOCK_LIMIT),
            emulator.run(our_spec),
        )
    };
    if (orig.status == Status::Hang) != (recomp.status == Status::Hang) {
        let retry_limit = BLOCK_LIMIT * 8;
        emulator.set_block_limit(retry_limit);
        if orig.status == Status::Hang {
            let hints = if our_call_sites.is_some() {
                indirect_hints_from_calls(&recomp.calls)
            } else {
                Vec::new()
            };
            let game_spec = RunSpec {
                indirect_hints: &hints,
                ..base_game_spec
            };
            orig = run_orig_maybe_cached(emulator, ctx, &game_spec, retry_limit);
        } else {
            recomp = emulator.run(our_spec);
            if our_call_sites.is_some() && recomp.status != Status::Hang {
                let hints = indirect_hints_from_calls(&recomp.calls);
                let game_spec = RunSpec {
                    indirect_hints: &hints,
                    ..base_game_spec
                };
                orig = run_orig_maybe_cached(emulator, ctx, &game_spec, retry_limit);
            }
        }
        emulator.set_block_limit(BLOCK_LIMIT);
    }
    if orig.status != Status::Ok && orig.status == recomp.status {
        let covered = if need_coverage && overrides.is_some() {
            orig.take_covered()
        } else {
            HashSet::new()
        };
        return SeedOutcome::Skipped {
            seed,
            status: recomp.status,
            covered,
        };
    }
    let found = differences_with_options(&orig, &recomp, ctx.own, ctx.strict_float);
    if !found.is_empty() {
        let mut detail: Vec<String> = found.into_iter().take(6).collect();
        detail.extend(ctx.linked.notes.iter().take(4).cloned());
        return SeedOutcome::Differs { seed, detail };
    }
    let status = orig.status;
    let covered = if need_coverage {
        orig.take_covered()
    } else {
        HashSet::new()
    };
    SeedOutcome::Agreed {
        seed,
        status,
        covered,
    }
}
