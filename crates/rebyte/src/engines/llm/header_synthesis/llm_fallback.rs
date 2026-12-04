//! Model-driven class header preparation when deterministic header synthesis does not produce a compiling header.

use std::collections::BTreeSet;

use super::unit_header::synthesize_header_without_llm;
use crate::engines::ghidra_data::{
    callee_context, class_layout, constructors, engine_header, field_table, identifier,
};
use crate::engines::llm::call_log::{CallRecord, log_call, record};
use crate::engines::llm::catalog::{self, ModelRef, Profile, RetryStyle, prepended};
use crate::engines::llm::model_reply;
use crate::engines::llm::prompts::{self, build_stateless_retry_prompt};
use crate::engines::llm::providers::{
    self as callers, CallErrorKind, CallRequest, CallSink, PromptMode,
};
use crate::engines::llm::stop_rules::{call_failed_reply, call_succeeded, stopped_for};
use crate::engines::llm::work_files::{work_dir, write_text};
use crate::engines::msvc::{self, error_hints::compiler_error_hints};
use crate::runtime::slot_scheduler;
use rebyte_core::number_text::tail;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Model, tries and budget of LLM header preparation.
pub struct HeaderPrepareOptions {
    pub model: ModelRef,
    /// Header-writing tries before falling back to a bare header.
    pub tries: u64,
    pub deadline: Option<f64>,
    pub token_budget: Option<u64>,
    pub calls_offset: u64,
}

/// Renders the header-writing page of `profile` sent on the first header try for `unit`.
pub fn build_header_page(
    unit: &recipe::UnitFile,
    profile: &Profile,
) -> Result<String, crate::Error> {
    let unit_addrs: BTreeSet<u64> = unit.rows.iter().map(|row| row.address).collect();
    let listed: Vec<String> = unit
        .rows
        .iter()
        .map(|row| format!("- {:#x}, {} bytes", row.address, row.bytes))
        .collect();
    let prompt = prompts::render(
        profile.header_page.text,
        &[
            ("cls", &unit.name),
            ("ident", &identifier(&unit.name)),
            ("engine", &engine_header()?),
            ("layout", &class_layout(&unit.name, &unit_addrs)?),
            ("fields", &field_table(unit)?),
            ("functions", &listed.join("\n")),
            ("constructors", &constructors(unit, 260)?),
            ("callees", &callee_context(&unit_addrs, &unit_addrs)?),
        ],
    );
    Ok(prepended(profile.prepend, prompt))
}

/// Whether a model may be asked to write `unit`'s header: only class units with a C++
/// identifier; free units always get the bare header.
pub fn header_may_need_model(unit: &recipe::UnitFile) -> bool {
    !unit.free() && !identifier(&unit.name).is_empty()
}

/// Writes the unit's header before its first function: synthesizes from Ghidra data when possible,
/// otherwise asks a model to write the class fields at their offsets, falling back to a bare header.
pub fn prepare_header(
    unit: &recipe::UnitFile,
    options: &HeaderPrepareOptions,
) -> Result<(), crate::Error> {
    let root = paths::root()?;
    let header_path = unit.header_path(&root);
    if synthesize_header_without_llm(unit)? {
        return Ok(());
    }
    let bare = format!(
        "// {} and the types its functions use.\n#pragma once\n#include \"engine/engine.h\"\n",
        unit.name
    );
    let work = work_dir()?;
    let folder =
        rebyte_core::workspace::unit_trials_in(&work, &unit.area, &unit.stem).join("header");
    std::fs::create_dir_all(&folder).map_err(|source| crate::Error::Io {
        op: "creating",
        path: folder.clone(),
        source,
    })?;
    let profile = catalog::resolve(&options.model);
    let base_prompt = build_header_page(unit, &profile)?;
    write_text(&folder.join("page.md"), &base_prompt)?;
    let mut prompt = base_prompt.clone();
    let mut session: Option<String> = None;
    let backend_model = options.model.backend_model();
    let model = backend_model.as_str();
    let pool = options.model.quota_group();
    for attempt in 1..=options.tries {
        if !stopped_for(
            Some(&pool),
            options.deadline,
            options.token_budget,
            options.calls_offset,
        )?
        .is_empty()
        {
            break;
        }
        let _agent = slot_scheduler::record_agent_activity(
            &unit.area,
            &unit.stem,
            0,
            rebyte_core::CallStage::HEADER,
            attempt as usize,
        );
        let reply_path = folder.join(format!("reply-{attempt:02}.json"));
        let reply = callers::call(
            &CallRequest::new(
                options.model,
                PromptMode::CodeBlocksOnly,
                &prompt,
                session.as_deref(),
            ),
            &CallSink { out: &reply_path },
        );
        drop(_agent);
        let log = log_call(
            &unit.name,
            0,
            0,
            rebyte_core::CallStage::HEADER,
            attempt,
            model,
            &reply,
        );
        if reply.error_kind == CallErrorKind::MaxOutputTokens {
            session = None;
            prompt = base_prompt.clone();
            record(&CallRecord {
                outcome: "truncated".to_string(),
                ..log
            })?;
            rebyte_core::job_context::emit_stdout(format!(
                "  {} header try {attempt}: truncated at max output tokens (not counting as outage)",
                unit.name
            ));
            continue;
        }
        if reply.is_error || reply.result.is_empty() {
            let _ = call_failed_reply(&options.model, &reply)?;
            record(&CallRecord {
                outcome: "call-error".to_string(),
                ..log
            })?;
            continue;
        }
        call_succeeded(&options.model);
        if reply.session.is_some() {
            session = reply.session.clone();
        }
        let (header, _) = model_reply::blocks_of(&reply.result);
        let header_body = header.unwrap_or_default().trim().to_string();
        let has_header = !header_body.is_empty();
        let (built, output, trial_header) = if has_header {
            let trial = folder.join(format!("try{attempt:02}"));
            let trial_header = trial
                .join("include")
                .join(&unit.area)
                .join(format!("{}.h", unit.stem));
            write_text(&trial_header, &(header_body.clone() + "\n"))?;
            let probe = trial.join(format!("{}_header.cpp", unit.stem));
            write_text(
                &probe,
                &format!("#include \"{}/{}.h\"\n", unit.area, unit.stem),
            )?;
            let root_include = paths::engine_include_dir(&root);
            let (obj, output) = msvc::compile_unit(
                &probe,
                &[trial.join("include"), root_include],
                msvc::toolset::FLAGS,
                Some(&format!("{}__header_t{attempt}", unit.stem)),
            )?;
            let ok = obj.is_some();
            if let Some(obj_path) = obj {
                msvc::cleanup_scratch_obj(&obj_path);
            }
            (ok, output, Some(trial_header))
        } else {
            (false, String::new(), None)
        };
        let outcome = if built { "header-ok" } else { "no-build" };
        record(&CallRecord {
            outcome: outcome.to_string(),
            ..log.clone()
        })?;
        rebyte_core::job_context::emit_stdout(format!(
            "  {}: header try {attempt}: {outcome}  out {} tokens",
            unit.name,
            log.output_tokens.unwrap_or(0)
        ));
        if built && let Some(trial_header) = trial_header {
            std::fs::copy(&trial_header, &header_path).map_err(|source| crate::Error::Io {
                op: "copying",
                path: header_path.clone(),
                source,
            })?;
            return Ok(());
        }
        let errors: Vec<&str> = output
            .lines()
            .filter(|line| line.contains("error"))
            .collect();
        let joined = errors
            .iter()
            .take(30)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        let detail = if !joined.is_empty() {
            joined
        } else if !output.is_empty() {
            tail(&output, 2000).to_string()
        } else {
            "no `// HEADER` block in the reply".to_string()
        };
        let hints = compiler_error_hints(&detail);
        let feedback = format!("The header does not build:\n\n```\n{detail}\n```{hints}");
        prompt = match profile.header_retry {
            RetryStyle::StatelessFull => build_stateless_retry_prompt(
                &profile.clips,
                &base_prompt,
                attempt,
                &header_body,
                &feedback,
                &[],
            ),
            RetryStyle::SessionFeedback => feedback,
        };
    }
    write_text(&header_path, &bare)
}
