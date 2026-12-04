//! Opt-in warm-session `HOLE_0x...` skeleton-first splitting for large functions (`>= 2,000 B`).
//!
//! When `ContextSpec::skeleton_split` is enabled on a warm-capable model profile:
//! - **Phase A (Turn 1):** Drafts the function signature, header edits, outer control flow, and
//!   Regions 1..2 with explicit `HOLE_0x<off>();` placeholders for the remaining regions.
//! - **Phase B (Turns 2..N):** Incrementally fills the remaining `HOLE_0x...` markers inside the
//!   SAME warm session (preserving KV-cache hits) until 0 markers remain.
//! - **Phase C (Verification Gate):** Hands the hole-free candidate to MSVC + 5,000-seed
//!   verification; Law 2 `contains_hole_placeholder` still blocks any candidate with remaining holes.

use std::path::Path;

use rebyte_core::config::ContextSpec;

use crate::engines::binary::disasm::{self, RegionPlan};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data::{format_name_comment, lookup_verified_callee};
use crate::engines::llm::catalog::{ModelRef, RetryStyle};
use crate::engines::llm::model_reply::{self, HeaderEdit};
use crate::engines::llm::providers::{
    self as callers, CallRequest, CallSink, ModelReply, PromptMode,
};

/// Maximum warm Phase B continuation turns used to fill deferred `HOLE_0x...` markers.
pub(crate) const SKELETON_SPLIT_MAX_FILL_TURNS: usize = 4;

/// Number of `HOLE_0x...` regions requested per Phase B fill turn.
pub(crate) const SKELETON_HOLES_PER_TURN: usize = 2;

/// Returns `true` when warm-session `HOLE_0x...` skeleton-first splitting should activate.
pub(crate) fn should_use_skeleton_split(
    size: u64,
    context: &ContextSpec,
    retry_style: RetryStyle,
) -> bool {
    context.skeleton_split
        && size >= disasm::REGION_SKELETON_MIN_BYTES as u64
        && retry_style != RetryStyle::StatelessFull
}

/// Appends Phase A skeleton-first instructions to `base_page` when `should_use_skeleton_split`
/// holds and the function partitions into `>= 3` structural regions; otherwise returns `base_page`.
pub(crate) fn maybe_prepare_phase_a_prompt(
    base_page: &str,
    image: &OrigImage,
    address: u64,
    size: u64,
    pseudo_c: &str,
    context: &ContextSpec,
    retry_style: RetryStyle,
) -> String {
    if !should_use_skeleton_split(size, context, retry_style) {
        return base_page.to_string();
    }
    let Some(plan) = disasm::partition_regions(image, address, size as usize, pseudo_c) else {
        return base_page.to_string();
    };
    append_skeleton_phase_a_instructions(base_page, &plan, |va| {
        lookup_verified_callee(va)
            .map(|vc| format!("VERIFIED: {}", vc.cpp_signature))
            .or_else(|| format_name_comment(va))
    })
}

/// Appends the Phase A skeleton-first protocol instructions (and `# Region Decomposition Map`
/// if not already present) to `base_page` strictly below `# Task`.
pub(crate) fn append_skeleton_phase_a_instructions(
    base_page: &str,
    plan: &RegionPlan,
    annotate_callee: impl Fn(u64) -> Option<String>,
) -> String {
    let mut out = base_page.to_string();
    if !base_page.contains("# Region Decomposition Map") {
        out.push_str("\n\n");
        out.push_str(&plan.render_markdown(annotate_callee));
    }
    let deferred = plan.deferred_holes();
    let deferred_list = if deferred.is_empty() {
        "none".to_string()
    } else {
        deferred
            .iter()
            .map(|h| format!("`{h}();`"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    out.push_str(&format!(
        "\n\n# Skeleton-First Decomposition Protocol (Phase A)\n\n\
         This is a large function ({} B). Work in warm multi-turn passes so every region stays exact:\n\
         1. Emit any required `// HEADER_PATCH` plus the `// UNIT` skeleton containing the exact function signature, local variables, outer control flow, and complete C++ for **Regions 1–2**.\n\
         2. For the deferred regions ({deferred_list}), place exact placeholder calls (`HOLE_0x<off>();`) at their control-flow positions.\n\
         3. In the immediate follow-up turns inside this same warm session, you will replace each `HOLE_0x<off>();` with complete C++. Verification will run ONLY after zero `HOLE_` markers remain.\n",
        plan.function_size
    ));
    out
}

/// Builds one compact Phase B warm continuation prompt instructing the model to fill the next
/// batch of `HOLE_` markers inside the already-warm session.
pub(crate) fn build_skeleton_phase_b_prompt(
    remaining_holes: &[String],
    batch_size: usize,
) -> String {
    let take = remaining_holes.len().min(batch_size.max(1));
    let batch = &remaining_holes[..take];
    let after = &remaining_holes[take..];
    let batch_str = batch
        .iter()
        .map(|h| format!("`{h}`"))
        .collect::<Vec<_>>()
        .join(", ");
    if after.is_empty() {
        format!(
            "# Skeleton Fill (Final Pass)\n\n\
             Replace the final remaining placeholder(s) {batch_str} with exact C++ matching the \
             disassembly and pseudo-C already in context above.\n\
             Remove ALL `HOLE_` / `REBYTE_HOLE` markers and reply with the complete compilable \
             `// UNIT` block (plus `// HEADER_PATCH` only if you need additional header fields)."
        )
    } else {
        let after_str = after
            .iter()
            .map(|h| format!("`{h}`"))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "# Skeleton Fill (Next Batch)\n\n\
             Replace placeholder(s) {batch_str} with exact C++ matching the disassembly and \
             pseudo-C already in context above, keeping {after_str} for the next pass.\n\
             Reply with the updated `// UNIT` block (plus `// HEADER_PATCH` if needed)."
        )
    }
}

/// Aggregated result of running Phase B warm hole-filling turns on a Phase A skeleton draft.
pub(crate) struct SkeletonFillResult {
    pub(crate) header_edit: Option<HeaderEdit>,
    pub(crate) code: Option<String>,
    pub(crate) session: Option<String>,
    pub(crate) extra_input_tokens: u64,
    pub(crate) extra_output_tokens: u64,
    pub(crate) extra_cache_read_tokens: u64,
}

/// Drives Phase B warm continuation turns inside `session` whenever `initial_code` contains
/// `HOLE_` / `REBYTE_HOLE` markers, returning once 0 markers remain or the fill-turn cap is hit.
pub(crate) fn drive_warm_skeleton_fill(
    model: ModelRef,
    initial_header: Option<HeaderEdit>,
    initial_code: Option<String>,
    initial_session: Option<String>,
    folder: &Path,
    tag: &str,
) -> SkeletonFillResult {
    let mut header_edit = initial_header;
    let mut code = initial_code;
    let mut session = initial_session;
    let mut extra_input_tokens = 0u64;
    let mut extra_output_tokens = 0u64;
    let mut extra_cache_read_tokens = 0u64;
    let mut extra_turns = 0usize;

    let mut remaining = code
        .as_deref()
        .map(model_reply::find_skeleton_hole_markers)
        .unwrap_or_default();

    while !remaining.is_empty() && extra_turns < SKELETON_SPLIT_MAX_FILL_TURNS {
        let Some(ref sid) = session else {
            break;
        };
        extra_turns += 1;
        let prompt = build_skeleton_phase_b_prompt(&remaining, SKELETON_HOLES_PER_TURN);
        let reply_path = folder.join(format!("reply-{tag}-fill{extra_turns}.json"));
        let reply: ModelReply = callers::call(
            &CallRequest::new(model, PromptMode::CodeBlocksOnly, &prompt, Some(sid)),
            &CallSink { out: &reply_path },
        );
        extra_input_tokens = extra_input_tokens.saturating_add(reply.usage.input);
        extra_output_tokens = extra_output_tokens.saturating_add(reply.usage.output);
        extra_cache_read_tokens = extra_cache_read_tokens.saturating_add(reply.usage.cache_read);
        if reply.is_error || reply.result.is_empty() {
            break;
        }
        if reply.session.is_some() {
            session = reply.session.clone();
        }
        let (next_hdr, next_code) = model_reply::blocks_of_with_patch(&reply.result);
        if next_hdr.is_some() {
            header_edit = next_hdr;
        }
        if let Some(updated) = next_code {
            remaining = model_reply::find_skeleton_hole_markers(&updated);
            code = Some(updated);
        } else {
            break;
        }
    }

    SkeletonFillResult {
        header_edit,
        code,
        session,
        extra_input_tokens,
        extra_output_tokens,
        extra_cache_read_tokens,
    }
}
