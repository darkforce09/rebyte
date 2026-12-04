use std::collections::BTreeMap;

use rebyte_core::config::{
    AgentStageSpec, ChecksSpec, ContextSpec, HeaderStageSpec, LadderSpec, PatternStageSpec,
    PipelineConfig, StepSpec,
};

use super::*;

#[test]
fn model_ref_round_trips_through_its_text_form() {
    for text in ["claude/sonnet:low", "claude/opus", "claude/fable:xhigh"] {
        let parsed = ModelRef::parse(text).expect("valid reference");
        assert_eq!(parsed.to_string(), text);
        assert_eq!(ModelRef::parse(&parsed.to_string()), Ok(parsed));
    }
    let sonnet_low = ModelRef::parse("claude/sonnet:low").expect("valid reference");
    assert_eq!(sonnet_low.provider, ProviderId::Claude);
    assert_eq!(sonnet_low.model.name, "sonnet");
    assert_eq!(sonnet_low.effort, Some(Effort::Low));
    assert_eq!(sonnet_low.backend_model(), "sonnet:low");
    let opus = ModelRef::parse("claude/opus").expect("valid reference");
    assert_eq!(
        (opus.effort, opus.backend_model()),
        (None, "opus".to_string())
    );
}

#[test]
fn provider_ids_round_trip() {
    for id in ProviderId::ALL {
        assert_eq!(ProviderId::parse(id.as_str()), Some(id));
    }
    for effort in Effort::ALL {
        assert_eq!(Effort::parse(effort.as_str()), Some(effort));
    }
}

#[test]
fn model_ref_rejects_unknown_parts_and_names_what_is_valid() {
    assert!(matches!(
        ModelRef::parse("sonnet:low"),
        Err(CatalogError::Syntax { .. })
    ));
    let Err(CatalogError::UnknownProvider { given, valid }) = ModelRef::parse("openai/gpt:low")
    else {
        panic!("expected unknown provider");
    };
    assert_eq!(given, "openai");
    assert!(valid.contains(&"claude") && valid.contains(&"gemini-api"));

    let Err(CatalogError::UnknownModel { given, valid, .. }) = ModelRef::parse("claude/gpt") else {
        panic!("expected unknown model");
    };
    assert_eq!(given, "gpt");
    assert!(valid.contains(&"sonnet"));

    for provider in ProviderId::ALL {
        let text = format!("{provider}/anything");
        let Err(CatalogError::UnknownModel { valid, .. }) = ModelRef::parse(&text) else {
            panic!("expected unknown model for {text}");
        };
        assert_eq!(valid.len(), provider.models().len());
    }

    for (text, effort) in [
        ("claude/sonnet:ultra", "ultra"),
        ("claude/sonnet:xhigh", "xhigh"),
    ] {
        let Err(CatalogError::UnknownEffort { given, valid, .. }) = ModelRef::parse(text) else {
            panic!("expected unknown effort for {text}");
        };
        assert_eq!(given, effort);
        assert!(valid.contains(&"low") && !valid.contains(&"xhigh"));
    }
}

const PROVIDER_LAYER: Tuning = Tuning {
    timeout_secs: Some(100),
    outage_after_failures: Some(5),
    ..Tuning::INHERIT
};
const MODEL_LAYER: Tuning = Tuning {
    timeout_secs: Some(200),
    cache_split: Some(true),
    ..Tuning::INHERIT
};
const EFFORT_LAYER: Tuning = Tuning {
    timeout_secs: Some(300),
    ..Tuning::INHERIT
};

#[test]
fn later_layers_win_and_sources_name_the_winner() {
    let mut sources = Sources::GLOBAL;
    let mut profile = GLOBAL;
    for (tuning, layer) in [
        (PROVIDER_LAYER, Layer::Provider),
        (MODEL_LAYER, Layer::Model),
        (EFFORT_LAYER, Layer::Effort),
    ] {
        profile = profile.overlay(&tuning);
        sources.record(&tuning, layer);
    }
    assert_eq!(profile.timeout_secs, 300);
    assert_eq!(sources.timeout_secs, Layer::Effort);
    assert!(profile.cache_split);
    assert_eq!(sources.cache_split, Layer::Model);
    assert_eq!(profile.outage_after_failures, 5);
    assert_eq!(sources.outage_after_failures, Layer::Provider);
    assert_eq!(profile.max_concurrent, GLOBAL.max_concurrent);
    assert_eq!(sources.max_concurrent, Layer::Global);
    assert_eq!(GLOBAL.overlay(&Tuning::INHERIT), GLOBAL);
}

#[test]
fn resolve_applies_the_catalog_layers_in_order() {
    let model_ref = ModelRef::parse("claude/opus:high").expect("valid reference");
    let expected = GLOBAL
        .overlay(&ProviderId::Claude.defaults())
        .overlay(&model_ref.model.tuning)
        .overlay(
            model_ref
                .model
                .effort_tuning(Effort::High)
                .expect("opus supports high"),
        );
    let (profile, sources) = resolve_with_sources(&model_ref);
    assert_eq!(resolve(&model_ref), expected);
    assert_eq!(profile, expected);
    let mut expected_sources = Sources::GLOBAL;
    expected_sources.record(&ProviderId::Claude.defaults(), Layer::Provider);
    expected_sources.record(&model_ref.model.tuning, Layer::Model);
    expected_sources.record(
        model_ref
            .model
            .effort_tuning(Effort::High)
            .expect("opus supports high"),
        Layer::Effort,
    );
    assert_eq!(sources, expected_sources);
}

#[test]
fn profile_hash_follows_prompt_text() {
    let base = GLOBAL;
    let edited_prompt = PromptRef {
        name: SYSTEM.name,
        text: "edited system prompt",
    };
    let edited = Profile {
        system: edited_prompt,
        ..base
    };
    assert_eq!(base.sha256(), GLOBAL.sha256());
    assert_ne!(base.sha256(), edited.sha256());
    assert_eq!(base.sha256().len(), 64);
}

fn step(model: &str, min_bytes: Option<u64>, max_bytes: Option<u64>) -> StepSpec {
    StepSpec {
        model: model.to_string(),
        tries: 2,
        min_bytes,
        max_bytes,
        min_difficulty: None,
        max_difficulty: None,
        samples: Vec::new(),
    }
}

fn pipeline(steps: Vec<StepSpec>) -> PipelineConfig {
    PipelineConfig {
        default_ladder: Some("test".to_string()),
        ladders: BTreeMap::from([(
            "test".to_string(),
            LadderSpec {
                pattern: PatternStageSpec {
                    enabled: true,
                    clones: true,
                },
                header: HeaderStageSpec {
                    model: "claude/opus".to_string(),
                    tries: 3,
                },
                steps,
                agent: AgentStageSpec {
                    model: "claude/opus:high".to_string(),
                    budget: 60,
                    park_on_exhaust: true,
                },
                checks: ChecksSpec {
                    auto_repair: true,
                    shadow_tu: true,
                    synth_header: true,
                    nmrewrite: false,
                },
                staged_waves: false,
                context: ContextSpec::default(),
            },
        )]),
    }
}

#[test]
fn steps_for_size_honours_min_and_max_bytes() {
    let ladder = ladder(
        &pipeline(vec![
            step("claude/sonnet:low", None, Some(200)),
            step("claude/sonnet:medium", None, Some(401)),
            step("claude/sonnet:high", Some(401), None),
            step("claude/opus", None, None),
        ]),
        None,
    )
    .expect("valid ladder");
    let picked = |size| {
        ladder
            .steps_for_size(size)
            .into_iter()
            .map(|step| (step.stored_label.clone(), step.model.to_string()))
            .collect::<Vec<_>>()
    };
    let pair = |label: &str, model: &str| (label.to_string(), model.to_string());
    assert_eq!(
        picked(199),
        vec![
            pair("L1", "claude/sonnet:low"),
            pair("L2", "claude/sonnet:medium"),
            pair("L2h", "claude/opus"),
        ]
    );
    assert_eq!(
        picked(200),
        vec![
            pair("L2", "claude/sonnet:medium"),
            pair("L2h", "claude/opus")
        ]
    );
    assert_eq!(
        picked(401),
        vec![pair("L2", "claude/sonnet:high"), pair("L2h", "claude/opus")]
    );
}

#[test]
fn ladder_rejects_unknown_models_and_ladders() {
    let error = ladder(
        &pipeline(vec![step("claude/sonnet:ultra", None, None)]),
        None,
    )
    .expect_err("unknown effort");
    assert!(matches!(error, CatalogError::InLadder { .. }));
    let error = ladder(
        &pipeline(vec![step("claude/opus", None, None)]),
        Some("nope"),
    )
    .expect_err("unknown ladder");
    assert!(matches!(error, CatalogError::UnknownLadder { .. }));
    let error = ladder(&pipeline(vec![step("claude/opus", Some(9), Some(9))]), None)
        .expect_err("empty size range");
    assert!(matches!(error, CatalogError::BadLadder { .. }));
}

#[test]
fn default_ladders_resolve_against_the_catalog() {
    let pipeline = default_pipeline();
    let all = ladders(&pipeline).expect("every ladder resolves");
    assert!(!all.is_empty());
    let claude = ladder(&pipeline, Some("claude")).expect("claude resolves");
    assert!(
        claude.steps.iter().all(|s| !matches!(
            s.model.to_string().as_str(),
            "claude/opus:xhigh" | "claude/fable:high"
        )),
        "low-converting claude steps should stay pruned"
    );
    for name in ["gemini-api", "muse", "muse-api"] {
        let resolved = ladder(&pipeline, Some(name)).expect("ladder resolves");
        assert!(
            resolved.steps.iter().all(|s| s.tries <= 3),
            "{name} tries should be capped at 3"
        );
    }
    for name in ["agy", "agy-fast", "agy-low"] {
        let resolved = ladder(&pipeline, Some(name)).expect("agy ladder resolves");
        assert!(
            resolved.staged_waves,
            "{name} should run staged waves to avoid HOL blocking"
        );
        assert!(
            resolved
                .steps
                .iter()
                .all(|s| s.model.model.name == "gemini-4-hydrogen"),
            "{name} should run on Gemini 4 Hydrogen"
        );
    }
    let agy_low = ladder(&pipeline, Some("agy-low")).expect("agy-low resolves");
    assert_eq!(agy_low.steps.len(), 1);
    assert_eq!(
        agy_low.steps[0].model.to_string(),
        "agy/gemini-4-hydrogen:low"
    );
    assert_eq!(agy_low.steps[0].tries, 2);
    assert_eq!(agy_low.steps[0].max_bytes, Some(1024));
}

#[test]
fn backend_model_places_the_effort_the_way_each_provider_expects() {
    for provider in ProviderId::ALL {
        for model in provider.models() {
            let bare = ModelRef {
                provider,
                model,
                effort: None,
            };
            assert_eq!(bare.backend_model(), model.backend_id);
            for (effort, _) in model.efforts {
                let with_effort = ModelRef {
                    effort: Some(*effort),
                    ..bare
                };
                let separator = if provider == ProviderId::Agy {
                    '-'
                } else {
                    ':'
                };
                assert_eq!(
                    with_effort.backend_model(),
                    format!("{}{separator}{effort}", model.backend_id)
                );
                assert_eq!(
                    backend_quota_group(provider, &with_effort.backend_model()),
                    with_effort.quota_group()
                );
            }
        }
    }
}

#[test]
fn selection_resolves_a_named_ladder_or_a_single_model() {
    let pipeline = pipeline(vec![
        step("claude/sonnet:low", None, Some(256)),
        step("claude/opus", None, None),
    ]);
    let named = LadderSelection::default()
        .resolve(&pipeline)
        .expect("default ladder");
    assert_eq!(named.name, "test");
    assert_eq!(named.steps.len(), 2);

    let single = LadderSelection {
        model: Some("claude/fable:high".to_string()),
        tries: Some(5),
        ..LadderSelection::default()
    }
    .resolve(&pipeline)
    .expect("single model");
    let model = ModelRef::parse("claude/fable:high").expect("valid reference");
    assert_eq!(single.steps.len(), 1);
    assert_eq!(single.steps[0].model, model);
    assert_eq!(single.steps[0].tries, 5);
    assert!(single.steps[0].applies_to(u64::MAX - 1));
    assert_eq!((single.header.model, single.agent.model), (model, model));
    assert_eq!(single.header.tries, named.header.tries);
    assert_eq!(single.agent.budget, named.agent.budget);

    let default_tries = LadderSelection {
        model: Some("claude/opus".to_string()),
        ..LadderSelection::default()
    }
    .resolve(&pipeline)
    .expect("single model");
    assert_eq!(default_tries.steps[0].tries, SINGLE_MODEL_TRIES);

    for bad in [
        LadderSelection {
            ladder: Some("test".to_string()),
            model: Some("claude/opus".to_string()),
            tries: None,
        },
        LadderSelection {
            ladder: None,
            model: None,
            tries: Some(2),
        },
        LadderSelection {
            ladder: None,
            model: Some("claude/opus".to_string()),
            tries: Some(0),
        },
        LadderSelection {
            ladder: None,
            model: Some("claude/opus:ultra".to_string()),
            tries: None,
        },
    ] {
        assert!(
            bad.resolve(&pipeline).is_err(),
            "{bad:?} should be rejected"
        );
    }
}

#[test]
fn steps_for_target_routes_by_static_difficulty_and_rejects_inverted_bounds() {
    let mut easy = step("claude/sonnet:low", None, None);
    easy.max_difficulty = Some(30.0);
    let mut hard = step("claude/opus:high", None, None);
    hard.min_difficulty = Some(30.0);
    let resolved = ladder(&pipeline(vec![easy, hard]), None).expect("valid difficulty ladder");

    let low_pick: Vec<String> = resolved
        .steps_for_target(128, Some(12.0))
        .into_iter()
        .map(|s| s.model.to_string())
        .collect();
    assert_eq!(low_pick, vec!["claude/sonnet:low"]);

    let high_pick: Vec<String> = resolved
        .steps_for_target(128, Some(45.0))
        .into_iter()
        .map(|s| s.model.to_string())
        .collect();
    assert_eq!(high_pick, vec!["claude/opus:high"]);

    let mut inverted = step("claude/opus", None, None);
    inverted.min_difficulty = Some(50.0);
    inverted.max_difficulty = Some(50.0);
    assert!(matches!(
        ladder(&pipeline(vec![inverted]), None),
        Err(CatalogError::BadLadder { .. })
    ));
}

#[test]
fn context_spec_defaults_unchanged_and_t3_large_fn_round_trips() {
    // Legacy JSON without Tier 3.1 toggles deserializes identically to `ContextSpec::default()`.
    let legacy_json =
        r#"{"pseudoc_source":"kuna","kuna_obj_diff":true,"examples":true,"arity_census":true}"#;
    let parsed: ContextSpec = serde_json::from_str(legacy_json).expect("legacy ContextSpec");
    assert_eq!(parsed, ContextSpec::default());
    assert!(!parsed.skeleton_split);
    assert!(!parsed.loop_collapse);
    assert!(!parsed.eh_skeleton);
    assert!(!parsed.inlined_helpers);
    assert!(!parsed.checkpoint_feedback);

    let t3 = ContextSpec::t3_large_fn();
    assert!(t3.skeleton_split && t3.loop_collapse && t3.eh_skeleton);
    assert!(t3.inlined_helpers && t3.checkpoint_feedback);
    let encoded = serde_json::to_string(&t3).expect("serialize t3_large_fn");
    let decoded: ContextSpec = serde_json::from_str(&encoded).expect("deserialize t3_large_fn");
    assert_eq!(decoded, t3);
}
