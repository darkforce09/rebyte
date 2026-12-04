//! Unit tests for `rebyte trial` variant parsing, dataset stratification, snapshot stripping,
//! and Markdown scoreboard aggregation.

use super::report::{FunctionTrialResult, render_markdown_report, summarize_variant};
use super::runner::strip_target_section;
use super::spec::{TrialTarget, parse_suite_text, parse_variant, stratify_sample};
use crate::engines::llm::catalog::ModelRef;

#[test]
fn parse_variant_handles_context_toggles_and_overrides() {
    let default_model = ModelRef::parse("agy/gemini-4-hydrogen:low").unwrap();

    let v1 = parse_variant(
        "ghidra_base=pseudoc:ghidra,obj_diff:off,examples:on,arity:off,insights:on",
        default_model,
        2,
    )
    .expect("valid variant");
    assert_eq!(v1.name, "ghidra_base");
    assert_eq!(v1.model, default_model);
    assert_eq!(v1.tries, 2);
    assert_eq!(v1.context.pseudoc_source, "ghidra");
    assert!(!v1.context.kuna_obj_diff);
    assert!(v1.context.examples);
    assert!(!v1.context.arity_census);
    assert!(v1.context.compiler_insights);

    let v2 = parse_variant(
        "kuna_med=pseudoc:both,obj_diff:on,model:agy/gemini-4-hydrogen:medium,tries:3",
        default_model,
        2,
    )
    .expect("valid variant with model override");
    assert_eq!(v2.context.pseudoc_source, "both");
    assert!(v2.context.kuna_obj_diff);
    assert!(!v2.context.compiler_insights);
    assert_eq!(v2.model.to_string(), "agy/gemini-4-hydrogen:medium");
    assert_eq!(v2.tries, 3);

    assert!(parse_variant("bad=pseudoc:ida", default_model, 2).is_err());
    assert!(parse_variant("bad=obj_diff:maybe", default_model, 2).is_err());
    assert!(parse_variant("bad=unknown:1", default_model, 2).is_err());
    assert!(parse_variant("bad name=pseudoc:kuna", default_model, 2).is_err());
}

#[test]
fn parse_suite_text_and_stratify_sample_are_deterministic() {
    let text = "\
# benchmark suite
0x140001000
140002000, 0x140001000 # duplicate ignored
0x140003000  # inline comment
";
    let addrs = parse_suite_text(text).expect("valid suite");
    assert_eq!(addrs, vec![0x140001000, 0x140002000, 0x140003000]);

    let make = |va: u64, bytes: u64| TrialTarget {
        address: va,
        bytes,
        area: "shared".to_string(),
        stem: "Unit".to_string(),
        unit_name: "Unit".to_string(),
        state: "open".to_string(),
    };
    let pool = vec![
        make(0x140000100, 32),
        make(0x140000200, 48),
        make(0x140000300, 128),
        make(0x140000400, 320),
        make(0x140000500, 700),
        make(0x140000600, 1600),
    ];
    let picked = stratify_sample(&pool, 5);
    assert_eq!(picked.len(), 5);
    // One from each of the 5 byte buckets.
    assert_eq!(
        picked.iter().map(|t| t.bytes).collect::<Vec<_>>(),
        vec![32, 128, 320, 700, 1600]
    );
}

#[test]
fn strip_target_section_removes_only_matching_function_block() {
    let src = "\
#include \"shared/Foo.h\"

// ---- 0x140001000
void FUN_140001000() {}

// ---- 0x140002000
int FUN_140002000() { return 42; }

// ---- 0x140003000
void FUN_140003000() {}
";
    let stripped = strip_target_section(src, 0x140002000);
    assert!(stripped.contains("FUN_140001000"), "{stripped}");
    assert!(!stripped.contains("FUN_140002000"), "{stripped}");
    assert!(stripped.contains("FUN_140003000"), "{stripped}");
}

#[test]
fn summarize_and_render_markdown_report_calculates_pass_and_cache_rates() {
    let model = ModelRef::parse("agy/gemini-4-hydrogen:low").unwrap();
    let v_a = parse_variant("ghidra=pseudoc:ghidra,obj_diff:off", model, 2).unwrap();
    let v_b = parse_variant("kuna=pseudoc:kuna,obj_diff:on", model, 2).unwrap();
    let targets = vec![
        TrialTarget {
            address: 0x140010000,
            bytes: 120,
            area: "shared".to_string(),
            stem: "A".to_string(),
            unit_name: "A".to_string(),
            state: "open".to_string(),
        },
        TrialTarget {
            address: 0x140020000,
            bytes: 340,
            area: "shared".to_string(),
            stem: "B".to_string(),
            unit_name: "B".to_string(),
            state: "open".to_string(),
        },
    ];
    let rows_a = vec![
        FunctionTrialResult {
            variant: "ghidra".to_string(),
            address: 0x140010000,
            bytes: 120,
            unit_label: "shared/A".to_string(),
            final_outcome: "identical".to_string(),
            accepted: true,
            pass_try: Some(1),
            attempts: 1,
            best_match_pct: Some(100.0),
            had_no_build: false,
            input_tokens: 10_000,
            output_tokens: 800,
            cache_read_tokens: 30_000,
            wall_secs: 12.0,
        },
        FunctionTrialResult {
            variant: "ghidra".to_string(),
            address: 0x140020000,
            bytes: 340,
            unit_label: "shared/B".to_string(),
            final_outcome: "differs".to_string(),
            accepted: false,
            pass_try: None,
            attempts: 2,
            best_match_pct: Some(80.0),
            had_no_build: true,
            input_tokens: 20_000,
            output_tokens: 1200,
            cache_read_tokens: 20_000,
            wall_secs: 30.0,
        },
    ];
    let rows_b = vec![
        FunctionTrialResult {
            variant: "kuna".to_string(),
            address: 0x140010000,
            bytes: 120,
            unit_label: "shared/A".to_string(),
            final_outcome: "identical".to_string(),
            accepted: true,
            pass_try: Some(1),
            attempts: 1,
            best_match_pct: Some(100.0),
            had_no_build: false,
            input_tokens: 9_000,
            output_tokens: 700,
            cache_read_tokens: 31_000,
            wall_secs: 11.0,
        },
        FunctionTrialResult {
            variant: "kuna".to_string(),
            address: 0x140020000,
            bytes: 340,
            unit_label: "shared/B".to_string(),
            final_outcome: "equivalent".to_string(),
            accepted: true,
            pass_try: Some(2),
            attempts: 2,
            best_match_pct: Some(92.0),
            had_no_build: false,
            input_tokens: 15_000,
            output_tokens: 1100,
            cache_read_tokens: 25_000,
            wall_secs: 24.0,
        },
    ];
    let sum_a = summarize_variant(&v_a, &rows_a, 32.0);
    let sum_b = summarize_variant(&v_b, &rows_b, 26.0);
    assert_eq!((sum_a.pass_at_1, sum_a.pass_at_n), (1, 1));
    assert_eq!((sum_b.pass_at_1, sum_b.pass_at_n), (1, 2));
    assert!((sum_a.avg_match_pct - 90.0).abs() < 0.01);
    assert!((sum_b.avg_match_pct - 96.0).abs() < 0.01);

    let mut all = rows_a;
    all.extend(rows_b);
    let md = render_markdown_report(&targets, &[v_a, v_b], &[sum_a, sum_b], &all);
    assert!(md.contains("## Variant Scoreboard"), "{md}");
    assert!(md.contains("## Per-Function Matrix"), "{md}");
    assert!(md.contains("0x140020000"), "{md}");
    assert!(md.contains("equivalent @t2"), "{md}");
}

#[test]
fn parse_variant_supports_kuna_full_t3_large_fn_and_t3_toggles() {
    use rebyte_core::config::ContextSpec;

    let default_model = ModelRef::parse("agy/gemini-4-hydrogen:low").unwrap();

    let baseline = parse_variant("kuna_full", default_model, 2).expect("kuna_full");
    assert_eq!(baseline.context, ContextSpec::default());

    let t3 = parse_variant("t3_large_fn", default_model, 2).expect("t3_large_fn");
    assert_eq!(t3.context, ContextSpec::t3_large_fn());

    let custom = parse_variant(
        "t3_no_split=profile:t3_large_fn,skeleton_split:off,checkpoint_feedback:off",
        default_model,
        2,
    )
    .expect("preset with overrides");
    assert!(!custom.context.skeleton_split);
    assert!(!custom.context.checkpoint_feedback);
    assert!(custom.context.loop_collapse);
    assert!(custom.context.eh_skeleton);
    assert!(custom.context.inlined_helpers);

    let toggled = parse_variant(
        "only_eh=eh_skeleton:on,loop_collapse:on,inlined_helpers:on,skeleton_split:on,checkpoint_feedback:on",
        default_model,
        2,
    )
    .expect("explicit toggles");
    assert_eq!(toggled.context, ContextSpec::t3_large_fn());

    assert!(parse_variant("bad=profile:nonexistent", default_model, 2).is_err());
}
