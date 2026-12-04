//! Read-only fixed-dataset A/B benchmark harness (`rebyte trial`).
//!
//! Evaluates multiple prompt-context / model variants on identical immutable target snapshots
//! in isolated `.rebyte/trials/ab-<ts>/` directories without touching `/engine/` or `state.db`.

mod report;
mod runner;
mod spec;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::time::Instant;

use clap::Args;
use clap::builder::RangedU64ValueParser;
use rebyte_core::units::FunctionState;
use rebyte_core::workspace as paths;

use crate::engines::kuna;
use crate::engines::llm::catalog::ModelRef;
use crate::engines::llm::example_retrieval as embeddings;
use crate::engines::llm::work_files::write_text;
pub use report::{FunctionTrialResult, VariantSummary, render_markdown_report, summarize_variant};
pub use spec::{DEFAULT_TRIAL_MODEL, TrialTarget, VariantSpec, parse_suite_text, parse_variant};

fn parse_hex_va(raw: &str) -> Result<u64, String> {
    let trimmed = raw.trim();
    let hex = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    u64::from_str_radix(hex, 16).map_err(|_| format!("invalid hex virtual address `{raw}`"))
}

fn parse_positive_usize(raw: &str) -> Result<usize, String> {
    let n: usize = raw
        .parse()
        .map_err(|_| format!("invalid positive integer `{raw}`"))?;
    if n == 0 {
        return Err("must be >= 1".to_string());
    }
    Ok(n)
}

/// Arguments for `rebyte trial`.
#[derive(Args, Debug, Clone, PartialEq)]
pub struct TrialArgs {
    /// Explicit target virtual addresses (repeatable, e.g. `--fn 0x140123450`).
    #[arg(long = "fn", value_name = "ADDR", value_parser = parse_hex_va)]
    pub fns: Vec<u64>,
    /// File containing newline/comma-separated hex addresses (`#` comments allowed).
    #[arg(long, value_name = "FILE")]
    pub suite: Option<PathBuf>,
    /// Deterministic stratified sample size across byte bands (used when `--fn` and `--suite` are omitted).
    #[arg(long, value_name = "N", value_parser = parse_positive_usize)]
    pub sample: Option<usize>,
    /// Restrict `--sample` targets to one area (e.g. `shared`).
    #[arg(long, value_name = "AREA")]
    pub area: Option<String>,
    /// Comma-separated states eligible for `--sample` (default: `open,review`).
    #[arg(long, default_value = "open,review", value_name = "STATES")]
    pub state: String,
    /// Variant specification (`name` or `name=profile:kuna_full|t3_large_fn,pseudoc:kuna|ghidra|both,obj_diff:on|off,examples:on|off,arity:on|off,skeleton_split:on|off,loop_collapse:on|off,eh_skeleton:on|off,inlined_helpers:on|off,checkpoint_feedback:on|off,model:REF,tries:N`).
    #[arg(long = "variant", required = true, value_name = "SPEC")]
    pub variants: Vec<String>,
    /// Default model for variants that omit `model:...`.
    #[arg(long, default_value = DEFAULT_TRIAL_MODEL, value_name = "PROVIDER/MODEL[:EFFORT]")]
    pub model: String,
    /// Default max attempts per function per variant.
    #[arg(long, default_value_t = 2, value_name = "N", value_parser = RangedU64ValueParser::<u64>::new().range(1..))]
    pub tries: u64,
    /// Concurrent functions evaluated per variant.
    #[arg(long, default_value_t = 4, value_name = "N", value_parser = parse_positive_usize)]
    pub jobs: usize,
    /// Output directory for isolated trial workspaces and `report.md` (default: `.rebyte/trials/ab-<ts>`).
    #[arg(long, value_name = "DIR")]
    pub out: Option<PathBuf>,
}

/// Runs the fixed-dataset A/B trial matrix and writes `<out>/report.md`.
pub fn run(args: &TrialArgs) -> Result<i32, crate::Error> {
    embeddings::set_corpus_read_only();
    let root = paths::root()?;
    let default_model = ModelRef::parse(&args.model)?;

    let mut variants = Vec::with_capacity(args.variants.len());
    let mut seen_names = std::collections::BTreeSet::new();
    for raw in &args.variants {
        let parsed = parse_variant(raw, default_model, args.tries)?;
        if !seen_names.insert(parsed.name.clone()) {
            return Err(crate::Error::Service(format!(
                "duplicate --variant name `{}`",
                parsed.name
            )));
        }
        variants.push(parsed);
    }

    let needs_kuna = variants
        .iter()
        .any(|v| v.context.pseudoc_source != "ghidra" || v.context.kuna_obj_diff);
    if needs_kuna {
        let _ = kuna::require_kuna_for(&root)?;
    }

    let mut states = Vec::new();
    for tok in args.state.split(',') {
        let t = tok.trim();
        if !t.is_empty() {
            states.push(FunctionState::parse(t)?);
        }
    }
    if states.is_empty() {
        states.push(FunctionState::Open);
    }

    let targets = spec::resolve_targets(
        &root,
        &args.fns,
        args.suite.as_deref(),
        args.sample,
        args.area.as_deref(),
        &states,
    )?;

    let out_dir = match &args.out {
        Some(path) => path.clone(),
        None => {
            let ts = rebyte_core::db_access::unix_now();
            paths::trials_for(&root).join(format!("ab-{ts}"))
        }
    };
    std::fs::create_dir_all(&out_dir).map_err(|source| crate::Error::Io {
        op: "creating",
        path: out_dir.clone(),
        source,
    })?;

    println!(
        "rebyte trial: {} target(s) x {} variant(s)  jobs={}  out={}",
        targets.len(),
        variants.len(),
        args.jobs,
        out_dir.display()
    );

    let snapshots = runner::load_snapshots(&root, &targets)?;
    let mut all_results: Vec<FunctionTrialResult> = Vec::new();
    let mut summaries: Vec<VariantSummary> = Vec::new();

    for variant in &variants {
        println!(
            "\n=== Variant `{}` ({}, pseudoc={}, obj_diff={}, examples={}, arity={}, insights={}, split={}, collapse={}, eh={}, inlined={}, ckpt={}, tries={}) ===",
            variant.name,
            variant.model,
            variant.context.pseudoc_source,
            variant.context.kuna_obj_diff,
            variant.context.examples,
            variant.context.arity_census,
            variant.context.compiler_insights,
            variant.context.skeleton_split,
            variant.context.loop_collapse,
            variant.context.eh_skeleton,
            variant.context.inlined_helpers,
            variant.context.checkpoint_feedback,
            variant.tries,
        );
        let started = Instant::now();
        let variant_dir = out_dir.join(&variant.name);
        let rows = runner::run_variant(variant, &snapshots, &variant_dir, args.jobs)?;
        let summary = summarize_variant(variant, &rows, started.elapsed().as_secs_f64());
        summaries.push(summary);
        all_results.extend(rows);
    }

    let markdown = render_markdown_report(&targets, &variants, &summaries, &all_results);
    let report_path = out_dir.join("report.md");
    write_text(&report_path, &markdown)?;
    println!("\n{markdown}\nReport saved to {}", report_path.display());
    Ok(0)
}
