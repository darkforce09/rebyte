//! Machine-local model ladders (`.rebyte/config/pipeline.json`): the serde data
//! model, and its loader and saver. Each contributor runs their own ladders; when the file is
//! missing the `rebyte` crate uses its compiled default ladders.
//!
//! Model names stay plain `provider/model[:effort]` strings here; the `rebyte` crate checks
//! them against its compiled model catalog.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::resources::workspace::config_dir_for;

/// Filename of the machine-local ladders inside `.rebyte/config/`.
pub const PIPELINE_CONFIG_FILE: &str = "pipeline.json";

/// Returns `<main>/.rebyte/config/pipeline.json` for `repo_root`.
pub fn pipeline_config_path_for(repo_root: &Path) -> PathBuf {
    config_dir_for(repo_root).join(PIPELINE_CONFIG_FILE)
}

/// Loads the machine-local ladders of `repo_root`; `None` when the file does not exist.
pub fn load_pipeline(repo_root: &Path) -> Result<Option<PipelineConfig>, Error> {
    let path = pipeline_config_path_for(repo_root);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(Error::FileIo { path, source }),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| Error::Message(format!("reading {}: {error}", path.display())))
}

/// Writes the machine-local ladders of `repo_root` as pretty JSON.
pub fn save_pipeline(repo_root: &Path, pipeline: &PipelineConfig) -> Result<PathBuf, Error> {
    let path = pipeline_config_path_for(repo_root);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| Error::FileIo {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let mut text = serde_json::to_string_pretty(pipeline)
        .map_err(|error| Error::Message(format!("serializing {}: {error}", path.display())))?;
    text.push('\n');
    std::fs::write(&path, text).map_err(|source| Error::FileIo {
        path: path.clone(),
        source,
    })?;
    Ok(path)
}

/// Named ladders and the one a job uses when none is named.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipelineConfig {
    #[serde(default)]
    pub default_ladder: Option<String>,
    #[serde(default)]
    pub ladders: BTreeMap<String, LadderSpec>,
}

/// Stages a function climbs through: pattern stage, class header, model steps, agent, checks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LadderSpec {
    pub pattern: PatternStageSpec,
    pub header: HeaderStageSpec,
    pub steps: Vec<StepSpec>,
    pub agent: AgentStageSpec,
    pub checks: ChecksSpec,
    /// Run the first step across every unit before the later steps (a clone pass between).
    pub staged_waves: bool,
    /// Context provider toggles rendered below `# Task` (default: Kuna primary + `.obj` diff + examples + arity census).
    #[serde(default)]
    pub context: ContextSpec,
}

fn default_pseudoc_source() -> String {
    "kuna".to_string()
}

fn default_true() -> bool {
    true
}

/// Pluggable prompt context provider selection carried on a [`LadderSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContextSpec {
    /// Decompiler pseudo-C source below `# Task`: `"kuna"`, `"ghidra"`, or `"both"`.
    #[serde(default = "default_pseudoc_source")]
    pub pseudoc_source: String,
    /// Include Kuna COFF `.obj` structural diff on `differs`/`not-covered` retries.
    #[serde(default = "default_true")]
    pub kuna_obj_diff: bool,
    /// Include similar verified examples (semantic/n-gram retrieval).
    #[serde(default = "default_true")]
    pub examples: bool,
    /// Include call-site register-write arity census notes for unverified callees.
    #[serde(default = "default_true")]
    pub arity_census: bool,
    /// Opt-in: include mined MSVC 14.43 compiler insights from `cache.compiler_insights` below `# Task`.
    #[serde(default)]
    pub compiler_insights: bool,
    /// Opt-in warm multi-turn `HOLE_0x...` skeleton-first splitting for functions `>= 2,000 B`.
    #[serde(default)]
    pub skeleton_split: bool,
    /// Collapse `>= 4` consecutive unrolled instruction/pseudo-C loop blocks on large functions.
    #[serde(default)]
    pub loop_collapse: bool,
    /// Inject PE64 `.pdata`/`.xdata` MSVC C++ EH `FuncInfo` RAII/try-catch skeletons below `# Task`.
    #[serde(default)]
    pub eh_skeleton: bool,
    /// Surface `analysis.db::inlined_runs` primitive hints and `>= 12`-insn repeated-block cues.
    #[serde(default)]
    pub inlined_helpers: bool,
    /// Include trace-only FastVM region checkpoint alignment & hang-loop localization on retries.
    #[serde(default)]
    pub checkpoint_feedback: bool,
    /// Opt-in: on near-miss `differs` retries (no call or target differences), trace the MSVC back
    /// end while compiling the attempt and add the register, spill, frame and float-fold decisions
    /// behind each difference (`rebyte c2 why`, needs `rebyte c2 setup`).
    #[serde(default)]
    pub c2_hints: bool,
}

impl Default for ContextSpec {
    fn default() -> Self {
        Self {
            pseudoc_source: default_pseudoc_source(),
            kuna_obj_diff: true,
            examples: true,
            arity_census: true,
            compiler_insights: false,
            skeleton_split: false,
            loop_collapse: false,
            eh_skeleton: false,
            inlined_helpers: false,
            checkpoint_feedback: false,
            c2_hints: false,
        }
    }
}

impl ContextSpec {
    /// Named Tier 3.1 large-function (`1 KB–40 KB`) context profile enabling region skeleton
    /// splitting, unrolled-loop collapse, MSVC EH `FuncInfo` skeletons, `inlined_runs` helper
    /// hints, and FastVM region checkpoint feedback on top of the Kuna baseline.
    pub fn t3_large_fn() -> Self {
        Self {
            skeleton_split: true,
            loop_collapse: true,
            eh_skeleton: true,
            inlined_helpers: true,
            checkpoint_feedback: true,
            ..Self::default()
        }
    }
}

/// Deterministic pattern stage that runs before any model call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatternStageSpec {
    pub enabled: bool,
    pub clones: bool,
}

/// Model and tries of the class-header writing stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeaderStageSpec {
    pub model: String,
    pub tries: u64,
}

/// One model step: applies to functions of `min_bytes <= size < max_bytes` and optional
/// static difficulty score bounds `min_difficulty <= difficulty < max_difficulty`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepSpec {
    pub model: String,
    pub tries: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_bytes: Option<u64>,
    /// Minimum static difficulty score from `analysis.db` (`function_metrics.difficulty`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_difficulty: Option<f64>,
    /// Exclusive upper bound on static difficulty score from `analysis.db`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_difficulty: Option<f64>,
    /// Models of the parallel first-try samples (best-of-N, one sample per entry, at most four);
    /// empty means one sample on the step's own model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<String>,
}

/// Tool-using agent session that takes over when every step failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentStageSpec {
    pub model: String,
    pub budget: u64,
    pub park_on_exhaust: bool,
}

/// Candidate checks that run around every model reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChecksSpec {
    pub auto_repair: bool,
    pub shadow_tu: bool,
    pub synth_header: bool,
    /// Opt-in diff-aimed near-miss micro-rewriter (`<= 12` variants, `byte_compare`-only)
    /// attempting to promote `equivalent` candidates (`1..=10` diff insns) to `identical`.
    #[serde(default)]
    pub nmrewrite: bool,
}
