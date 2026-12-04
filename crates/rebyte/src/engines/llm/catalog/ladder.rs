//! Typed ladders built from the machine-local `.rebyte/config/pipeline.json` (the
//! compiled default ladders when it is missing), every model checked against the catalog, and
//! the ladder selection a job carries.

use rebyte_core::CallStage;
use rebyte_core::config::{
    AgentStageSpec, ChecksSpec, ContextSpec, LadderSpec, PatternStageSpec, PipelineConfig,
};
use serde::{Deserialize, Serialize};

use super::default_ladders::default_pipeline;
use super::error::CatalogError;
use super::model::ModelRef;

/// Tries of the one step of a single-model ladder when none are given.
pub const SINGLE_MODEL_TRIES: u64 = 3;

/// Most parallel first-try samples of one step.
pub const MAX_SAMPLES: usize = 4;

/// One model step of a ladder.
#[derive(Debug, Clone, PartialEq)]
pub struct LadderStep {
    /// Stored `calls.level` label of the step.
    pub stored_label: String,
    pub model: ModelRef,
    pub tries: u64,
    /// Smallest function size (bytes) the step applies to.
    pub min_bytes: Option<u64>,
    /// Exclusive upper bound on function size (bytes).
    pub max_bytes: Option<u64>,
    /// Minimum static difficulty score from `analysis.db` (`function_metrics.difficulty`).
    pub min_difficulty: Option<f64>,
    /// Exclusive upper bound on static difficulty score from `analysis.db`.
    pub max_difficulty: Option<f64>,
    /// Models of the parallel first-try samples (2 to 4); empty means one sample on `model`.
    pub samples: Vec<ModelRef>,
}

impl LadderStep {
    /// Whether the step applies to a function of `size` bytes (ignoring difficulty filters).
    pub fn applies_to(&self, size: u64) -> bool {
        self.applies_to_with_difficulty(size, None)
    }

    /// Whether the step applies to a function of `size` bytes and optional static `difficulty`.
    pub fn applies_to_with_difficulty(&self, size: u64, difficulty: Option<f64>) -> bool {
        let size_ok = self.min_bytes.is_none_or(|min| size >= min)
            && self.max_bytes.is_none_or(|max| size < max);
        let diff_ok = match difficulty {
            Some(d) => {
                self.min_difficulty.is_none_or(|min| d >= min)
                    && self.max_difficulty.is_none_or(|max| d < max)
            }
            None => true,
        };
        size_ok && diff_ok
    }

    /// Whether no function size lies in both steps' ranges.
    fn sizes_disjoint(&self, other: &Self) -> bool {
        let ends_before = |a: &Self, b: &Self| match a.max_bytes {
            Some(max) => max <= b.min_bytes.unwrap_or(0),
            None => false,
        };
        ends_before(self, other) || ends_before(other, self)
    }
}

/// Model and tries of the class-header stage.
#[derive(Debug, Clone, PartialEq)]
pub struct HeaderStage {
    pub model: ModelRef,
    pub tries: u64,
}

/// Tool-using agent stage after the last step.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentStage {
    pub model: ModelRef,
    pub budget: u64,
    pub park_on_exhaust: bool,
}

/// One named ladder with every model resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct Ladder {
    pub name: String,
    pub pattern: PatternStageSpec,
    pub header: HeaderStage,
    pub steps: Vec<LadderStep>,
    pub agent: AgentStage,
    pub checks: ChecksSpec,
    /// Run the first step across every unit before the later steps.
    pub staged_waves: bool,
    /// Pluggable context providers rendered below `# Task`.
    pub context: ContextSpec,
}

/// Gives each step its stored label. Steps are numbered in order, except that a step whose
/// size range shares no size with the previous step's is a size variant of the same rung and
/// keeps its number, so a function only ever sees consecutive rungs.
fn label_steps(steps: &mut [LadderStep]) {
    let mut rung = 0u32;
    for index in 0..steps.len() {
        if index == 0 || !steps[index].sizes_disjoint(&steps[index - 1]) {
            rung += 1;
        }
        steps[index].stored_label = CallStage::ModelStep(rung).as_stored().into_owned();
    }
}

fn model_at(ladder: &str, place: String, text: &str) -> Result<ModelRef, CatalogError> {
    ModelRef::parse(text).map_err(|source| CatalogError::InLadder {
        ladder: ladder.to_string(),
        place,
        source: Box::new(source),
    })
}

impl Ladder {
    /// Builds ladder `name` from its manifest entry, validating every model and count.
    pub fn from_spec(name: &str, spec: &LadderSpec) -> Result<Self, CatalogError> {
        let bad = |problem: String| CatalogError::BadLadder {
            ladder: name.to_string(),
            problem,
        };
        if spec.steps.is_empty() {
            return Err(bad("has no steps".to_string()));
        }
        if spec.header.tries == 0 {
            return Err(bad("header tries must be at least 1".to_string()));
        }
        if spec.agent.budget == 0 {
            return Err(bad("agent budget must be at least 1".to_string()));
        }
        let mut steps = Vec::with_capacity(spec.steps.len());
        for (index, step) in spec.steps.iter().enumerate() {
            let place = format!("step {}", index + 1);
            if step.tries == 0 {
                return Err(bad(format!("{place}: tries must be at least 1")));
            }
            if let (Some(min), Some(max)) = (step.min_bytes, step.max_bytes)
                && min >= max
            {
                return Err(bad(format!(
                    "{place}: min_bytes {min} is not below max_bytes {max}"
                )));
            }
            if let (Some(min), Some(max)) = (step.min_difficulty, step.max_difficulty)
                && min >= max
            {
                return Err(bad(format!(
                    "{place}: min_difficulty {min} is not below max_difficulty {max}"
                )));
            }
            let samples = step
                .samples
                .iter()
                .enumerate()
                .map(|(sample, text)| {
                    model_at(name, format!("{place} sample {}", sample + 1), text)
                })
                .collect::<Result<Vec<_>, _>>()?;
            if samples.len() == 1 || samples.len() > MAX_SAMPLES {
                return Err(bad(format!(
                    "{place}: samples lists 2 to {MAX_SAMPLES} models, not {}",
                    samples.len()
                )));
            }
            steps.push(LadderStep {
                stored_label: String::new(),
                model: model_at(name, place, &step.model)?,
                tries: step.tries,
                min_bytes: step.min_bytes,
                max_bytes: step.max_bytes,
                min_difficulty: step.min_difficulty,
                max_difficulty: step.max_difficulty,
                samples,
            });
        }
        label_steps(&mut steps);
        let AgentStageSpec {
            model: agent_model,
            budget,
            park_on_exhaust,
        } = &spec.agent;
        if !matches!(
            spec.context.pseudoc_source.as_str(),
            "kuna" | "ghidra" | "both"
        ) {
            return Err(bad(format!(
                "context.pseudoc_source `{}` must be one of: kuna, ghidra, both",
                spec.context.pseudoc_source
            )));
        }
        Ok(Self {
            name: name.to_string(),
            pattern: spec.pattern,
            header: HeaderStage {
                model: model_at(name, "header".to_string(), &spec.header.model)?,
                tries: spec.header.tries,
            },
            steps,
            agent: AgentStage {
                model: model_at(name, "agent".to_string(), agent_model)?,
                budget: *budget,
                park_on_exhaust: *park_on_exhaust,
            },
            checks: spec.checks,
            staged_waves: spec.staged_waves,
            context: spec.context.clone(),
        })
    }

    /// One step of `model` for every size, with `model` also writing headers and driving the
    /// agent; stage switches, header tries and agent budget come from `base`.
    pub fn single_model(model: ModelRef, tries: u64, base: &Self) -> Self {
        let mut steps = vec![LadderStep {
            stored_label: String::new(),
            model,
            tries,
            min_bytes: None,
            max_bytes: None,
            min_difficulty: None,
            max_difficulty: None,
            samples: Vec::new(),
        }];
        label_steps(&mut steps);
        Self {
            name: model.to_string(),
            pattern: base.pattern,
            header: HeaderStage {
                model,
                tries: base.header.tries,
            },
            steps,
            agent: AgentStage {
                model,
                ..base.agent
            },
            checks: base.checks,
            staged_waves: base.staged_waves,
            context: base.context.clone(),
        }
    }

    /// The steps that apply to a function of `size` bytes, in ladder order.
    pub fn steps_for_size(&self, size: u64) -> Vec<&LadderStep> {
        self.steps_for_target(size, None)
    }

    /// The steps that apply to a function of `size` bytes and optional static `difficulty`,
    /// in ladder order (falling back to size-only filtering if difficulty bounds exclude every step).
    pub fn steps_for_target(&self, size: u64, difficulty: Option<f64>) -> Vec<&LadderStep> {
        let filtered: Vec<&LadderStep> = self
            .steps
            .iter()
            .filter(|step| step.applies_to_with_difficulty(size, difficulty))
            .collect();
        if !filtered.is_empty() || difficulty.is_none() {
            filtered
        } else {
            self.steps
                .iter()
                .filter(|step| step.applies_to_with_difficulty(size, None))
                .collect()
        }
    }

    /// Model of the first step, which names the provider a run starts on.
    pub fn first_model(&self) -> ModelRef {
        self.steps[0].model
    }
}

/// Every ladder of `pipeline`, sorted by name.
pub fn ladders(pipeline: &PipelineConfig) -> Result<Vec<Ladder>, CatalogError> {
    if let Some(default) = &pipeline.default_ladder
        && !pipeline.ladders.contains_key(default)
    {
        return Err(unknown_ladder(pipeline, default));
    }
    pipeline
        .ladders
        .iter()
        .map(|(name, spec)| Ladder::from_spec(name, spec))
        .collect()
}

/// Ladder `name` of `pipeline`, or its default ladder when `name` is `None`.
pub fn ladder(pipeline: &PipelineConfig, name: Option<&str>) -> Result<Ladder, CatalogError> {
    let name = match name.or(pipeline.default_ladder.as_deref()) {
        Some(name) => name,
        None => return Err(unknown_ladder(pipeline, "(no default_ladder)")),
    };
    let spec = pipeline
        .ladders
        .get(name)
        .ok_or_else(|| unknown_ladder(pipeline, name))?;
    Ladder::from_spec(name, spec)
}

fn unknown_ladder(pipeline: &PipelineConfig, given: &str) -> CatalogError {
    CatalogError::UnknownLadder {
        given: given.to_string(),
        valid: pipeline.ladders.keys().cloned().collect(),
    }
}

/// The ladder a command asked for: a named ladder (the local default when neither field
/// is set), or a single model with optional tries. Parsed by clap, travels in daemon job
/// parameters and is resolved against the catalog when the job starts.
#[derive(clap::Args, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LadderSelection {
    /// Ladder from `.rebyte/config/pipeline.json` (default: its `default_ladder`).
    #[arg(long, value_name = "NAME", conflicts_with = "model")]
    pub ladder: Option<String>,
    /// One model for every step, the header and the agent instead of a ladder.
    #[arg(long, value_name = "PROVIDER/MODEL[:EFFORT]")]
    pub model: Option<String>,
    /// Tries of the single `--model` step (default 3).
    #[arg(long, requires = "model", value_parser = clap::value_parser!(u64).range(1..))]
    pub tries: Option<u64>,
}

impl LadderSelection {
    /// The selected ladder, every model checked against the catalog.
    pub fn resolve(&self, pipeline: &PipelineConfig) -> Result<Ladder, CatalogError> {
        let bad = |problem: &str| CatalogError::BadLadder {
            ladder: self.ladder.clone().unwrap_or_default(),
            problem: problem.to_string(),
        };
        match &self.model {
            Some(model) => {
                if self.ladder.is_some() {
                    return Err(bad("a ladder and a model cannot both be selected"));
                }
                if self.tries == Some(0) {
                    return Err(bad("tries must be at least 1"));
                }
                let model = ModelRef::parse(model)?;
                let base = ladder(pipeline, None)?;
                Ok(Ladder::single_model(
                    model,
                    self.tries.unwrap_or(SINGLE_MODEL_TRIES),
                    &base,
                ))
            }
            None => {
                if self.tries.is_some() {
                    return Err(bad("tries apply only to a single model"));
                }
                ladder(pipeline, self.ladder.as_deref())
            }
        }
    }
}

impl LadderSelection {
    /// The selected ladder from the active checkout's local ladders.
    pub fn resolve_active(&self) -> Result<Ladder, crate::Error> {
        Ok(self.resolve(&active_pipeline()?)?)
    }
}

/// The active checkout's local ladders, or the compiled default ladders when its
/// `.rebyte/config/pipeline.json` does not exist.
pub fn active_pipeline() -> Result<PipelineConfig, crate::Error> {
    let root = rebyte_core::workspace::root()?;
    Ok(rebyte_core::config::load_pipeline(&root)?.unwrap_or_else(default_pipeline))
}
