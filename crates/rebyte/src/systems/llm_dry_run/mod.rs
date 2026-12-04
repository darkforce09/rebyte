//! Builds the exact first-turn prompt and request a model call would send for one function,
//! the resolved escalation ladder, and the compiled model catalog, without calling a model or
//! writing machine state; and `ping`, one tiny real call that proves a model is wired.

mod catalog_view;
mod ping;

use serde_json::{Value, json};

use crate::engines::llm::catalog::{self, Ladder};
use crate::engines::llm::example_retrieval as embeddings;
use crate::engines::llm::header_synthesis::{build_header_page, header_may_need_model};
use crate::engines::llm::providers::{self as callers, CallRequest, PromptMode};
use crate::systems::agent_session::{self, AgentPageInputs};
use crate::systems::model_loop::first_try_function_page_with_context;
use rebyte_core::{db_access as store, units as recipe, workspace as paths};

pub use crate::engines::llm::catalog::LadderSelection;
pub use catalog_view::{catalog_list, catalog_show, ladder_view, reset_ladders, set_ladders};
pub use ping::{PingReport, ping};

/// Model-calling stage whose first turn is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DryRunStage {
    /// First try of the first escalation step that applies to the function.
    Step,
    /// First header-writing try of the function's class unit.
    Header,
    /// First turn of the tool-using agent session.
    Agent,
}

impl DryRunStage {
    /// CLI and file label of the stage.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Step => "step",
            Self::Header => "header",
            Self::Agent => "agent",
        }
    }
}

/// System text, first-turn user text and request JSON of one dry-run call.
#[derive(Debug, Clone)]
pub struct PromptDump {
    pub system: String,
    pub prompt: String,
    pub request: Value,
}

/// Result of a dry run: the call, or why the stage does not apply to the function.
#[derive(Debug, Clone)]
pub enum DryRunOutcome {
    Built(Box<PromptDump>),
    NotApplicable(String),
}

/// Builds the first-turn call `ladder` would make at `stage` for the function at `address`.
pub fn prompt_dump(
    address: u64,
    ladder: &Ladder,
    stage: DryRunStage,
) -> Result<DryRunOutcome, crate::Error> {
    embeddings::set_corpus_read_only();
    let root = paths::root()?;
    let (db, worktree) = store::open_ro_fresh(&root)?;
    let Some((area, stem, row)) = db.units().find_function(&worktree, address)? else {
        return Err(crate::Error::Service(format!(
            "no function at {address:#x} in worktree `{worktree}`"
        )));
    };
    drop(db);
    let unit = recipe::load_unit(&area, &stem)?;
    let size = row.bytes;
    let mut notes = Vec::new();

    let (model, stage_label, page, mode) = match stage {
        DryRunStage::Step => {
            let first = *ladder.steps_for_size(size).first().ok_or_else(|| {
                crate::Error::Service(format!(
                    "no step of ladder `{}` applies to {size} B",
                    ladder.name
                ))
            })?;
            let model = first.model;
            let (header, source) = unit_texts(&unit, &root, &mut notes)?;
            let page = first_try_function_page_with_context(
                &unit,
                address,
                size,
                &catalog::resolve(&model),
                &header,
                &source,
                &ladder.context,
            )?;
            if !first.samples.is_empty() {
                notes.push(format!(
                    "best-of-N is on ({}): a real first try sends this prompt several times in parallel",
                    first.samples.len()
                ));
            }
            (
                model,
                first.stored_label.clone(),
                page,
                PromptMode::CodeBlocksOnly,
            )
        }
        DryRunStage::Header => {
            if !header_may_need_model(&unit) {
                return Ok(DryRunOutcome::NotApplicable(format!(
                    "unit `{}` is free or its name is no C++ identifier, so a real run always writes the bare header",
                    unit.name
                )));
            }
            if unit.header_path(&root).exists() {
                notes.push(
                    "the header file exists, so a real run makes no header call; a real run sends this only when the header is missing and deterministic synthesis fails".to_string(),
                );
            }
            let model = ladder.header.model;
            let page = build_header_page(&unit, &catalog::resolve(&model))?;
            (
                model,
                rebyte_core::CallStage::HEADER.to_string(),
                page,
                PromptMode::CodeBlocksOnly,
            )
        }
        DryRunStage::Agent => {
            let model = ladder.agent.model;
            let (header, source) = unit_texts(&unit, &root, &mut notes)?;
            let core = rebyte_core::CoreContext::discover()?;
            let image = crate::engines::ghidra_data::orig_image()?;
            let stuck_note_path = paths::unit_trials_in(&paths::trials()?, &unit.area, &unit.stem)
                .join(format!("{address:x}"))
                .join("l3")
                .join("stuck_note.md");
            let stuck_note = std::fs::read_to_string(&stuck_note_path).ok();
            let page = agent_session::render_agent_page(
                &AgentPageInputs {
                    unit: &unit,
                    address,
                    size,
                    prior_context: "",
                    budget: ladder.agent.budget,
                    profile: &catalog::resolve(&model),
                    core: &core,
                    image: &image,
                    raw_header: &header,
                    raw_source: &source,
                },
                stuck_note.as_deref(),
            )?;
            notes.push(format!(
                "built for `rebyte agent` (budget {}, no prior context); an agent escalated from `rebyte run --agent` also gets the last step's draft and checker feedback",
                ladder.agent.budget
            ));
            (
                model,
                rebyte_core::CallStage::AGENT.to_string(),
                page,
                PromptMode::AgentToolLoop,
            )
        }
    };

    let backend_model = model.backend_model();
    let prepared = callers::prepare(&CallRequest::new(model, mode, &page, None))
        .map_err(|error| crate::Error::Service(error.to_string()))?;
    notes.extend(prepared.notes.iter().cloned());
    let request = json!({
        "ladder": ladder.name,
        "provider": model.provider.as_str(),
        "model": model.to_string(),
        "backend_model": backend_model,
        "stage": stage.as_str(),
        "stored_label": stage_label,
        "mode": match mode {
            PromptMode::CodeBlocksOnly => "code-blocks-only",
            PromptMode::AgentToolLoop => "agent-tool-loop",
        },
        "function": {
            "address": format!("{address:#x}"),
            "bytes": size,
            "unit": format!("{area}/{stem}"),
            "class": unit.name,
        },
        "request": prepared.request(),
        "notes": notes,
    });
    Ok(DryRunOutcome::Built(Box::new(PromptDump {
        system: prepared.system,
        prompt: prepared.prompt,
        request,
    })))
}

/// Reads the unit's header and source as a real run would see them, without creating either:
/// a missing source is the one-line include a real run writes, a missing header the bare header.
fn unit_texts(
    unit: &recipe::UnitFile,
    root: &std::path::Path,
    notes: &mut Vec<String>,
) -> Result<(String, String), crate::Error> {
    let header_name = format!("{}/{}.h", unit.area, unit.stem);
    let source_path = unit.source_path(root);
    let source = if source_path.exists() {
        paths::read_text(&source_path)?
    } else {
        format!("#include \"{header_name}\"\n")
    };
    let header_path = unit.header_path(root);
    let header = if header_path.exists() {
        paths::read_text(&header_path)?
    } else {
        if header_may_need_model(unit) {
            notes.push(
                "the class header does not exist yet: a real run writes it first (synthesis or a header call), so its page shows that header instead of the bare one used here".to_string(),
            );
        }
        format!(
            "// {} and the types its functions use.\n#pragma once\n#include \"engine/engine.h\"\n",
            unit.name
        )
    };
    Ok((header, source))
}

#[cfg(test)]
mod tests;
