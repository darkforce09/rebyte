//! Renders full function prompt pages and compact intra-unit continuation prompts.

use std::collections::BTreeSet;

use super::context_providers::{BaseFunctionPage, collect_target_context};
use crate::engines::binary::disasm;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data::{
    callees, class_layout, engine_header, field_table_for, format_name_comment, fun_refs,
    next_function_address, pseudo_c,
};
use crate::engines::llm::catalog::{Profile, prepended};
use crate::engines::llm::prompts::{
    self, collect_target_symbols, compact_class_layout_for_target, compact_header_for_target,
    compact_unit_source_for_prefix, extract_omitted_callee_sections, extract_referenced_file_decls,
    extract_relevant_vtable_slots, find_target_header_declaration,
};
use rebyte_core::config::ContextSpec;
use rebyte_core::units as recipe;

pub(super) fn task_context_notes(
    unit: &recipe::UnitFile,
    address: u64,
    raw_header: &str,
    relative: &str,
) -> String {
    let mut notes = Vec::new();
    if let Some(hint) = format_name_comment(address) {
        notes.push(format!(
            "Known symbol hint (for understanding only — keep the C++ identifier `FUN_{address:x}`): {hint}"
        ));
    }
    if !unit.free() {
        match find_target_header_declaration(raw_header, address) {
            Some(decl) => notes.push(format!(
                "Current header declaration: `{decl}` (update it via `// HEADER_PATCH` if you change its signature)."
            )),
            None => notes.push(
                "Current header declaration: not yet declared in the class header — add it via `// HEADER_PATCH`."
                    .to_string(),
            ),
        }
    }
    if let Ok(graph) = callees() {
        let has_settled_caller = unit.rows.iter().any(|row| {
            row.source == relative
                && row.address != address
                && graph
                    .get(&row.address)
                    .is_some_and(|targets| targets.contains(&address))
        });
        if has_settled_caller {
            notes.push(format!(
                "Note: already-accepted sibling function(s) in `{relative}` call `FUN_{address:x}`; mark its definition `__declspec(noinline)` so MSVC `/O2` does not inline it into callers."
            ));
        }
    }
    notes.join("\n")
}

/// Computes the target-independent `(header, layout, source)` prefix sections placed above
/// `# Task` so consecutive functions in the same unit share a byte-identical KV-cache prefix.
pub(in crate::systems::model_loop) fn prefix_sections_for_unit(
    unit: &recipe::UnitFile,
    profile: &Profile,
    raw_header: &str,
    raw_source: &str,
    full_layout: &str,
) -> (String, String, String) {
    let header_trimmed = raw_header.trim();
    let header_for_page = if profile.header_compaction.applies_to(header_trimmed) {
        compact_header_for_target(header_trimmed, 0, &BTreeSet::new())
    } else {
        header_trimmed.to_string()
    };
    let layout_for_page = if unit.free() {
        "(free function group — per-function parameter offsets appear below under # Task)"
            .to_string()
    } else {
        compact_class_layout_for_target(full_layout, 0, "", "")
    };
    let source_for_page = compact_unit_source_for_prefix(raw_source);
    (header_for_page, layout_for_page, source_for_page)
}

/// Renders the reusable base function page of `profile` identically for serial and parallel
/// workers using the default [`ContextSpec`].
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(in crate::systems::model_loop) fn build_base_function_page(
    unit: &recipe::UnitFile,
    address: u64,
    size: u64,
    profile: &Profile,
    raw_header: &str,
    raw_source: &str,
    image: &OrigImage,
    listing: &str,
    references: &[u64],
) -> Result<String, crate::Error> {
    Ok(build_base_function_page_with_context(
        unit,
        address,
        size,
        profile,
        raw_header,
        raw_source,
        image,
        listing,
        references,
        &ContextSpec::default(),
    )?
    .text)
}

/// Renders the reusable base function page of `profile` using pluggable context providers
/// configured by `context_spec` (all placed strictly below `# Task` so consecutive sibling
/// functions share a byte-identical KV-cache prefix).
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_base_function_page_with_context(
    unit: &recipe::UnitFile,
    address: u64,
    size: u64,
    profile: &Profile,
    raw_header: &str,
    raw_source: &str,
    image: &OrigImage,
    listing: &str,
    references: &[u64],
    context_spec: &ContextSpec,
) -> Result<BaseFunctionPage, crate::Error> {
    let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let header_name = format!("{}/{}.h", unit.area, unit.stem);
    let belongs = if unit.free() {
        format!(
            "one of a group of neighbouring functions no class owns (`{}`)",
            unit.name
        )
    } else {
        format!("a function of the engine class\n`{}`", unit.name)
    };
    let fn_pseudo = pseudo_c(address)?;
    let unit_addrs: BTreeSet<u64> = unit.rows.iter().map(|row| row.address).collect();
    let full_layout = if unit.free() {
        String::new()
    } else {
        class_layout(&unit.name, &unit_addrs)?
    };
    let (header_for_page, layout_str, source_for_page) =
        prefix_sections_for_unit(unit, profile, raw_header, raw_source, &full_layout);
    let mut direct_callees: BTreeSet<u64> = fun_refs(&fn_pseudo).into_iter().collect();
    if let Ok(graph) = callees()
        && let Some(targets) = graph.get(&address)
    {
        direct_callees.extend(targets.iter().copied());
    }
    let example_limit = profile.examples.for_function(size);
    let ctx_bundle = collect_target_context(
        unit,
        address,
        size,
        image,
        listing,
        &fn_pseudo,
        context_spec,
        example_limit,
        profile.examples.min_similarity,
    )?;
    let mut referenced_symbols = collect_target_symbols(&fn_pseudo, listing, references);
    referenced_symbols.insert(format!("FUN_{address:x}"));
    let header_trimmed = raw_header.trim();
    let effective_listing = ctx_bundle.collapsed_listing.as_deref().unwrap_or(listing);
    let rendered_page = prompts::render(
        profile.page.text,
        &[
            ("address", &format!("{address:#x}")),
            ("hexaddr", &format!("{address:x}")),
            ("size", &size.to_string()),
            ("belongs", &belongs),
            ("flags", crate::engines::msvc::toolset::FLAGS),
            ("engine", &engine_header()?),
            ("header_name", &header_name),
            ("header", &header_for_page),
            ("source_name", &relative),
            ("source", &source_for_page),
            ("layout", &layout_str),
            ("pseudo", &ctx_bundle.pseudo_section),
            ("listing", effective_listing),
            ("data", &disasm::describe_data(image, references)),
            ("callees", &ctx_bundle.callees_text),
        ],
    );
    let mut notes = task_context_notes(unit, address, header_trimmed, &relative);
    if let Some(pdata_warn) = disasm::pdata_boundary_warning(image, address, size) {
        if !notes.is_empty() {
            notes.push('\n');
        }
        notes.push_str(&pdata_warn);
    }
    let mut target_deltas = Vec::new();
    if unit.free() {
        target_deltas.push(format!(
            "## Parameter offsets touched by `{address:#x}`\n\n{}",
            field_table_for(true, std::slice::from_ref(&fn_pseudo), "")
        ));
    } else if layout_str != full_layout {
        let slots = extract_relevant_vtable_slots(&full_layout, address, &fn_pseudo, listing);
        if !slots.is_empty() {
            target_deltas.push(format!(
                "## Relevant vtable slots for this function\n\n{slots}"
            ));
        }
    }
    if source_for_page.len() < raw_source.trim().len() {
        let mut seen_decls = BTreeSet::new();
        let mut ref_decls = Vec::new();
        for decl in extract_referenced_file_decls(raw_source, &referenced_symbols) {
            if !source_for_page.contains(&decl) && seen_decls.insert(decl.clone()) {
                ref_decls.push(decl);
            }
        }
        if !ref_decls.is_empty() {
            target_deltas.push(format!(
                "## Existing file-scope declarations in omitted sections (do NOT redeclare with a different type)\n\n```cpp\n{}\n```",
                ref_decls.join("\n")
            ));
        }
        let omitted_callees =
            extract_omitted_callee_sections(raw_source, &source_for_page, &direct_callees);
        if !omitted_callees.is_empty() {
            target_deltas.push(format!(
                "## In-unit direct callees already defined in `{relative}`\n\n```cpp\n{}\n```",
                omitted_callees.join("\n\n")
            ));
        }
    }
    if !ctx_bundle.mined_facts.is_empty() {
        target_deltas.push(ctx_bundle.mined_facts);
    }
    if !ctx_bundle.inlined_helpers.is_empty() {
        target_deltas.push(ctx_bundle.inlined_helpers);
    }
    if !ctx_bundle.eh_skeleton.is_empty() {
        target_deltas.push(ctx_bundle.eh_skeleton);
    }
    if !ctx_bundle.loop_summary.is_empty() {
        target_deltas.push(ctx_bundle.loop_summary);
    }
    let annotate = |va: u64| {
        crate::engines::ghidra_data::lookup_verified_callee(va)
            .map(|vc| format!("VERIFIED: {}", vc.cpp_signature))
            .or_else(|| format_name_comment(va))
    };
    if context_spec.skeleton_split {
        let region_map = disasm::build_region_skeleton_map(
            image,
            address,
            size as usize,
            &ctx_bundle.pseudo_section,
            annotate,
        );
        if !region_map.is_empty() {
            target_deltas.push(region_map);
        }
    }
    let cfg_outline = disasm::build_cfg_outline_with_options(
        image,
        address,
        size as usize,
        context_spec.inlined_helpers,
        annotate,
    );
    let rendered_page = if !notes.is_empty() || !target_deltas.is_empty() || !cfg_outline.is_empty()
    {
        let task_anchor = format!("named `FUN_{address:x}`.");
        if let Some(pos) = rendered_page.find(&task_anchor) {
            let insert_at = pos + task_anchor.len();
            let mut extra = String::new();
            if !notes.is_empty() {
                extra.push('\n');
                extra.push_str(&notes);
            }
            for block in &target_deltas {
                extra.push_str("\n\n");
                extra.push_str(block);
            }
            if !cfg_outline.is_empty() {
                extra.push_str("\n\n");
                extra.push_str(&cfg_outline);
            }
            format!(
                "{}{extra}{}",
                &rendered_page[..insert_at],
                &rendered_page[insert_at..]
            )
        } else {
            rendered_page
        }
    } else {
        rendered_page
    };
    let pre_hints =
        prompts::dynamic_msvc_pre_hints(image, address, size as usize, listing, &fn_pseudo);
    let mut page = prepended(profile.prepend, rendered_page);
    if !pre_hints.is_empty() {
        page.push_str("\n\n");
        page.push_str(&pre_hints);
    }
    if !ctx_bundle.compiler_insights.is_empty() {
        page.push_str("\n\n");
        page.push_str(&ctx_bundle.compiler_insights);
    }
    if !ctx_bundle.vtable_siblings.is_empty() {
        page.push_str("\n\n");
        page.push_str(&ctx_bundle.vtable_siblings);
    }
    if !ctx_bundle.examples.is_empty() {
        page.push_str("\n\n");
        page.push_str(&ctx_bundle.examples);
    }
    Ok(BaseFunctionPage {
        text: page,
        attribution_json: ctx_bundle.attribution_json,
        orig_kuna_c: ctx_bundle.orig_kuna_c,
    })
}

/// Appends a non-empty prior-step summary to a cached base function page.
pub(in crate::systems::model_loop) fn with_prior_step_summary(
    base: &str,
    summary: Option<&str>,
) -> String {
    let Some(summary) = summary.map(str::trim).filter(|s| !s.is_empty()) else {
        return base.to_string();
    };
    let mut page = String::with_capacity(base.len() + summary.len() + 2);
    page.push_str(base);
    page.push_str("\n\n");
    page.push_str(summary);
    page
}

/// Annotated machine-code listing of the function and the data addresses it references,
/// with verified callee signatures or known symbol names as comments.
pub(crate) fn function_listing(
    image: &OrigImage,
    address: u64,
    size: u64,
) -> Result<(String, Vec<u64>), crate::Error> {
    disasm::listing_annotated(
        image,
        address,
        disasm::code_size_bounded(
            image,
            address,
            size as usize,
            next_function_address(address),
        ),
        |va| {
            if let Some(vc) = crate::engines::ghidra_data::lookup_verified_callee(va) {
                Some(format!("VERIFIED: {}", vc.cpp_signature))
            } else {
                format_name_comment(va)
            }
        },
    )
}

/// Renders the page a fresh first try at the first escalation step sends for `address`,
/// honoring an explicit [`ContextSpec`], without writing anything.
pub(crate) fn first_try_function_page_with_context(
    unit: &recipe::UnitFile,
    address: u64,
    size: u64,
    profile: &Profile,
    raw_header: &str,
    raw_source: &str,
    context_spec: &ContextSpec,
) -> Result<String, crate::Error> {
    let image = crate::engines::ghidra_data::orig_image()?;
    let (listing, references) = function_listing(&image, address, size)?;
    Ok(build_base_function_page_with_context(
        unit,
        address,
        size,
        profile,
        raw_header,
        raw_source,
        &image,
        &listing,
        &references,
        context_spec,
    )?
    .text)
}
