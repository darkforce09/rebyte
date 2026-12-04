//! Unit tests for the ladder view: steps chosen by size and the text and JSON shapes.

use super::ladder_view;
use crate::engines::llm::catalog::{LadderSelection, default_pipeline, ladders};

fn shown_labels(view: &str) -> Vec<String> {
    let json: serde_json::Value = serde_json::from_str(view).expect("JSON view");
    json["steps"]
        .as_array()
        .expect("steps")
        .iter()
        .map(|step| step["stored_label"].as_str().expect("label").to_string())
        .collect()
}

#[test]
fn view_lists_exactly_the_steps_for_the_size() {
    for ladder in ladders(&default_pipeline()).expect("every ladder resolves") {
        for size in [100, 300, 1500] {
            let expected: Vec<String> = ladder
                .steps_for_size(size)
                .iter()
                .map(|step| step.stored_label.clone())
                .collect();
            assert_eq!(
                shown_labels(&ladder_view(&ladder, Some(size), true)),
                expected,
                "{} at {size} B",
                ladder.name
            );
            let text = ladder_view(&ladder, Some(size), false);
            for step in ladder.steps_for_size(size) {
                assert!(text.contains(&step.model.backend_model()));
            }
        }
        assert_eq!(
            shown_labels(&ladder_view(&ladder, None, true)).len(),
            ladder.steps.len()
        );
    }
}

#[test]
fn single_model_view_has_one_step_for_every_size() {
    let single = LadderSelection {
        model: Some("claude/sonnet:low".to_string()),
        ..LadderSelection::default()
    }
    .resolve(&default_pipeline())
    .expect("single model");
    for size in [1, 100_000] {
        assert_eq!(
            shown_labels(&ladder_view(&single, Some(size), true)).len(),
            1
        );
    }
}
