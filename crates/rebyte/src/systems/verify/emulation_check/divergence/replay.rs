//! Single-seed traced replay for divergence diagnosis.

use std::collections::HashMap;
use std::sync::Arc;

use super::super::runner::report::{Divergence, Target};
use super::super::runner::resolve_signatures;
use super::super::runner::run_diff::{STACK_PROBE_NAME, differences_with_options};
use super::super::runner::seed_eval::{SeedContext, indirect_hints_from_calls};
use super::build::build_divergence_with_strict;
use super::value_format::build_addr_names;
use crate::engines::binary::call_sites as callsite;
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::link;
use crate::engines::emulator::{BLOCK_LIMIT, Emulator, Overrides, RunSpec, Status, TracedRun};
use crate::engines::ghidra_data::vtable_index::GhidraVftableLookup;

fn run_traced_pair(
    orig_image: &Arc<OrigImage>,
    ctx: &SeedContext<'_>,
    seed: u64,
    overrides: Option<&Overrides>,
) -> Result<(TracedRun, TracedRun), crate::Error> {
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
        need_coverage: false,
    };
    let our_spec = RunSpec {
        entry: ctx.linked.entry,
        low: ctx.address,
        high: ctx.address,
        extra: &ctx.linked.code,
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
    Emulator::with_cached(orig_image.clone(), ctx.linked, |emulator| {
        let (mut orig, mut recomp) = if our_call_sites.is_some() {
            let recomp = emulator.run_traced(&our_spec);
            let hints = indirect_hints_from_calls(&recomp.run.calls);
            let game_spec = RunSpec {
                indirect_hints: &hints,
                ..base_game_spec
            };
            let orig = emulator.run_traced(&game_spec);
            (orig, recomp)
        } else {
            (
                emulator.run_traced(&base_game_spec),
                emulator.run_traced(&our_spec),
            )
        };
        if (orig.run.status == Status::Hang) != (recomp.run.status == Status::Hang) {
            emulator.set_block_limit(BLOCK_LIMIT * 8);
            if orig.run.status == Status::Hang {
                let hints = if our_call_sites.is_some() {
                    indirect_hints_from_calls(&recomp.run.calls)
                } else {
                    Vec::new()
                };
                let game_spec = RunSpec {
                    indirect_hints: &hints,
                    ..base_game_spec
                };
                orig = emulator.run_traced(&game_spec);
            } else {
                recomp = emulator.run_traced(&our_spec);
                if our_call_sites.is_some() && recomp.run.status != Status::Hang {
                    let hints = indirect_hints_from_calls(&recomp.run.calls);
                    let game_spec = RunSpec {
                        indirect_hints: &hints,
                        ..base_game_spec
                    };
                    orig = emulator.run_traced(&game_spec);
                }
            }
            emulator.set_block_limit(BLOCK_LIMIT);
        }
        (orig, recomp)
    })
}

pub(in crate::systems::verify::emulation_check) fn diagnose_seed_with_overrides(
    orig_image: &Arc<OrigImage>,
    ctx: &SeedContext<'_>,
    seed: u64,
    overrides: Option<&Overrides>,
    symbols: &HashMap<String, u64>,
    undecorated: &HashMap<String, String>,
) -> Result<Divergence, crate::Error> {
    let addr_names = build_addr_names(symbols, undecorated);
    let (orig, recomp) = run_traced_pair(orig_image, ctx, seed, overrides)?;
    Ok(build_divergence_with_strict(
        orig_image,
        &orig,
        &recomp,
        ctx.own,
        &addr_names,
        ctx.strict_float,
    ))
}

/// Replays one specific `seed` on a compiled COFF object and returns its full M1
/// [`Divergence`] report plus whether the two runs agreed (used by Level L3's
/// `diagnose_seed` tool).
pub fn diagnose_single_seed(
    coff: &ObjectFile,
    orig_image: &Arc<OrigImage>,
    target: &Target,
    seed: u64,
) -> Result<(bool, Divergence), crate::Error> {
    let Some(found) = coff.function(target.address, target.decorated).or_else(|| {
        (!target.decorated.is_empty())
            .then(|| coff.function_by_symbol(target.decorated))
            .flatten()
    }) else {
        return Err(crate::Error::Service(format!(
            "the unit defines no function for {:#x}",
            target.address
        )));
    };
    let analysis = disasm::analyze_orig_function(orig_image, target.address, target.size)?;
    let with_probe;
    let symbols = match analysis.probes.first() {
        Some(probe) => {
            let mut all = target.symbols.clone();
            all.insert(STACK_PROBE_NAME.to_string(), *probe);
            with_probe = all;
            &with_probe
        }
        None => target.symbols,
    };
    let vftables = GhidraVftableLookup::new(target.export);
    let linked = link(
        coff,
        orig_image,
        found,
        symbols,
        &analysis.references,
        &vftables,
        target.undecorated,
    )?;
    let (own, signatures) = resolve_signatures(coff, found, symbols, target.undecorated);
    let call_sites = Arc::new(callsite::extract_call_sites(coff, &linked.section_bases));
    let ctx = SeedContext {
        address: target.address,
        size: target.size,
        linked: &linked,
        own: own.as_ref(),
        signatures: &signatures,
        preserved_volatiles: &analysis.preserved_volatiles,
        probes: &analysis.probes,
        noreturn: &analysis.noreturn,
        field_offsets: &analysis.field_offsets,
        call_sites: &call_sites,
        extra_ints: &analysis.extra_ints,
        extra_floats: &analysis.extra_floats,
        extra_ptrs: &analysis.extra_ptrs,
        extra_pointers: &analysis.compared_addresses,
        signed_results: analysis.tests_result_sign,
        counted_objects: crate::systems::verify::emulation_check::count_seeding(
            analysis.counts_references,
        ),
        strict_float: target.options.strict_float,
        orig_context: 0,
    };
    let addr_names = build_addr_names(symbols, target.undecorated);
    let (orig, recomp) = run_traced_pair(orig_image, &ctx, seed, None)?;
    let agreed = orig.run.status == recomp.run.status
        && (orig.run.status != Status::Ok
            || differences_with_options(&orig.run, &recomp.run, ctx.own, ctx.strict_float)
                .is_empty());
    let div = build_divergence_with_strict(
        orig_image,
        &orig,
        &recomp,
        ctx.own,
        &addr_names,
        ctx.strict_float,
    );
    Ok((agreed, div))
}
