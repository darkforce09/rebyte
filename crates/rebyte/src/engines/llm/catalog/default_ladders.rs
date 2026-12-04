//! Compiled default ladders, used when `.rebyte/config/pipeline.json` is missing
//! and written by `rebyte setup` and `rebyte llm ladder reset` as the starting local file.

use std::collections::BTreeMap;

use rebyte_core::config::{
    AgentStageSpec, ChecksSpec, ContextSpec, HeaderStageSpec, LadderSpec, PatternStageSpec,
    PipelineConfig, StepSpec,
};

/// Ladder a job uses when none is named.
const DEFAULT_LADDER: &str = "claude";

/// Agent tool calls before the agent stage gives up.
const AGENT_BUDGET: u64 = 60;

/// Tries of the class-header stage.
const HEADER_TRIES: u64 = 3;

fn step(model: &str, tries: u64, min_bytes: Option<u64>, max_bytes: Option<u64>) -> StepSpec {
    StepSpec {
        model: model.to_string(),
        tries,
        min_bytes,
        max_bytes,
        min_difficulty: None,
        max_difficulty: None,
        samples: Vec::new(),
    }
}

/// A step for functions below `max_bytes`.
fn below(model: &str, tries: u64, max_bytes: u64) -> StepSpec {
    step(model, tries, None, Some(max_bytes))
}

/// A step for functions of every size.
fn any(model: &str, tries: u64) -> StepSpec {
    step(model, tries, None, None)
}

/// Ladder with the shared stage switches: pattern stage with clones, every candidate check,
/// no staged waves, and an agent that parks the function when its budget runs out.
fn ladder(header: &str, steps: Vec<StepSpec>, agent: &str) -> LadderSpec {
    LadderSpec {
        pattern: PatternStageSpec {
            enabled: true,
            clones: true,
        },
        header: HeaderStageSpec {
            model: header.to_string(),
            tries: HEADER_TRIES,
        },
        steps,
        agent: AgentStageSpec {
            model: agent.to_string(),
            budget: AGENT_BUDGET,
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
    }
}

/// The compiled default ladders and default ladder name.
pub fn default_pipeline() -> PipelineConfig {
    let ladders = [
        (
            "agy",
            LadderSpec {
                staged_waves: true,
                ..ladder(
                    "agy/gemini-4-hydrogen:medium",
                    vec![
                        below("agy/gemini-4-hydrogen:low", 2, 256),
                        any("agy/gemini-4-hydrogen:medium", 2),
                        any("agy/gemini-4-hydrogen:high", 2),
                        any("agy/gemini-4-hydrogen:xhigh", 2),
                    ],
                    "agy/gemini-4-hydrogen:high",
                )
            },
        ),
        (
            "agy-claude",
            ladder(
                "agy/claude-opus-5-5:high",
                vec![
                    below("agy/claude-sonnet-5-5:low", 3, 256),
                    any("agy/claude-sonnet-5-5:medium", 3),
                    any("agy/claude-opus-5-5:medium", 3),
                    any("agy/claude-opus-5-5:high", 3),
                ],
                "agy/claude-opus-5-5:high",
            ),
        ),
        (
            "agy-fast",
            LadderSpec {
                staged_waves: true,
                ..ladder(
                    "agy/gemini-4-hydrogen:high",
                    vec![
                        below("agy/gemini-4-hydrogen:low", 2, 1024),
                        any("agy/gemini-4-hydrogen:medium", 2),
                        any("agy/gemini-4-hydrogen:high", 2),
                    ],
                    "agy/gemini-4-hydrogen:high",
                )
            },
        ),
        (
            "agy-low",
            LadderSpec {
                staged_waves: true,
                ..ladder(
                    "agy/gemini-4-hydrogen:medium",
                    vec![below("agy/gemini-4-hydrogen:low", 2, 1024)],
                    "agy/gemini-4-hydrogen:high",
                )
            },
        ),
        (
            "agy-turbo",
            ladder(
                "agy/gemini-4-hydrogen:high",
                vec![
                    below("agy/gemini-4-neon:low", 2, 1024),
                    below("agy/gemini-4-carbon:low", 2, 2048),
                    any("agy/gemini-4-hydrogen:low", 2),
                    any("agy/gemini-4-carbon:medium", 2),
                    any("agy/gemini-4-hydrogen:high", 2),
                ],
                "agy/gemini-4-hydrogen:high",
            ),
        ),
        (
            "claude",
            ladder(
                "claude/opus",
                vec![
                    below("claude/sonnet:low", 2, 256),
                    any("claude/sonnet:medium", 2),
                    any("claude/opus:medium", 2),
                    any("claude/opus:high", 2),
                ],
                "claude/opus:high",
            ),
        ),
        (
            "claude-fast",
            ladder(
                "claude/opus:medium",
                vec![
                    below("claude/sonnet:low", 2, 256),
                    any("claude/sonnet:medium", 2),
                    any("claude/opus:medium", 2),
                ],
                "claude/opus:medium",
            ),
        ),
        (
            "claude-turbo",
            ladder(
                "claude/opus:medium",
                vec![
                    below("claude/sonnet:low", 2, 1024),
                    any("claude/sonnet:medium", 2),
                    any("claude/opus:medium", 2),
                ],
                "claude/opus:medium",
            ),
        ),
        (
            "gemini-api",
            ladder(
                "gemini-api/tier-l2",
                vec![
                    below("gemini-api/tier-l1", 3, 256),
                    any("gemini-api/tier-l2", 3),
                ],
                "gemini-api/tier-l2",
            ),
        ),
        (
            "muse",
            ladder(
                "muse/spark-1.3:medium",
                vec![
                    below("muse/spark-1.3:low", 3, 256),
                    below("muse/spark-1.3:medium", 3, 401),
                    step("muse/spark-1.3:high", 3, Some(401), None),
                ],
                "muse/spark-1.3:high",
            ),
        ),
        (
            "muse-api",
            ladder(
                "muse-api/spark-1.3:medium",
                vec![
                    below("muse-api/spark-1.3:low", 3, 256),
                    below("muse-api/spark-1.3:medium", 3, 401),
                    step("muse-api/spark-1.3:high", 3, Some(401), None),
                ],
                "muse-api/spark-1.3:high",
            ),
        ),
    ];
    PipelineConfig {
        default_ladder: Some(DEFAULT_LADDER.to_string()),
        ladders: ladders
            .into_iter()
            .map(|(name, spec)| (name.to_string(), spec))
            .collect::<BTreeMap<_, _>>(),
    }
}
