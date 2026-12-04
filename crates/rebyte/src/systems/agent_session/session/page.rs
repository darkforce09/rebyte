//! Session workspace setup and initial `AGENT_PAGE` rendering for one agent session.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use super::super::AgentOptions;
use super::super::tools::{MAX_INSPECT_TURNS, MAX_PSEUDO_CHARS};
use super::session_state::{SessionState, truncate_listing};
use crate::engines::binary::disasm;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data;
use crate::engines::llm::catalog::{self, Profile};
use crate::engines::llm::{example_retrieval, prompts, work_files};
use rebyte_core::number_text;
use rebyte_core::units as recipe;

/// Initial disassembly lines included in `AGENT_PAGE` (agent uses `disasm` for more).
const INITIAL_LISTING_LINES: usize = 220;

/// Immutable per-function context prepared once before the multi-turn agent loop starts.
pub(super) struct SessionContext {
    pub(super) address: u64,
    pub(super) size: u64,
    pub(super) budget: u64,
    pub(super) max_turns: u64,
    pub(super) l3_dir: PathBuf,
    pub(super) core: rebyte_core::CoreContext,
    pub(super) image: Arc<OrigImage>,
    pub(super) base_page: String,
    pub(super) stop_pool: String,
}

/// Prepares the agent work folder, ensures the unit `.cpp` exists, renders and writes
/// `l3/page-L3.md`, and returns the immutable [`SessionContext`] and initial [`SessionState`].
pub(super) fn prepare_session_context(
    unit: &recipe::UnitFile,
    address: u64,
    size: u64,
    prior_context: &str,
    options: &AgentOptions,
) -> Result<(SessionContext, SessionState), crate::Error> {
    let budget = options.budget.max(1);
    let max_turns = budget.saturating_add(MAX_INSPECT_TURNS);

    let work = work_files::work_dir()?;
    let folder = rebyte_core::workspace::unit_trials_in(&work, &unit.area, &unit.stem)
        .join(format!("{address:x}"));
    let l3_dir = folder.join("l3");
    std::fs::create_dir_all(&l3_dir).map_err(|source| crate::Error::Io {
        op: "creating",
        path: l3_dir.clone(),
        source,
    })?;

    let core = rebyte_core::CoreContext::discover()?;
    let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let header_name = format!("{}/{}.h", unit.area, unit.stem);
    let source_path = unit.source_path(core.root());
    if !source_path.exists() {
        work_files::write_text(&source_path, &format!("#include \"{header_name}\"\n"))?;
    }

    let image = ghidra_data::orig_image()?;
    let raw_source = work_files::read_text(&source_path)?;
    let raw_header = work_files::read_text(&unit.header_path(core.root()))?;
    let stuck_note = std::fs::read_to_string(l3_dir.join("stuck_note.md")).ok();
    let profile = catalog::resolve(&options.model);
    let base_page = render_agent_page(
        &AgentPageInputs {
            unit,
            address,
            size,
            prior_context,
            budget,
            profile: &profile,
            core: &core,
            image: &image,
            raw_header: &raw_header,
            raw_source: &raw_source,
        },
        stuck_note.as_deref(),
    )?;
    work_files::write_text(&l3_dir.join("page-L3.md"), &base_page)?;

    let stop_pool = options.model.quota_group();
    let ctx = SessionContext {
        address,
        size,
        budget,
        max_turns,
        l3_dir,
        core,
        image,
        base_page,
        stop_pool,
    };
    let state = SessionState {
        folder,
        relative,
        source_path,
        raw_header,
        raw_source,
        checks_used: 0,
        best: None,
        last_coff: None,
        last_trial: None,
        last_obj: None,
        review_candidate: None,
        active_header: None,
        last_outcome: "not-run".to_string(),
    };
    Ok((ctx, state))
}

/// Function, unit and checkout inputs of the initial agent page.
pub(crate) struct AgentPageInputs<'a> {
    pub(crate) unit: &'a recipe::UnitFile,
    pub(crate) address: u64,
    pub(crate) size: u64,
    pub(crate) prior_context: &'a str,
    pub(crate) budget: u64,
    pub(crate) profile: &'a Profile,
    pub(crate) core: &'a rebyte_core::CoreContext,
    pub(crate) image: &'a OrigImage,
    pub(crate) raw_header: &'a str,
    pub(crate) raw_source: &'a str,
}

/// Renders the initial `AGENT_PAGE` for one function, appending a prior `stuck_note` when present.
pub(crate) fn render_agent_page(
    inputs: &AgentPageInputs<'_>,
    stuck_note: Option<&str>,
) -> Result<String, crate::Error> {
    let AgentPageInputs {
        unit,
        address,
        size,
        prior_context,
        budget,
        profile,
        core,
        image,
        raw_header,
        raw_source,
    } = *inputs;
    let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let header_name = format!("{}/{}.h", unit.area, unit.stem);
    let (full_listing, references) = disasm::listing_annotated(
        image,
        address,
        disasm::code_size_bounded(
            image,
            address,
            size as usize,
            ghidra_data::next_function_address(address),
        ),
        |va| {
            if let Some(vc) = ghidra_data::lookup_verified_callee(va) {
                Some(format!("VERIFIED: {}", vc.cpp_signature))
            } else {
                ghidra_data::format_name_comment(va)
            }
        },
    )?;
    let listing_window = truncate_listing(&full_listing, INITIAL_LISTING_LINES);
    let fn_pseudo = ghidra_data::pseudo_c(address)?;
    let belongs = if unit.free() {
        format!(
            "one of a group of neighbouring functions no class owns (`{}`)",
            unit.name
        )
    } else {
        format!("a function of the engine class\n`{}`", unit.name)
    };
    let unit_addrs: BTreeSet<u64> = unit.rows.iter().map(|row| row.address).collect();
    let full_layout = if unit.free() {
        String::new()
    } else {
        ghidra_data::class_layout(&unit.name, &unit_addrs)?
    };
    let layout_str = if unit.free() {
        "(free function group — per-function parameter offsets appear below under # Task)"
            .to_string()
    } else {
        prompts::compact_class_layout_for_target(&full_layout, 0, "", "")
    };
    let mut direct_callees: BTreeSet<u64> = ghidra_data::fun_refs(&fn_pseudo).into_iter().collect();
    if let Ok(graph) = ghidra_data::callees()
        && let Some(targets) = graph.get(&address)
    {
        direct_callees.extend(targets.iter().copied());
    }
    let referenced_symbols =
        prompts::collect_target_symbols(&fn_pseudo, &listing_window, &references);
    let source_for_page = prompts::compact_unit_source_for_prefix(raw_source);
    let header_trimmed = raw_header.trim();
    let header_for_page = if profile.header_compaction.applies_to(header_trimmed) {
        prompts::compact_header_for_target(header_trimmed, 0, &BTreeSet::new())
    } else {
        header_trimmed.to_string()
    };
    let mut prior_blocks = Vec::new();
    if !prior_context.trim().is_empty() {
        prior_blocks.push(format!("## Prior Context\n\n{}", prior_context.trim()));
    }
    if unit.free() {
        prior_blocks.push(format!(
            "## Parameter offsets touched by `{address:#x}`\n\n{}",
            ghidra_data::field_table_for(true, std::slice::from_ref(&fn_pseudo), "")
        ));
    } else if layout_str != full_layout {
        let slots = prompts::extract_relevant_vtable_slots(
            &full_layout,
            address,
            &fn_pseudo,
            &listing_window,
        );
        if !slots.is_empty() {
            prior_blocks.push(format!(
                "## Relevant vtable slots for this function\n\n{slots}"
            ));
        }
    }
    if source_for_page.len() < raw_source.trim().len() {
        let mut seen_decls = BTreeSet::new();
        let mut ref_decls = Vec::new();
        for decl in prompts::extract_referenced_file_decls(raw_source, &referenced_symbols) {
            if !source_for_page.contains(&decl) && seen_decls.insert(decl.clone()) {
                ref_decls.push(decl);
            }
        }
        if !ref_decls.is_empty() {
            prior_blocks.push(format!(
                "## Existing file-scope declarations in omitted sections\n\n```cpp\n{}\n```",
                ref_decls.join("\n")
            ));
        }
        let omitted_callees =
            prompts::extract_omitted_callee_sections(raw_source, &source_for_page, &direct_callees);
        if !omitted_callees.is_empty() {
            prior_blocks.push(format!(
                "## In-unit direct callees already defined in `{relative}`\n\n```cpp\n{}\n```",
                omitted_callees.join("\n\n")
            ));
        }
    }
    let mined_facts =
        ghidra_data::format_mined_context(address, if unit.free() { "" } else { &unit.name });
    if !mined_facts.is_empty() {
        prior_blocks.push(mined_facts);
    }
    let prior_section = if prior_blocks.is_empty() {
        String::new()
    } else {
        format!("\n{}\n", prior_blocks.join("\n\n"))
    };
    let examples = example_retrieval::retrieve_similar_examples_for_unit(
        image,
        address,
        size,
        &unit.name,
        &fn_pseudo,
        &listing_window,
        profile.examples.agent as usize,
        profile.examples.min_similarity,
    );
    let pseudo_capped = if fn_pseudo.chars().count() > MAX_PSEUDO_CHARS {
        format!(
            "{}\n// ... (truncated at {MAX_PSEUDO_CHARS} chars; use `disasm` to inspect exact instructions)",
            number_text::head(&fn_pseudo, MAX_PSEUDO_CHARS)
        )
    } else {
        fn_pseudo
    };

    let executable = if core.project().target.executable.is_empty() {
        "target.exe"
    } else {
        core.project().target.executable.as_str()
    };
    let mut base_page = prompts::render(
        profile.agent_page.text,
        &[
            ("budget", &budget.to_string()),
            ("executable", executable),
            ("flags", crate::engines::msvc::toolset::FLAGS),
            ("engine", &ghidra_data::engine_header()?),
            ("belongs", &belongs),
            ("header_name", &header_name),
            ("header", &header_for_page),
            ("layout", &layout_str),
            ("source_name", &relative),
            ("source", &source_for_page),
            ("address", &format!("{address:#x}")),
            ("size", &size.to_string()),
            ("hexaddr", &format!("{address:x}")),
            ("prior", &prior_section),
            ("pseudo", &pseudo_capped),
            ("listing", &listing_window),
            ("data", &disasm::describe_data(image, &references)),
            (
                "callees",
                &ghidra_data::callee_context(
                    &BTreeSet::from([address]),
                    &BTreeSet::from([address]),
                )?,
            ),
        ],
    );
    let annotate = |va: u64| {
        ghidra_data::lookup_verified_callee(va)
            .map(|vc| format!("VERIFIED: {}", vc.cpp_signature))
            .or_else(|| ghidra_data::format_name_comment(va))
    };
    let cfg_outline = disasm::build_cfg_outline_with_options(
        image,
        address,
        size as usize,
        size >= disasm::CFG_OUTLINE_MIN_BYTES as u64,
        annotate,
    );
    if !cfg_outline.is_empty() {
        base_page.push_str("\n\n");
        base_page.push_str(&cfg_outline);
    }
    let region_map =
        disasm::build_region_skeleton_map(image, address, size as usize, &pseudo_capped, annotate);
    if !region_map.is_empty() {
        base_page.push_str("\n\n");
        base_page.push_str(&region_map);
    }
    let eh_skeleton = disasm::build_eh_skeleton(image, address, annotate);
    if !eh_skeleton.is_empty() {
        base_page.push_str("\n\n");
        base_page.push_str(&eh_skeleton);
    }
    let inlined = ghidra_data::format_inlined_helpers(address);
    if !inlined.is_empty() {
        base_page.push_str("\n\n");
        base_page.push_str(&inlined);
    }
    if let Some(pdata_warn) = disasm::pdata_boundary_warning(image, address, size) {
        base_page.push_str("\n\n");
        base_page.push_str(&pdata_warn);
    }
    let pre_hints = prompts::dynamic_msvc_pre_hints(
        image,
        address,
        size as usize,
        &listing_window,
        &pseudo_capped,
    );
    if !pre_hints.is_empty() {
        base_page.push_str("\n\n");
        base_page.push_str(&pre_hints);
    }
    if !examples.is_empty() {
        base_page.push_str("\n\n");
        base_page.push_str(&examples);
    }
    if let Some(prior_note) = stuck_note
        && !prior_note.trim().is_empty()
    {
        base_page.push_str("\n\n");
        base_page.push_str(prior_note.trim());
    }
    Ok(base_page)
}
