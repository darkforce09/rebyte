//! Metric aggregation and Markdown/stdout report rendering for `rebyte trial`.

use std::collections::BTreeMap;

use super::spec::{TrialTarget, VariantSpec};

/// Outcome of running one target function under one variant.
#[derive(Debug, Clone)]
pub struct FunctionTrialResult {
    pub variant: String,
    pub address: u64,
    pub bytes: u64,
    pub unit_label: String,
    pub final_outcome: String,
    pub accepted: bool,
    pub pass_try: Option<u64>,
    pub attempts: u64,
    pub best_match_pct: Option<f64>,
    pub had_no_build: bool,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub wall_secs: f64,
}

/// Aggregated statistics for one variant across the benchmark dataset.
#[derive(Debug, Clone)]
pub struct VariantSummary {
    pub name: String,
    pub model: String,
    pub pseudoc_source: String,
    pub kuna_obj_diff: bool,
    pub examples: bool,
    pub arity_census: bool,
    pub compiler_insights: bool,
    pub total: usize,
    pub pass_at_1: usize,
    pub pass_at_n: usize,
    pub identical: usize,
    pub equivalent: usize,
    pub not_covered: usize,
    pub differs: usize,
    pub no_build_attempts: usize,
    pub call_errors: usize,
    pub total_attempts: u64,
    pub avg_match_pct: f64,
    pub avg_input_tokens: f64,
    pub avg_output_tokens: f64,
    pub cache_hit_pct: f64,
    pub total_wall_secs: f64,
    pub avg_wall_secs: f64,
}

/// Computes aggregated metrics for one variant from its per-function trial results.
pub fn summarize_variant(
    spec: &VariantSpec,
    rows: &[FunctionTrialResult],
    variant_wall_secs: f64,
) -> VariantSummary {
    let total = rows.len();
    let mut pass_at_1 = 0usize;
    let mut pass_at_n = 0usize;
    let mut identical = 0usize;
    let mut equivalent = 0usize;
    let mut not_covered = 0usize;
    let mut differs = 0usize;
    let mut no_build_attempts = 0usize;
    let mut call_errors = 0usize;
    let mut total_attempts = 0u64;
    let mut match_sum = 0.0f64;
    let mut match_cnt = 0usize;
    let mut in_sum = 0u64;
    let mut out_sum = 0u64;
    let mut cache_sum = 0u64;
    let mut fn_wall_sum = 0.0f64;

    for r in rows {
        if r.accepted {
            pass_at_n += 1;
            if r.pass_try == Some(1) {
                pass_at_1 += 1;
            }
        }
        match r.final_outcome.as_str() {
            "identical" => identical += 1,
            "equivalent" => equivalent += 1,
            "not-covered" => not_covered += 1,
            "call-error" | "truncated" => call_errors += 1,
            s if s.starts_with("differs") => differs += 1,
            _ => {}
        }
        if r.had_no_build {
            no_build_attempts += 1;
        }
        total_attempts += r.attempts;
        if let Some(pct) = r.best_match_pct {
            match_sum += pct;
            match_cnt += 1;
        }
        in_sum += r.input_tokens;
        out_sum += r.output_tokens;
        cache_sum += r.cache_read_tokens;
        fn_wall_sum += r.wall_secs;
    }

    let denom = total.max(1) as f64;
    let total_prompt = (in_sum + cache_sum) as f64;
    VariantSummary {
        name: spec.name.clone(),
        model: spec.model.to_string(),
        pseudoc_source: spec.context.pseudoc_source.clone(),
        kuna_obj_diff: spec.context.kuna_obj_diff,
        examples: spec.context.examples,
        arity_census: spec.context.arity_census,
        compiler_insights: spec.context.compiler_insights,
        total,
        pass_at_1,
        pass_at_n,
        identical,
        equivalent,
        not_covered,
        differs,
        no_build_attempts,
        call_errors,
        total_attempts,
        avg_match_pct: if match_cnt > 0 {
            match_sum / match_cnt as f64
        } else {
            0.0
        },
        avg_input_tokens: in_sum as f64 / denom,
        avg_output_tokens: out_sum as f64 / denom,
        cache_hit_pct: if total_prompt > 0.0 {
            cache_sum as f64 * 100.0 / total_prompt
        } else {
            0.0
        },
        total_wall_secs: variant_wall_secs,
        avg_wall_secs: fn_wall_sum / denom,
    }
}

/// Formats the full Markdown A/B comparison report (variant scoreboard + per-function matrix).
pub fn render_markdown_report(
    targets: &[TrialTarget],
    variants: &[VariantSpec],
    summaries: &[VariantSummary],
    results: &[FunctionTrialResult],
) -> String {
    let mut out = String::from("# Rebyte A/B Trial Report\n\n");
    out.push_str(&format!(
        "- **Targets:** {} functions\n- **Variants:** {}\n\n",
        targets.len(),
        variants
            .iter()
            .map(|v| format!("`{}`", v.name))
            .collect::<Vec<_>>()
            .join(", ")
    ));

    out.push_str("## Variant Scoreboard\n\n");
    out.push_str(
        "| Variant | Model | Context | pass@1 | pass@N | id/eq/nc/diff | no-build fn% | avg match% | cache% | avg out tok | avg fn s | wall s |\n",
    );
    out.push_str("|---|---|---|---:|---:|---|---:|---:|---:|---:|---:|---:|\n");
    for s in summaries {
        let p1 = pct(s.pass_at_1, s.total);
        let pn = pct(s.pass_at_n, s.total);
        let nb = pct(s.no_build_attempts, s.total);
        let ctx = format!(
            "pc={}, diff={}, ex={}, ar={}, ins={}",
            s.pseudoc_source,
            on_off(s.kuna_obj_diff),
            on_off(s.examples),
            on_off(s.arity_census),
            on_off(s.compiler_insights),
        );
        out.push_str(&format!(
            "| `{}` | `{}` | {} | {}/{} ({:.1}%) | {}/{} ({:.1}%) | {}/{}/{}/{} | {:.1}% | {:.1}% | {:.1}% | {:.0} | {:.1}s | {:.1}s |\n",
            s.name,
            s.model,
            ctx,
            s.pass_at_1,
            s.total,
            p1,
            s.pass_at_n,
            s.total,
            pn,
            s.identical,
            s.equivalent,
            s.not_covered,
            s.differs,
            nb,
            s.avg_match_pct,
            s.cache_hit_pct,
            s.avg_output_tokens,
            s.avg_wall_secs,
            s.total_wall_secs,
        ));
    }

    out.push_str("\n## Per-Function Matrix\n\n");
    let mut by_key: BTreeMap<(u64, &str), &FunctionTrialResult> = BTreeMap::new();
    for r in results {
        by_key.insert((r.address, r.variant.as_str()), r);
    }
    out.push_str("| VA | Bytes | Unit |");
    for v in variants {
        out.push_str(&format!(" {} |", v.name));
    }
    out.push('\n');
    out.push_str("|---|---:|---|");
    for _ in variants {
        out.push_str("---|");
    }
    out.push('\n');
    for t in targets {
        out.push_str(&format!(
            "| `{:#x}` | {} | `{}/{}` |",
            t.address, t.bytes, t.area, t.stem
        ));
        for v in variants {
            let cell = match by_key.get(&(t.address, v.name.as_str())) {
                Some(r) => {
                    let try_note = r
                        .pass_try
                        .map(|n| format!(" @t{n}"))
                        .unwrap_or_else(|| format!(" ({}t)", r.attempts));
                    let m = r
                        .best_match_pct
                        .map(|p| format!(" {p:.0}%"))
                        .unwrap_or_default();
                    format!("{}{try_note}{m} ({:.1}s)", r.final_outcome, r.wall_secs)
                }
                None => "-".to_string(),
            };
            out.push_str(&format!(" {cell} |"));
        }
        out.push('\n');
    }
    out
}

fn pct(num: usize, den: usize) -> f64 {
    if den == 0 {
        0.0
    } else {
        num as f64 * 100.0 / den as f64
    }
}

fn on_off(flag: bool) -> &'static str {
    if flag { "on" } else { "off" }
}
