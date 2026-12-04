//! x86-64 disassembly wrapper and queries over the original executable and compiled code.

mod call_patterns;
mod callee_registers;
mod cfg_outline;
mod classified_diff;
mod control_flow;
mod eh_skeleton;
mod engine;
mod instruction_diff;
mod jump_steps;
mod listing;
mod loop_collapse;
mod missed_proofs;
mod missed_triage;
mod orig_analysis;
mod pdata_check;
mod region_skeleton;
mod seed_constants;
mod ways;

pub use call_patterns::{
    STACK_PROBE, call_or_jmp_info, compared_addresses, counts_references, stack_probes,
    tests_result_sign,
};
pub use callee_registers::{
    VOL_ALL, VOL_R8, VOL_R9, VOL_R10, VOL_R11, VOL_RCX, VOL_RDX, VOL_XMM1, VOL_XMM2, VOL_XMM3,
    VOL_XMM4, VOL_XMM5, callee_preserved_volatiles,
};
pub use cfg_outline::{
    CFG_OUTLINE_MIN_BYTES, REPEATED_BLOCK_MIN_INSNS, RepeatedBlock, build_cfg_outline,
    build_cfg_outline_with_options, scan_repeated_blocks, scan_repeated_blocks_from_bytes,
};
pub use classified_diff::{
    ClassifiedDiff, DiffMetrics, classified_diff, classified_diff_with_metrics,
};
pub use control_flow::{CondBranch, FunctionCfg, function_cfg};
pub use eh_skeleton::{
    EhCatchHandler, EhFuncInfo, EhIpState, EhTryBlock, EhUnwindEntry, build_eh_skeleton,
    parse_eh_func_info,
};
pub(crate) use engine::with_engine;
pub use instruction_diff::diff;
pub use jump_steps::{JumpStep, decode_jumps};
pub use listing::{describe_data, inspect_missed, listing, listing_annotated, references, starts};
pub use loop_collapse::{
    CollapsedLoop, MIN_UNROLL_REPEATS, collapse_disasm_listing, detect_unrolled_loops,
    detect_unrolled_loops_from_bytes, format_unrolled_loop_summary,
};
pub use missed_triage::{MissedCategory, MissedDiagnosis, classify_missed, classify_missed_with};
pub use orig_analysis::{OrigFunctionAnalysis, analyze_orig_function};
pub use pdata_check::{
    PdataEntry, code_size, code_size_bounded, lookup_pdata_entry, pdata_boundary_warning,
    pdata_code_size, pdata_entries,
};
pub use region_skeleton::{
    REGION_SKELETON_MIN_BYTES, RegionKind, RegionPlan, RegionSlice, build_region_skeleton_map,
    partition_regions, partition_regions_with_min,
};
pub use seed_constants::{StartsAndSeedConstants, starts_and_seed_constants};
pub use ways::Ways;

#[cfg(test)]
mod tests;
