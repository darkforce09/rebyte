//! Tests for tuning aggregation on fixture rows and job-log level filtering.

use rebyte_core::size_bands::SizeBand;
use rebyte_storage::CallRecord;

use super::logs::shown;
use super::{Dim, aggregate};

fn row(provider: &str, effort: &str, run_seq: i64, step: i64, outcome: &str) -> CallRecord {
    CallRecord {
        provider: Some(provider.to_string()),
        model: "sonnet".to_string(),
        effort: Some(effort.to_string()),
        run_seq: Some(run_seq),
        step_index: Some(step),
        bytes: Some(40),
        input_tokens: Some(100),
        output_tokens: Some(50),
        cost_usd: Some(0.5),
        outcome: outcome.to_string(),
        accepted: Some(matches!(outcome, "identical" | "equivalent")),
        ..CallRecord::default()
    }
}

fn band(id: &str, min_bytes: u64, max_bytes: u64) -> SizeBand {
    SizeBand {
        id: id.to_string(),
        all_engine: true,
        areas: Vec::new(),
        min_bytes,
        max_bytes,
        description: String::new(),
    }
}

#[test]
fn tuning_groups_count_first_tries_steps_and_acceptance() {
    let rows = vec![
        row("claude", "low", 1, 1, "differs"),
        row("claude", "low", 2, 1, "no-build"),
        row("claude", "low", 3, 2, "identical"),
        row("claude", "low", 1, 1, "identical"),
        row("claude", "high", 1, 1, "call-error"),
        row("claude", "high", 2, 1, "truncated"),
    ];
    let dims = Dim::parse_list("provider,effort").unwrap();
    let groups = aggregate(&rows, &dims, &[]);
    assert_eq!(groups.len(), 2);

    let high = &groups[0];
    assert_eq!(high.key["effort"], "high");
    assert_eq!((high.calls, high.accepted), (2, 0));
    assert_eq!((high.errors, high.truncated), (1, 1));
    assert_eq!(high.error_rate, Some(0.5));
    assert_eq!(high.attempts_to_accept, None);

    let low = &groups[1];
    assert_eq!((low.calls, low.accepted), (4, 2));
    assert_eq!((low.first_tries, low.first_try_accepted), (2, 1));
    assert_eq!(low.first_try_pass_rate, Some(0.5));
    assert_eq!(low.attempts_to_accept, Some(2.0));
    assert_eq!(low.tokens, 600);
    assert_eq!(low.tokens_per_accepted, Some(300.0));
    assert_eq!(low.cost_per_accepted, Some(1.0));
    assert_eq!((low.steps["1"].calls, low.steps["1"].accepted), (3, 1));
    assert_eq!((low.steps["2"].calls, low.steps["2"].accepted), (1, 1));
}

#[test]
fn tuning_band_uses_whole_engine_half_open_ranges() {
    let rows = vec![
        CallRecord {
            bytes: Some(25),
            ..row("claude", "low", 1, 1, "differs")
        },
        CallRecord {
            bytes: Some(24),
            ..row("claude", "low", 1, 1, "differs")
        },
    ];
    let bands = [band("sub25", 0, 25), band("25-50", 25, 50)];
    let groups = aggregate(&rows, &[Dim::Band], &bands);
    let keys: Vec<&str> = groups.iter().map(|g| g.key["band"].as_str()).collect();
    assert_eq!(keys, vec!["25-50", "sub25"]);
}

#[test]
fn unknown_tuning_dimension_is_rejected() {
    assert!(Dim::parse_list("provider,colour").is_err());
}

#[test]
fn debug_lines_are_hidden_unless_asked() {
    let debug = "2026-11-26T10:00:00.000Z DEBUG gemini-api: pacing 2.0s";
    let info = "2026-11-26T10:00:00.000Z INFO  Thing 0x140001000 L1 try 1: differs";
    assert!(!shown(debug, false));
    assert!(shown(debug, true));
    assert!(shown(info, false));
}
