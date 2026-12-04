//! Unit tests for palette tokens, verdict color mapping, and per-state sticky area hues.

use iced::Color;
use rebyte_core::FunctionState;

use crate::theme::{AreaHues, DARK, HUES_DARK, HUES_LIGHT, LIGHT, OutcomeStyle, hue_index, rgb};

fn distance(a: Color, b: Color) -> f32 {
    let (dr, dg, db) = (a.r - b.r, a.g - b.g, a.b - b.b);
    (dr * dr + dg * dg + db * db).sqrt()
}

#[test]
fn hues_are_stable() {
    let hues = AreaHues::default();
    assert_eq!(hue_index("network"), hue_index("network"));
    assert_eq!(hues.color(false, "ai-brain"), hues.color(false, "ai-brain"));
    assert_eq!(hues.color(true, "ai-brain"), hues.color(true, "ai-brain"));
}

#[test]
fn live_areas_get_distinct_sticky_hues_per_state() {
    let areas = ["a1", "a2", "a3", "a4", "a5", "a6"];
    let mut hues = AreaHues::default();
    hues.assign(&areas);
    let slots: Vec<usize> = areas.iter().map(|a| hues.slot_of(a)).collect();
    let mut unique = slots.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), areas.len());

    hues.assign(&["a3", "a1"]);
    assert_eq!(hues.slot_of("a1"), slots[0]);
    assert_eq!(hues.slot_of("a3"), slots[2]);

    // A separate AreaHues instance stays completely isolated (no global state).
    let fresh = AreaHues::default();
    for area in areas {
        assert_eq!(fresh.slot_of(area), hue_index(area));
    }
}

#[test]
fn hues_never_look_like_verdicts() {
    for pal in [LIGHT, DARK] {
        let hues = if pal.dark { HUES_DARK } else { HUES_LIGHT };
        for hex in hues {
            let hue = rgb(hex);
            for verdict in [pal.ok, pal.ok2, pal.warn, pal.bad, pal.accent] {
                assert!(
                    distance(hue, verdict) > 0.18,
                    "hue {hex:06x} too close to a reserved color"
                );
            }
        }
    }
}

#[test]
fn outcome_style_maps_words_to_colors_and_glyphs() {
    for pal in [LIGHT, DARK] {
        assert_eq!(
            pal.outcome_style("identical"),
            OutcomeStyle {
                color: pal.ok,
                glyph: "✔"
            }
        );
        assert_eq!(
            pal.outcome_style("equivalent"),
            OutcomeStyle {
                color: pal.ok2,
                glyph: "✔"
            }
        );
        assert_eq!(
            pal.outcome_style("header-ok"),
            OutcomeStyle {
                color: pal.ok,
                glyph: "✔"
            }
        );
        assert_eq!(
            pal.outcome_style("not-covered"),
            OutcomeStyle {
                color: pal.warn,
                glyph: "◐"
            }
        );
        assert_eq!(
            pal.outcome_style("differs"),
            OutcomeStyle {
                color: pal.bad,
                glyph: "✖"
            }
        );
        assert_eq!(
            pal.outcome_style("running"),
            OutcomeStyle {
                color: pal.accent,
                glyph: "·"
            }
        );
        assert_eq!(
            pal.outcome_style("unknown"),
            OutcomeStyle {
                color: pal.sub,
                glyph: "·"
            }
        );
        assert_eq!(pal.outcome("no-build"), pal.bad);
    }
}

#[test]
fn state_maps_all_function_states() {
    for pal in [LIGHT, DARK] {
        assert_eq!(pal.state(FunctionState::Identical), pal.ok);
        assert_eq!(pal.state(FunctionState::Equivalent), pal.ok2);
        assert_eq!(pal.state(FunctionState::Generated), pal.ok2);
        assert_eq!(pal.state(FunctionState::Library), pal.ok2);
        assert_eq!(pal.state(FunctionState::Review), pal.warn);
        assert_eq!(pal.state(FunctionState::Parked), pal.warn);
        assert_eq!(pal.state(FunctionState::Open), pal.open);
    }
}
