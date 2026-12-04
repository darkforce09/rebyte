//! Compact continuation prompts for warm intra-unit and cross-unit resumed sessions.

use std::collections::BTreeSet;

use super::context_providers::{BaseFunctionPage, collect_target_context};
use super::function_page::{prefix_sections_for_unit, task_context_notes};
use crate::engines::binary::disasm;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data::{
    callees, class_layout, field_table_for, format_name_comment, fun_refs, pseudo_c,
};
use crate::engines::llm::catalog::Profile;
use crate::engines::llm::prompts::{
    self, collect_target_symbols, extract_omitted_callee_sections, extract_referenced_file_decls,
    extract_relevant_vtable_slots,
};
use rebyte_core::config::ContextSpec;
use rebyte_core::units as recipe;

/// Builds a compact delta prompt for subsequent functions inside a resumed intra-unit
/// session so the cached system prompt, header, and layout are reused.
#[allow(clippy::too_many_arguments)]
pub(in crate::systems::model_loop) fn build_continuation_prompt(
    unit: &recipe::UnitFile,
    address: u64,
    size: u64,
    raw_header: &str,
    raw_source: &str,
    image: &OrigImage,
    listing: &str,
    references: &[u64],
    context_spec: &ContextSpec,
    prev_accepted: bool,
) -> Result<BaseFunctionPage, crate::Error> {
    let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let fn_pseudo = pseudo_c(address)?;
    let unit_addrs: BTreeSet<u64> = unit.rows.iter().map(|row| row.address).collect();
    let mut referenced_symbols = collect_target_symbols(&fn_pseudo, listing, references);
    referenced_symbols.insert(format!("FUN_{address:x}"));
    let notes = task_context_notes(unit, address, raw_header.trim(), &relative);

    let carry_note = if prev_accepted {
        "The previous function was accepted. The class header, layout, and accepted functions \
         from this unit (including any `// HEADER_PATCH` you applied) remain in context above."
    } else {
        "Moving on to the next function. The previous function's draft and any `// HEADER_PATCH` \
         it proposed were NOT committed — discard them completely and do NOT reference any local \
         helper structs or declarations defined only inside that rejected draft. The committed \
         class header, layout, and previously accepted functions remain in context above."
    };

    let mut out = format!(
        "# Next Function in `{}`\n\n\
         {carry_note}\n\n\
         Write the C++ of the game's function at {address:#x} ({size} bytes), named `FUN_{address:x}`.\n",
        unit.name
    );
    if !notes.is_empty() {
        out.push_str(&notes);
        out.push('\n');
    }

    append_file_scope_decls(&mut out, raw_source, &referenced_symbols);
    if !unit.free() {
        let full_layout = class_layout(&unit.name, &unit_addrs)?;
        let slots = extract_relevant_vtable_slots(&full_layout, address, &fn_pseudo, listing);
        if !slots.is_empty() {
            out.push_str("\n# Relevant vtable slots for this function\n\n");
            out.push_str(&slots);
            out.push('\n');
        }
    }
    let (attribution_json, orig_kuna_c) = append_task_body(
        &mut out,
        unit,
        address,
        size,
        image,
        listing,
        references,
        &fn_pseudo,
        context_spec,
        1,
        0.80,
        false,
    )?;
    out.push_str(
        "\nReply with ONLY the fenced `// UNIT` block (plus `// HEADER_PATCH` if the class header needs an update).\n",
    );
    Ok(BaseFunctionPage {
        text: out,
        attribution_json,
        orig_kuna_c,
    })
}

/// Builds a cross-unit warm continuation prompt that switches cleanly to a new `(area, stem)`
/// while omitting `# Rules` and `# engine/engine.h` (already cached in turn 1 of the session).
#[allow(clippy::too_many_arguments)]
pub(in crate::systems::model_loop) fn build_cross_unit_continuation_prompt(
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
        format!("a function of the engine class `{}`", unit.name)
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
    let mut referenced_symbols = collect_target_symbols(&fn_pseudo, listing, references);
    referenced_symbols.insert(format!("FUN_{address:x}"));
    let notes = task_context_notes(unit, address, raw_header.trim(), &relative);

    let mut out = format!(
        "# Switching to New Unit: `{}/{}`\n\n\
         Discard all class headers, local structs, and declarations from earlier units above. \
         The rules, compiler flags (`{}`), and `engine/engine.h` from turn 1 still apply unchanged.\n\n\
         # Class context\n\nThis target belongs to {belongs}.\n\n\
         # The class header (`{header_name}`)\n\n```cpp\n{header_for_page}\n```\n\n\
         # The class in the game\n\n{layout_str}\n\n\
         # The class's source file so far (`{relative}`)\n\n```cpp\n{source_for_page}\n```\n\n\
         # Task\n\nWrite the C++ of the game's function at {address:#x} ({size} bytes), named `FUN_{address:x}`.\n",
        unit.area,
        unit.stem,
        crate::engines::msvc::toolset::FLAGS,
    );
    if !notes.is_empty() {
        out.push_str(&notes);
        out.push('\n');
    }
    if let Some(pdata_warn) = disasm::pdata_boundary_warning(image, address, size) {
        out.push_str(&pdata_warn);
        out.push('\n');
    }
    if unit.free() {
        out.push_str(&format!(
            "\n## Parameter offsets touched by `{address:#x}`\n\n{}\n",
            field_table_for(true, std::slice::from_ref(&fn_pseudo), "")
        ));
    } else if layout_str != full_layout {
        let slots = extract_relevant_vtable_slots(&full_layout, address, &fn_pseudo, listing);
        if !slots.is_empty() {
            out.push_str(&format!(
                "\n## Relevant vtable slots for this function\n\n{slots}\n"
            ));
        }
    }
    if source_for_page.len() < raw_source.trim().len() {
        append_file_scope_decls_filtered(
            &mut out,
            raw_source,
            &source_for_page,
            &referenced_symbols,
        );
        let omitted_callees =
            extract_omitted_callee_sections(raw_source, &source_for_page, &direct_callees);
        if !omitted_callees.is_empty() {
            out.push_str(&format!(
                "\n## In-unit direct callees already defined in `{relative}`\n\n```cpp\n{}\n```\n",
                omitted_callees.join("\n\n")
            ));
        }
    }
    let cfg_outline = disasm::build_cfg_outline_with_options(
        image,
        address,
        size as usize,
        context_spec.inlined_helpers,
        |va| {
            crate::engines::ghidra_data::lookup_verified_callee(va)
                .map(|vc| format!("VERIFIED: {}", vc.cpp_signature))
                .or_else(|| format_name_comment(va))
        },
    );
    if !cfg_outline.is_empty() {
        out.push('\n');
        out.push_str(&cfg_outline);
        out.push('\n');
    }
    let example_limit = profile.examples.for_function(size).min(2);
    let (attribution_json, orig_kuna_c) = append_task_body(
        &mut out,
        unit,
        address,
        size,
        image,
        listing,
        references,
        &fn_pseudo,
        context_spec,
        example_limit,
        profile.examples.min_similarity,
        true,
    )?;
    let pre_hints =
        prompts::dynamic_msvc_pre_hints(image, address, size as usize, listing, &fn_pseudo);
    if !pre_hints.is_empty() {
        out.push('\n');
        out.push_str(&pre_hints);
        out.push('\n');
    }
    out.push_str(
        "\nReply with ONLY the fenced `// UNIT` block (plus `// HEADER_PATCH` if the class header needs an update).\n",
    );
    Ok(BaseFunctionPage {
        text: out,
        attribution_json,
        orig_kuna_c,
    })
}

fn append_file_scope_decls(
    out: &mut String,
    raw_source: &str,
    referenced_symbols: &BTreeSet<String>,
) {
    let mut seen = BTreeSet::new();
    let mut decls = Vec::new();
    for decl in extract_referenced_file_decls(raw_source, referenced_symbols) {
        if seen.insert(decl.clone()) {
            decls.push(decl);
        }
    }
    if !decls.is_empty() {
        out.push_str(
            "\n# Existing file-scope declarations in this `.cpp` (do NOT redeclare with a different type)\n\n```cpp\n",
        );
        out.push_str(&decls.join("\n"));
        out.push_str("\n```\n");
    }
}

fn append_file_scope_decls_filtered(
    out: &mut String,
    raw_source: &str,
    source_for_page: &str,
    referenced_symbols: &BTreeSet<String>,
) {
    let mut seen = BTreeSet::new();
    let mut decls = Vec::new();
    for decl in extract_referenced_file_decls(raw_source, referenced_symbols) {
        if !source_for_page.contains(&decl) && seen.insert(decl.clone()) {
            decls.push(decl);
        }
    }
    if !decls.is_empty() {
        out.push_str(
            "\n## Existing file-scope declarations in omitted sections (do NOT redeclare with a different type)\n\n```cpp\n",
        );
        out.push_str(&decls.join("\n"));
        out.push_str("\n```\n");
    }
}

#[allow(clippy::too_many_arguments)]
fn append_task_body(
    out: &mut String,
    unit: &recipe::UnitFile,
    address: u64,
    size: u64,
    image: &OrigImage,
    listing: &str,
    references: &[u64],
    fn_pseudo: &str,
    context_spec: &ContextSpec,
    example_limit: usize,
    min_similarity: f32,
    include_vtable_siblings: bool,
) -> Result<(String, Option<String>), crate::Error> {
    let bundle = collect_target_context(
        unit,
        address,
        size,
        image,
        listing,
        fn_pseudo,
        context_spec,
        example_limit,
        min_similarity,
    )?;
    if !bundle.mined_facts.is_empty() {
        out.push('\n');
        out.push_str(&bundle.mined_facts);
        out.push('\n');
    }
    if !bundle.inlined_helpers.is_empty() {
        out.push('\n');
        out.push_str(&bundle.inlined_helpers);
        out.push('\n');
    }
    if !bundle.eh_skeleton.is_empty() {
        out.push('\n');
        out.push_str(&bundle.eh_skeleton);
        out.push('\n');
    }
    if !bundle.loop_summary.is_empty() {
        out.push('\n');
        out.push_str(&bundle.loop_summary);
        out.push('\n');
    }
    let effective_listing = bundle.collapsed_listing.as_deref().unwrap_or(listing);
    let data = disasm::describe_data(image, references);
    out.push_str(&format!(
        "\n# Decompiled pseudo-C\n\n```c\n{}\n```\n\n\
         # The game's machine code\n\n```\n{effective_listing}\n```\n\n\
         # Data the code refers to\n\n{data}\n\n\
         # Callees referenced by this function (signatures and small bodies)\n\n{}\n",
        bundle.pseudo_section, bundle.callees_text,
    ));
    if include_vtable_siblings && !bundle.vtable_siblings.is_empty() {
        out.push('\n');
        out.push_str(&bundle.vtable_siblings);
        out.push('\n');
    }
    if !bundle.examples.is_empty() {
        out.push('\n');
        out.push_str(&bundle.examples);
        out.push('\n');
    }
    Ok((bundle.attribution_json, bundle.orig_kuna_c))
}
