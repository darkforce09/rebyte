//! Cached single-pass static disassembly analysis of an original function.

use std::collections::HashMap;
use std::sync::Arc;

use super::call_patterns::{
    compared_addresses_from_insns, counts_references_from_insns, noreturn_targets_from_insns,
    stack_probes_from_insns, tests_result_sign_from_insns,
};
use super::callee_registers::callee_preserved_volatiles_from_insns;
use super::control_flow::{FunctionCfg, dead_padding_offsets, function_cfg_from_insns};
use super::engine::{read_orig_bytes, with_engine};
use super::listing::references_from_insns;
use super::seed_constants::{
    StartsAndSeedConstants, object_field_offsets_from_insns, starts_and_seed_constants_from_insns,
};
use crate::engines::binary::orig_image::OrigImage;

/// All static disassembly facts extracted in one pass for an orig function `[address, address + size)`.
#[derive(Debug, Clone)]
pub struct OrigFunctionAnalysis {
    /// RIP-relative data addresses referenced by the function.
    pub references: Vec<u64>,
    /// Direct call targets inside the function that hold [`super::STACK_PROBE`].
    pub probes: Vec<u64>,
    /// Direct call targets inside the function that never return.
    pub noreturn: Vec<u64>,
    /// 8-byte-aligned offsets of the object fields the function touches through a register.
    pub field_offsets: Vec<u64>,
    /// Offsets from the function's entry of the instructions a check has to reach: every
    /// instruction but the padding and dead jumps that can never execute.
    pub starts: Vec<u64>,
    /// Integer immediates (and ±1 neighbours) extracted for seed generation.
    pub extra_ints: Vec<i64>,
    /// Float constants (and nearby values) extracted for seed generation.
    pub extra_floats: Vec<f64>,
    /// RIP-relative `lea` addresses extracted for seed generation.
    pub extra_ptrs: Vec<u64>,
    /// RIP-relative `lea` targets subsequently used in a `cmp` instruction.
    pub compared_addresses: Vec<u64>,
    /// Whether the function tests the sign of an indirect call's return value.
    pub tests_result_sign: bool,
    /// Whether the function updates a reference count with a locked instruction.
    pub counts_references: bool,
    /// Direct callee targets mapped to their proven preserved Win64 volatile register bitmasks.
    pub preserved_volatiles: Arc<HashMap<u64, u16>>,
    /// Control-flow summary (conditional branches and indirect jumps) of the function.
    pub cfg: FunctionCfg,
}

/// Disassembles `[address, address + size)` in `orig` once and caches every static analysis
/// product on `orig`.
pub fn analyze_orig_function(
    orig: &OrigImage,
    address: u64,
    size: usize,
) -> Result<Arc<OrigFunctionAnalysis>, crate::Error> {
    if let Some(hit) = orig.cached_orig_analysis(address, size) {
        return Ok(hit);
    }
    let analysis = with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        let insns = engine.disasm_all(&bytes, address)?;
        let references = references_from_insns(engine, &insns);
        let probes = stack_probes_from_insns(engine, orig, &insns);
        let noreturn = noreturn_targets_from_insns(engine, orig, &insns, address + size as u64);
        let field_offsets = object_field_offsets_from_insns(engine, &insns);
        let StartsAndSeedConstants {
            mut starts,
            ints: extra_ints,
            floats: extra_floats,
            ptrs: extra_ptrs,
        } = starts_and_seed_constants_from_insns(engine, orig, address, &insns);
        let dead = dead_padding_offsets(engine, address, &insns);
        starts.retain(|offset| !dead.contains(offset));
        let compared_addresses = compared_addresses_from_insns(engine, orig, &insns);
        let tests_result_sign = tests_result_sign_from_insns(engine, &insns);
        let counts_references = counts_references_from_insns(&insns);
        let preserved_volatiles = Arc::new(callee_preserved_volatiles_from_insns(
            engine, orig, address, size, &probes, &insns,
        ));
        let cfg = function_cfg_from_insns(engine, orig, address, size, &insns);
        Ok(Arc::new(OrigFunctionAnalysis {
            references,
            probes,
            noreturn,
            field_offsets,
            starts,
            extra_ints,
            extra_floats,
            extra_ptrs,
            compared_addresses,
            tests_result_sign,
            counts_references,
            preserved_volatiles,
            cfg,
        }))
    })?;
    Ok(orig.cache_orig_analysis(address, size, analysis))
}
