//! Pluggable prompt context providers strictly below `# Task`, per-call attribution JSON,
//! Kuna COFF `.obj` retry diff enrichment, and `HISTORY_V3` diff/match telemetry helpers.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

use rebyte_core::config::ContextSpec;
use rebyte_core::units as recipe;
use serde::Serialize;

use crate::engines::binary::disasm;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data::{
    callee_context_with_options, format_inlined_helpers, format_mined_context, format_name_comment,
    lookup_verified_callee, vtable_sibling_context,
};
use crate::engines::kuna;
use crate::engines::llm::example_retrieval as embeddings;
use crate::engines::llm::prompts;
use crate::systems::insights::{
    DEFAULT_PROMPT_INSIGHTS_LIMIT, DEFAULT_PROMPT_INSIGHTS_MAX_CHARS, load_prompt_insights,
};
use crate::systems::verify::unit_check as judge;

/// Trait implemented by modular prompt context providers placed below `# Task`.
pub(crate) trait ContextProvider {
    fn id(&self) -> &'static str;
    fn enabled(&self, spec: &ContextSpec) -> bool;
}

/// Static descriptor for built-in context providers (used for deterministic attribution ordering).
#[derive(Debug, Clone, Copy)]
pub(crate) enum BuiltinProvider {
    PseudoC,
    Callees,
    MinedFacts,
    VtableSiblings,
    Examples,
    KunaObjDiff,
    CompilerInsights,
    LoopCollapse,
    EhSkeleton,
    InlinedHelpers,
    SkeletonSplit,
    CheckpointFeedback,
    C2Hints,
}

impl ContextProvider for BuiltinProvider {
    fn id(&self) -> &'static str {
        match self {
            Self::PseudoC => "pseudoc",
            Self::Callees => "callees",
            Self::MinedFacts => "mined_facts",
            Self::VtableSiblings => "vtable_siblings",
            Self::Examples => "examples",
            Self::KunaObjDiff => "kuna_obj_diff",
            Self::CompilerInsights => "compiler_insights",
            Self::LoopCollapse => "loop_collapse",
            Self::EhSkeleton => "eh_skeleton",
            Self::InlinedHelpers => "inlined_helpers",
            Self::SkeletonSplit => "skeleton_split",
            Self::CheckpointFeedback => "checkpoint_feedback",
            Self::C2Hints => "c2_hints",
        }
    }

    fn enabled(&self, spec: &ContextSpec) -> bool {
        match self {
            Self::PseudoC | Self::Callees | Self::MinedFacts | Self::VtableSiblings => true,
            Self::Examples => spec.examples,
            Self::KunaObjDiff => spec.kuna_obj_diff,
            Self::CompilerInsights => spec.compiler_insights,
            Self::LoopCollapse => spec.loop_collapse,
            Self::EhSkeleton => spec.eh_skeleton,
            Self::InlinedHelpers => spec.inlined_helpers,
            Self::SkeletonSplit => spec.skeleton_split,
            Self::CheckpointFeedback => spec.checkpoint_feedback,
            Self::C2Hints => spec.c2_hints,
        }
    }
}

/// Measured contribution of one context provider recorded in `telemetry.calls.context_providers_json`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct ProviderMetric {
    pub id: String,
    pub chars: usize,
    pub ms: u64,
    pub status: &'static str,
}

/// Rendered target-specific context sections placed strictly below `# Task`.
#[derive(Debug, Clone)]
pub(crate) struct TargetContextBundle {
    pub pseudo_section: String,
    pub orig_kuna_c: Option<String>,
    pub callees_text: String,
    pub mined_facts: String,
    pub vtable_siblings: String,
    pub examples: String,
    pub compiler_insights: String,
    pub eh_skeleton: String,
    pub inlined_helpers: String,
    pub collapsed_listing: Option<String>,
    pub loop_summary: String,
    pub attribution_json: String,
}

/// Rendered function prompt page together with its context attribution JSON and original Kuna C.
#[derive(Debug, Clone)]
pub(crate) struct BaseFunctionPage {
    pub text: String,
    pub attribution_json: String,
    pub orig_kuna_c: Option<String>,
}

/// Evaluates all configured target-specific context providers (placed strictly below `# Task`)
/// and produces the compact `context_providers_json` attribution string.
#[allow(clippy::too_many_arguments)]
pub(crate) fn collect_target_context(
    unit: &recipe::UnitFile,
    address: u64,
    size: u64,
    image: &OrigImage,
    listing: &str,
    ghidra_pseudo: &str,
    spec: &ContextSpec,
    example_limit: usize,
    min_similarity: f32,
) -> Result<TargetContextBundle, crate::Error> {
    let mut metrics = Vec::with_capacity(6);

    let (mut pseudo_section, orig_kuna_c, pseudo_metric) =
        resolve_pseudoc(unit, address, ghidra_pseudo, spec)?;
    metrics.push(pseudo_metric);

    let t_collapse = Instant::now();
    let (collapsed_listing, loop_summary, collapse_status) = if BuiltinProvider::LoopCollapse
        .enabled(spec)
        && size >= disasm::CFG_OUTLINE_MIN_BYTES as u64
    {
        let collapsed_pc = prompts::collapse_unrolled_pseudoc(&pseudo_section);
        let pc_changed = collapsed_pc.len() < pseudo_section.len();
        if pc_changed {
            pseudo_section = collapsed_pc;
        }
        let loops = disasm::detect_unrolled_loops(image, address, size as usize);
        let summary = disasm::format_unrolled_loop_summary(&loops);
        let list_opt =
            (!loops.is_empty()).then(|| disasm::collapse_disasm_listing(listing, &loops));
        let status = if pc_changed || !loops.is_empty() {
            "ok"
        } else {
            "empty"
        };
        (list_opt, summary, status)
    } else {
        (None, String::new(), "disabled")
    };
    metrics.push(ProviderMetric {
        id: BuiltinProvider::LoopCollapse.id().to_string(),
        chars: loop_summary.len(),
        ms: t_collapse.elapsed().as_millis() as u64,
        status: collapse_status,
    });

    let t_eh = Instant::now();
    let (eh_skeleton, eh_status) = if BuiltinProvider::EhSkeleton.enabled(spec) {
        let rendered = disasm::build_eh_skeleton(image, address, |va| {
            lookup_verified_callee(va)
                .map(|vc| format!("VERIFIED: {}", vc.cpp_signature))
                .or_else(|| format_name_comment(va))
        });
        let status = if rendered.is_empty() { "empty" } else { "ok" };
        (rendered, status)
    } else {
        (String::new(), "disabled")
    };
    metrics.push(ProviderMetric {
        id: BuiltinProvider::EhSkeleton.id().to_string(),
        chars: eh_skeleton.len(),
        ms: t_eh.elapsed().as_millis() as u64,
        status: eh_status,
    });

    let t_inlined = Instant::now();
    let (inlined_helpers, inlined_status) = if BuiltinProvider::InlinedHelpers.enabled(spec) {
        let rendered = format_inlined_helpers(address);
        let status = if rendered.is_empty() { "empty" } else { "ok" };
        (rendered, status)
    } else {
        (String::new(), "disabled")
    };
    metrics.push(ProviderMetric {
        id: BuiltinProvider::InlinedHelpers.id().to_string(),
        chars: inlined_helpers.len(),
        ms: t_inlined.elapsed().as_millis() as u64,
        status: inlined_status,
    });

    let t_callees = Instant::now();
    let callees_text = callee_context_with_options(
        &BTreeSet::from([address]),
        &BTreeSet::from([address]),
        spec.arity_census,
    )?;
    metrics.push(ProviderMetric {
        id: if spec.arity_census {
            "callees_arity".to_string()
        } else {
            BuiltinProvider::Callees.id().to_string()
        },
        chars: callees_text.len(),
        ms: t_callees.elapsed().as_millis() as u64,
        status: "ok",
    });

    let t_mined = Instant::now();
    let mined_facts = format_mined_context(address, if unit.free() { "" } else { &unit.name });
    metrics.push(ProviderMetric {
        id: BuiltinProvider::MinedFacts.id().to_string(),
        chars: mined_facts.len(),
        ms: t_mined.elapsed().as_millis() as u64,
        status: if mined_facts.is_empty() {
            "empty"
        } else {
            "ok"
        },
    });

    let t_vt = Instant::now();
    let vtable_siblings = if !unit.free() {
        vtable_sibling_context(address, 1)
    } else {
        String::new()
    };
    metrics.push(ProviderMetric {
        id: BuiltinProvider::VtableSiblings.id().to_string(),
        chars: vtable_siblings.len(),
        ms: t_vt.elapsed().as_millis() as u64,
        status: if vtable_siblings.is_empty() {
            "empty"
        } else {
            "ok"
        },
    });

    let t_ex = Instant::now();
    let (examples, ex_status) = if BuiltinProvider::Examples.enabled(spec) && example_limit > 0 {
        let rendered = embeddings::retrieve_similar_examples_for_unit(
            image,
            address,
            size,
            &unit.name,
            ghidra_pseudo,
            listing,
            example_limit,
            min_similarity,
        );
        let status = if rendered.is_empty() { "empty" } else { "ok" };
        (rendered, status)
    } else {
        (String::new(), "disabled")
    };
    metrics.push(ProviderMetric {
        id: BuiltinProvider::Examples.id().to_string(),
        chars: examples.len(),
        ms: t_ex.elapsed().as_millis() as u64,
        status: ex_status,
    });

    metrics.push(ProviderMetric {
        id: BuiltinProvider::KunaObjDiff.id().to_string(),
        chars: 0,
        ms: 0,
        status: if BuiltinProvider::KunaObjDiff.enabled(spec) {
            "enabled"
        } else {
            "disabled"
        },
    });
    metrics.push(ProviderMetric {
        id: BuiltinProvider::SkeletonSplit.id().to_string(),
        chars: 0,
        ms: 0,
        status: if BuiltinProvider::SkeletonSplit.enabled(spec) {
            "enabled"
        } else {
            "disabled"
        },
    });
    metrics.push(ProviderMetric {
        id: BuiltinProvider::CheckpointFeedback.id().to_string(),
        chars: 0,
        ms: 0,
        status: if BuiltinProvider::CheckpointFeedback.enabled(spec) {
            "enabled"
        } else {
            "disabled"
        },
    });

    let t_ins = Instant::now();
    let (compiler_insights, ins_status) = if BuiltinProvider::CompilerInsights.enabled(spec) {
        let rendered = load_prompt_insights(
            listing,
            ghidra_pseudo,
            DEFAULT_PROMPT_INSIGHTS_LIMIT,
            DEFAULT_PROMPT_INSIGHTS_MAX_CHARS,
        );
        let status = if rendered.is_empty() { "empty" } else { "ok" };
        (rendered, status)
    } else {
        (String::new(), "disabled")
    };
    metrics.push(ProviderMetric {
        id: BuiltinProvider::CompilerInsights.id().to_string(),
        chars: compiler_insights.len(),
        ms: t_ins.elapsed().as_millis() as u64,
        status: ins_status,
    });

    let attribution_json = serde_json::to_string(&metrics).unwrap_or_else(|_| "[]".to_string());
    Ok(TargetContextBundle {
        pseudo_section,
        orig_kuna_c,
        callees_text,
        mined_facts,
        vtable_siblings,
        examples,
        compiler_insights,
        eh_skeleton,
        inlined_helpers,
        collapsed_listing,
        loop_summary,
        attribution_json,
    })
}

fn resolve_pseudoc(
    unit: &recipe::UnitFile,
    address: u64,
    ghidra_pseudo: &str,
    spec: &ContextSpec,
) -> Result<(String, Option<String>, ProviderMetric), crate::Error> {
    let started = Instant::now();
    let prefix = BuiltinProvider::PseudoC.id();
    if spec.pseudoc_source == "ghidra" {
        return Ok((
            ghidra_pseudo.to_string(),
            None,
            ProviderMetric {
                id: format!("{prefix}_ghidra"),
                chars: ghidra_pseudo.len(),
                ms: started.elapsed().as_millis() as u64,
                status: "ok",
            },
        ));
    }

    let root = rebyte_core::workspace::root()?;
    // Mandatory toolchain gate: fail loudly if Kuna is missing or wrong commit.
    let _ = kuna::require_kuna_for(&root)?;
    let class_name = (!unit.free()).then_some(unit.name.as_str());
    if let Ok(mut map) = kuna::decompile_targets_cached(&root, class_name, &[address])
        && let Some(kfn) = map.remove(&address)
        && !kfn.pseudo_c.trim().is_empty()
    {
        let rendered = format_kuna_pseudoc(&kfn, ghidra_pseudo, spec.pseudoc_source == "both");
        let status = if kfn.from_cache { "cache_hit" } else { "ok" };
        let id = format!("{prefix}_{}", spec.pseudoc_source);
        return Ok((
            rendered.clone(),
            Some(kfn.pseudo_c),
            ProviderMetric {
                id,
                chars: rendered.len(),
                ms: started.elapsed().as_millis() as u64,
                status,
            },
        ));
    }

    // Per-function graceful fallback ONLY when Kuna is installed (`require_kuna_for` passed)
    // but failed or returned empty code on this specific address.
    Ok((
        ghidra_pseudo.to_string(),
        None,
        ProviderMetric {
            id: format!("{prefix}_{}", spec.pseudoc_source),
            chars: ghidra_pseudo.len(),
            ms: started.elapsed().as_millis() as u64,
            status: "fallback_ghidra",
        },
    ))
}

/// Formats Kuna typed pseudo-C (optionally paired with Ghidra pseudo-C when `include_ghidra`).
pub(crate) fn format_kuna_pseudoc(
    kfn: &kuna::KunaDecompiledFn,
    ghidra_pseudo: &str,
    include_ghidra: bool,
) -> String {
    let header = format!(
        "// Decompiled by Kuna (assertions applied: {})\n{}",
        kfn.assertions_applied,
        kfn.pseudo_c.trim()
    );
    if include_ghidra {
        format!("{header}\n```\n\n## Ghidra reference pseudo-C\n\n```c\n{ghidra_pseudo}")
    } else {
        header
    }
}

/// Appends a Kuna COFF `.obj` structural C diff to retry feedback when `context.kuna_obj_diff`
/// is enabled and the attempt verdict is `differs` or `not-covered`.
pub(crate) fn maybe_append_kuna_obj_diff(
    feedback: &mut String,
    outcome: &str,
    obj_path: Option<&Path>,
    address: u64,
    orig_kuna_c: Option<&str>,
    context: &ContextSpec,
) {
    if !context.kuna_obj_diff || !matches!(outcome, "differs" | "not-covered") {
        return;
    }
    let Some(obj_path) = obj_path else {
        return;
    };
    let Ok(root) = rebyte_core::workspace::root() else {
        return;
    };
    let Ok(install) = kuna::require_kuna_for(&root) else {
        return;
    };
    let owned_orig;
    let orig_c = match orig_kuna_c {
        Some(code) if !code.trim().is_empty() => code,
        _ => {
            let Ok(mut map) = kuna::decompile_targets_cached(&root, None, &[address]) else {
                return;
            };
            let Some(kfn) = map.remove(&address) else {
                return;
            };
            owned_orig = kfn.pseudo_c;
            &owned_orig
        }
    };
    let tmp_dir = rebyte_core::workspace::compile_tmp_dir_for(&root);
    if let Some(diff_block) = kuna::diff_trial_obj(&install, &tmp_dir, obj_path, address, orig_c) {
        feedback.push_str("\n\n");
        feedback.push_str(&diff_block);
    }
}

/// Computes `telemetry.calls.match_pct` (`0.0..=100.0`) from a [`judge::FunctionCheck`].
pub(crate) fn compute_match_pct(outcome: &str, result: &judge::FunctionCheck) -> Option<f64> {
    if outcome == "identical" {
        return Some(100.0);
    }
    if let Some(m) = result.diff_metrics {
        return Some(((m.match_pct as f64) * 100.0).round() / 100.0);
    }
    if let (Some(same), Some(bytes)) = (result.same, result.bytes)
        && bytes > 0
    {
        return Some(((same as f64 * 100.0 / bytes as f64) * 100.0).round() / 100.0);
    }
    None
}

/// Serializes structured instruction-diff counts into `telemetry.calls.diff_summary_json`.
pub(crate) fn format_diff_summary_json(result: &judge::FunctionCheck) -> Option<String> {
    let m = result.diff_metrics?;
    serde_json::to_string(&serde_json::json!({
        "match_pct": ((m.match_pct as f64) * 100.0).round() / 100.0,
        "orig_insns": m.orig_insns,
        "recomp_insns": m.recomp_insns,
        "matched": m.matched,
        "reg_only": m.reg_only,
        "offset_imm": m.offset_imm,
        "target": m.target,
        "missing": m.missing,
        "extra": m.extra,
    }))
    .ok()
}
