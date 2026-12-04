//! Bounded opt-in diff-aimed near-miss micro-rewriter (`nmrewrite`).
//!
//! Targets ONLY `equivalent` candidates whose disassembly differs from `orig` by `1..=10`
//! instructions, generates at most [`MAX_NMREWRITE_VARIANTS`] (`12`) deterministic MSVC 14.43
//! codegen micro-rewrites, compiles them in a single batched `cl.exe /MP` pass, and promotes
//! `equivalent` -> `identical` ONLY when [`compare::compare`] confirms a 100% byte-identical
//! match (never running FastVM emulation).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rebyte_core::config::ChecksSpec;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

use super::nmrewrite_rules::{
    rewrite_early_return_polarity, rewrite_inc_pre_post, rewrite_interlocked_exchange_add,
    rewrite_member_addr_pin, rewrite_temp_split_return, rewrite_while_do_while_guard,
    rewrite_zero_literal_unsigned,
};
use super::nmrewrite_scan::{
    mask_comments_and_strings, rewrite_commutative_add_eq, rewrite_if_else_ternary,
    rewrite_loop_bound_lt_ne, rewrite_loop_counter_sign, rewrite_ptr_null_explicit,
};
use crate::engines::binary::byte_compare as compare;
use crate::engines::binary::disasm::{self, DiffMetrics};
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::llm::work_files::write_text;
use crate::engines::msvc::{self, MicroCompileRequest};
use crate::systems::verify::unit_check as judge;

/// Hard upper bound on candidate rewrite variants generated per function.
pub const MAX_NMREWRITE_VARIANTS: usize = 12;

/// Minimum differing instruction count eligible for `nmrewrite`.
pub const MIN_NMREWRITE_DIFF_INSNS: usize = 1;

/// Maximum differing instruction count eligible for `nmrewrite`.
pub const MAX_NMREWRITE_DIFF_INSNS: usize = 10;

/// One deterministic C++ micro-rewrite candidate produced by [`generate_nmrewrite_variants`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewriteVariant {
    /// Stable rule identifier describing the applied MSVC 14.43 micro-rewrite.
    pub rule: &'static str,
    /// Rewritten function C++ source text.
    pub code: String,
}

/// Successful byte-identical promotion returned by [`try_nmrewrite_to_identical`].
pub struct NmRewriteMatch {
    /// Name of the rewrite rule that achieved a 100% byte-identical match.
    pub rule: &'static str,
    /// Rewritten function C++ source text.
    pub code: String,
    /// Full translation unit source text containing the promoted function.
    pub source_text: String,
    /// Byte comparison confirmation (`compared.identical == true`).
    pub compared: compare::Compared,
    /// Compiled COFF object and retained scratch `.obj` guard.
    pub retained: judge::RetainedObj,
}

/// Returns total differing instruction count from [`DiffMetrics`].
pub fn diff_insn_count(metrics: &DiffMetrics) -> usize {
    metrics.reg_only + metrics.offset_imm + metrics.target + metrics.missing + metrics.extra
}

/// Returns `true` when `diff_insns` falls inside the near-miss window (`1..=10`).
pub fn is_eligible_diff_distance(diff_insns: usize) -> bool {
    (MIN_NMREWRITE_DIFF_INSNS..=MAX_NMREWRITE_DIFF_INSNS).contains(&diff_insns)
}

/// Generates up to [`MAX_NMREWRITE_VARIANTS`] (`12`) deduplicated deterministic MSVC 14.43
/// micro-rewrite variants for `code` when `diff_insns` is in `1..=10`.
pub fn generate_nmrewrite_variants(code: &str, diff_insns: usize) -> Vec<RewriteVariant> {
    generate_nmrewrite_variants_with_hints(code, diff_insns, &[])
}

/// Like [`generate_nmrewrite_variants`], prioritizing rules that match symptoms observed in
/// `diff_lines` while preserving deduplication and the strict `<= 12` cap.
pub fn generate_nmrewrite_variants_with_hints(
    code: &str,
    diff_insns: usize,
    diff_lines: &[String],
) -> Vec<RewriteVariant> {
    if !is_eligible_diff_distance(diff_insns) || code.trim().is_empty() {
        return Vec::new();
    }

    type RuleFn = fn(&str, &[u8]) -> Option<String>;
    let rules: [(&'static str, RuleFn); 12] = [
        ("loop_bound_lt_ne", rewrite_loop_bound_lt_ne),
        ("loop_counter_sign", rewrite_loop_counter_sign),
        ("if_else_ternary", rewrite_if_else_ternary),
        ("commutative_add_eq", rewrite_commutative_add_eq),
        ("ptr_null_explicit", rewrite_ptr_null_explicit),
        ("inc_pre_post", rewrite_inc_pre_post),
        ("temp_split_return", rewrite_temp_split_return),
        ("while_do_while_guard", rewrite_while_do_while_guard),
        ("zero_literal_unsigned", rewrite_zero_literal_unsigned),
        ("member_addr_pin", rewrite_member_addr_pin),
        ("early_return_polarity", rewrite_early_return_polarity),
        ("interlocked_exchange_add", rewrite_interlocked_exchange_add),
    ];

    let diff_blob = diff_lines.join("\n").to_ascii_lowercase();
    let mut ordered: Vec<(u8, usize, &'static str, RuleFn)> = rules
        .into_iter()
        .enumerate()
        .map(|(idx, (name, func))| (rule_priority(name, &diff_blob), idx, name, func))
        .collect();
    ordered.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    let masked = mask_comments_and_strings(code);
    let mut seen: HashSet<String> = HashSet::with_capacity(MAX_NMREWRITE_VARIANTS + 1);
    seen.insert(code.to_string());
    let mut out = Vec::with_capacity(MAX_NMREWRITE_VARIANTS);

    for (_, _, name, func) in ordered {
        if out.len() >= MAX_NMREWRITE_VARIANTS {
            break;
        }
        if let Some(rewritten) = func(code, &masked)
            && seen.insert(rewritten.clone())
        {
            out.push(RewriteVariant {
                rule: name,
                code: rewritten,
            });
        }
    }
    out
}

fn rule_priority(rule: &str, diff_lower: &str) -> u8 {
    if diff_lower.is_empty() {
        return 0;
    }
    match rule {
        "interlocked_exchange_add" if diff_lower.contains("lock") => 3,
        "if_else_ternary" if diff_lower.contains("cmov") => 3,
        "loop_counter_sign" | "zero_literal_unsigned"
            if diff_lower.contains("jl ")
                || diff_lower.contains("jge ")
                || diff_lower.contains("jb ")
                || diff_lower.contains("jae ") =>
        {
            2
        }
        "early_return_polarity" | "ptr_null_explicit"
            if diff_lower.contains("je ")
                || diff_lower.contains("jne ")
                || diff_lower.contains("jz ")
                || diff_lower.contains("jnz ") =>
        {
            2
        }
        "member_addr_pin" | "temp_split_return" if diff_lower.contains("mov ") => 1,
        _ => 0,
    }
}

/// Attempts to promote an already-`equivalent` candidate within `1..=10` differing instructions
/// to 100% byte-identical via one batched `cl.exe /MP` compile and `byte_compare::compare` ONLY.
///
/// Returns `Ok(None)` immediately when `checks.nmrewrite` is `false`, when the diff distance is
/// outside `1..=10`, or when none of the `<= 12` variants compiles to an exact byte match.
#[allow(clippy::too_many_arguments)]
pub fn try_nmrewrite_to_identical(
    unit: &recipe::UnitFile,
    address: u64,
    size: u64,
    raw_source: &str,
    code: &str,
    current_coff: &ObjectFile,
    trial: &Path,
    attempt_number: u64,
    image: &OrigImage,
    checks: &ChecksSpec,
) -> Result<Option<NmRewriteMatch>, crate::Error> {
    if !checks.nmrewrite {
        return Ok(None);
    }
    let symbol_hint = unit.row(address).map(|r| r.symbol.as_str()).unwrap_or("");
    let Some((sym, sec)) = current_coff.function(address, symbol_hint) else {
        return Ok(None);
    };
    let checked_size = disasm::code_size_bounded(
        image,
        address,
        size as usize,
        crate::engines::ghidra_data::next_function_address(address),
    );
    let baseline = compare::compare(image, current_coff, sym, sec, address, checked_size);
    if baseline.identical {
        return Ok(None);
    }
    let classified = disasm::classified_diff_with_metrics(&baseline.orig, &baseline.recomp)?;
    let diff_insns = diff_insn_count(&classified.metrics);
    if !is_eligible_diff_distance(diff_insns) {
        return Ok(None);
    }

    let variants = generate_nmrewrite_variants_with_hints(code, diff_insns, &classified.lines);
    if variants.is_empty() {
        return Ok(None);
    }

    let nm_dir = trial.join(format!("nmrewrite_t{attempt_number}"));
    let mut requests = Vec::with_capacity(variants.len());
    let mut sources = Vec::with_capacity(variants.len());
    for (idx, variant) in variants.iter().enumerate() {
        let src_text =
            rebyte_core::source_sections::upsert_cpp_section(raw_source, address, &variant.code);
        let src_path = nm_dir.join(format!("{}_nm_{idx}.cpp", unit.stem));
        write_text(&src_path, &src_text)?;
        requests.push(MicroCompileRequest {
            source: src_path,
            stem_name: format!("{}__{address:x}_t{attempt_number}_nm{idx}", unit.stem),
        });
        sources.push(src_text);
    }

    let search = include_search_dirs(unit, trial)?;
    let compiled = msvc::compile_units_micro_batch(&requests, &search, msvc::toolset::FLAGS)?;

    let mut winner: Option<NmRewriteMatch> = None;
    for ((variant, source_text), (obj_opt, _log)) in variants.into_iter().zip(sources).zip(compiled)
    {
        let Some(obj_path) = obj_opt else {
            continue;
        };
        if winner.is_some() {
            msvc::cleanup_scratch_obj(&obj_path);
            continue;
        }
        let Ok(coff) = ObjectFile::load(&obj_path) else {
            msvc::cleanup_scratch_obj(&obj_path);
            continue;
        };
        if !coff.conflicting_fun_overloads().is_empty() {
            msvc::cleanup_scratch_obj(&obj_path);
            continue;
        }
        let Some((cand_sym, cand_sec)) = coff.function(address, symbol_hint) else {
            msvc::cleanup_scratch_obj(&obj_path);
            continue;
        };
        // Strictly `byte_compare`-only verification: never invokes FastVM emulation.
        let compared = compare::compare(image, &coff, cand_sym, cand_sec, address, checked_size);
        if compared.identical {
            rebyte_core::job_context::emit_stdout(format!(
                "  {} {address:#x}: nmrewrite promoted equivalent -> identical via `{}` (0 tokens, byte_compare)",
                unit.name, variant.rule
            ));
            winner = Some(NmRewriteMatch {
                rule: variant.rule,
                code: variant.code,
                source_text,
                compared,
                retained: judge::RetainedObj {
                    coff,
                    path: obj_path,
                },
            });
        } else {
            msvc::cleanup_scratch_obj(&obj_path);
        }
    }

    Ok(winner)
}

fn include_search_dirs(
    unit: &recipe::UnitFile,
    trial: &Path,
) -> Result<Vec<PathBuf>, crate::Error> {
    let mut search = vec![trial.join("include")];
    let root = paths::root()?;
    let engine_include = paths::engine_include_dir(&root);
    let area_include = engine_include.join(&unit.area);
    if area_include.is_dir() && !search.contains(&area_include) {
        search.push(area_include);
    }
    search.push(engine_include);
    Ok(search)
}
