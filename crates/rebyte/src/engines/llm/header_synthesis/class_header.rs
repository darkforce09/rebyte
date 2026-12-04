//! Renders synthesized single- and multiple-inheritance C++ class headers with offset assertions.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::field_types::{FieldType, classify_ghidra_field_type, fit_field_type};
use super::member_signature::parse_member_signature;
use super::reserved_names::{
    CPP_KEYWORDS, ENGINE_RESERVED_TYPES, MAX_FIELD_OFFSET, MAX_VTABLE_SLOT,
};
use super::vtable_specs::VtableSpec;
use rebyte_core::units as recipe;

fn format_param_list(params: &[&str]) -> String {
    params
        .iter()
        .enumerate()
        .map(|(idx, ty)| format!("{ty} p{}", idx + 1))
        .collect::<Vec<_>>()
        .join(", ")
}

fn emit_vtable_pad(out: &mut String, indent: &str, count: u64, tag_id: &mut usize) {
    if count == 0 {
        return;
    }
    let mut rem = count;
    let mut macros = Vec::new();
    while rem >= 50 {
        macros.push(format!("VTABLE_PAD_50(s{})", *tag_id));
        *tag_id += 1;
        rem -= 50;
    }
    while rem >= 10 {
        macros.push(format!("VTABLE_PAD_10(s{})", *tag_id));
        *tag_id += 1;
        rem -= 10;
    }
    if !macros.is_empty() {
        out.push_str(indent);
        out.push_str(&macros.join(" "));
        out.push('\n');
    }
    if rem > 0 {
        let mut singles = Vec::new();
        for i in 0..rem {
            singles.push(format!("virtual void vpad_s{}_{i}();", *tag_id));
        }
        *tag_id += 1;
        out.push_str(indent);
        out.push_str(&singles.join(" "));
        out.push('\n');
    }
}

/// Synthesizes a complete, self-contained C++ class header with exact vtable slots,
/// multiple-inheritance sub-objects, field offsets pinned by `static_assert`, and
/// member declarations for every function in `unit`.
///
/// Returns `None` when the class name is reserved, not a valid C++ identifier, or
/// has an unsupported vtable layout (signaling `prepare_header` to use the LLM path).
pub fn synthesize_header(
    unit: &recipe::UnitFile,
    ident: &str,
    vtables: &[VtableSpec],
    field_observations: &BTreeMap<u64, Vec<String>>,
    pseudos: &HashMap<u64, String>,
) -> Option<String> {
    synthesize_header_with_fields(
        unit,
        ident,
        vtables,
        field_observations,
        pseudos,
        &BTreeMap::new(),
    )
}

/// Same as [`synthesize_header`], also annotating emitted `m_<off>` fields with inline
/// `// serialize: ...` hints recovered from `analysis.db::extracted_fields`.
pub fn synthesize_header_with_fields(
    unit: &recipe::UnitFile,
    ident: &str,
    vtables: &[VtableSpec],
    field_observations: &BTreeMap<u64, Vec<String>>,
    pseudos: &HashMap<u64, String>,
    field_hints: &BTreeMap<u64, String>,
) -> Option<String> {
    if unit.free()
        || ident.is_empty()
        || ENGINE_RESERVED_TYPES.contains(&ident)
        || CPP_KEYWORDS.contains(&ident)
    {
        return None;
    }
    if !ident
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        || !ident
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return None;
    }
    if let Some(first) = vtables.first()
        && first.this_offset != 0
    {
        return None;
    }
    for vt in vtables {
        if vt.this_offset > MAX_FIELD_OFFSET
            || vt
                .slots
                .keys()
                .next_back()
                .is_some_and(|&s| s > MAX_VTABLE_SLOT)
        {
            return None;
        }
    }
    for pair in vtables.windows(2) {
        if pair[0].this_offset % 8 != 0
            || pair[1].this_offset % 8 != 0
            || pair[1].this_offset < pair[0].this_offset + 8
        {
            return None;
        }
    }

    let unit_addrs: BTreeSet<u64> = unit.rows.iter().map(|row| row.address).collect();
    let mut member_sigs: HashMap<u64, (&'static str, Vec<&'static str>)> = HashMap::new();
    for &addr in &unit_addrs {
        let sig = pseudos
            .get(&addr)
            .map(|body| parse_member_signature(body, addr))
            .unwrap_or(("void", Vec::new()));
        member_sigs.insert(addr, sig);
    }

    // Resolve non-overlapping, naturally-aligned fields outside vtable pointer slots.
    let vptr_ranges: Vec<(u64, u64)> = vtables
        .iter()
        .map(|vt| (vt.this_offset, vt.this_offset + 8))
        .collect();
    let candidate_offsets: Vec<u64> = field_observations
        .keys()
        .copied()
        .filter(|&off| {
            off <= MAX_FIELD_OFFSET && !vptr_ranges.iter().any(|(lo, hi)| (*lo..*hi).contains(&off))
        })
        .collect();

    let mut fields: Vec<(u64, FieldType)> = Vec::new();
    let mut prev_end = 0u64;
    for (idx, &off) in candidate_offsets.iter().enumerate() {
        if off < prev_end {
            continue;
        }
        let next_field = candidate_offsets.get(idx + 1).copied().unwrap_or(u64::MAX);
        let next_vptr = vptr_ranges
            .iter()
            .map(|(lo, _)| *lo)
            .find(|&lo| lo > off)
            .unwrap_or(u64::MAX);
        let limit = next_field.min(next_vptr);
        let max_avail = limit.saturating_sub(off).min(8);
        if max_avail == 0 {
            continue;
        }
        let observed = &field_observations[&off];
        let preferred = observed
            .iter()
            .map(|t| classify_ghidra_field_type(t))
            .max_by_key(|ft| (ft.priority, ft.size))
            .unwrap_or(FieldType {
                cpp: "unsigned char",
                size: 1,
                align: 1,
                priority: 1,
            });
        let chosen = fit_field_type(preferred, off, max_avail);
        fields.push((off, chosen));
        prev_end = off + chosen.size;
    }

    let mut out = String::new();
    out.push_str(&format!("// {} (synthesized layout header)\n", unit.name));
    out.push_str("#pragma once\n");
    out.push_str("#include \"engine/engine.h\"\n");
    out.push_str("#include \"engine/primitives.h\"\n\n");

    let mut pad_tag = 0usize;
    let mut emitted_virtuals: BTreeSet<u64> = BTreeSet::new();
    let mut assert_fields: Vec<u64> = Vec::new();
    let mut base_size_asserts: Vec<(String, u64)> = Vec::new();

    if vtables.len() <= 1 {
        out.push_str(&format!("struct {ident} {{\n"));
        let mut cursor = 0u64;
        if let Some(vt) = vtables.first() {
            emit_vtable_slots(
                &mut out,
                vt,
                &unit_addrs,
                &member_sigs,
                &mut emitted_virtuals,
                &mut pad_tag,
            );
            cursor = 8;
        }
        emit_fields_in_range(
            &mut out,
            &fields,
            field_hints,
            cursor,
            u64::MAX,
            &mut assert_fields,
            None,
        );
        emit_non_virtual_members(&mut out, &unit_addrs, &emitted_virtuals, &member_sigs);
        out.push_str("};\n");
    } else {
        // Multiple inheritance: emit one polymorphic base sub-object per vtable offset
        // so secondary vtable stores via `static_cast<Ident_Base18*>(this)` match exact offsets.
        let mut base_names = Vec::with_capacity(vtables.len());
        let mut override_decls: Vec<u64> = Vec::new();
        for (i, vt) in vtables.iter().enumerate() {
            let base_name = format!("{ident}_Base{:x}", vt.this_offset);
            out.push_str(&format!("struct {base_name} {{\n"));
            let before_len = emitted_virtuals.len();
            let mut local_virtuals = BTreeSet::new();
            emit_vtable_slots(
                &mut out,
                vt,
                &unit_addrs,
                &member_sigs,
                &mut local_virtuals,
                &mut pad_tag,
            );
            for addr in local_virtuals {
                if emitted_virtuals.insert(addr) {
                    override_decls.push(addr);
                }
            }
            let _ = before_len;
            if i + 1 < vtables.len() {
                let next_off = vtables[i + 1].this_offset;
                let end_after = emit_fields_in_range(
                    &mut out,
                    &fields,
                    field_hints,
                    vt.this_offset + 8,
                    next_off,
                    &mut assert_fields,
                    Some(vt.this_offset),
                );
                if end_after < next_off {
                    let tail_pad = next_off - end_after;
                    out.push_str(&format!("  char pad_{end_after:x}[{tail_pad}];\n"));
                }
                base_size_asserts.push((base_name.clone(), next_off - vt.this_offset));
            }
            out.push_str("};\n\n");
            base_names.push(base_name);
        }

        let bases_clause = base_names
            .iter()
            .map(|name| format!("public {name}"))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("struct {ident} : {bases_clause} {{\n"));
        let last_start = vtables.last().expect("non-empty vtables").this_offset + 8;
        emit_fields_in_range(
            &mut out,
            &fields,
            field_hints,
            last_start,
            u64::MAX,
            &mut assert_fields,
            None,
        );
        for addr in &override_decls {
            let (ret, params) = &member_sigs[addr];
            out.push_str(&format!(
                "  virtual {ret} FUN_{addr:x}({}) override;\n",
                format_param_list(params)
            ));
        }
        emit_non_virtual_members(&mut out, &unit_addrs, &emitted_virtuals, &member_sigs);
        out.push_str("};\n");
    }

    if !base_size_asserts.is_empty() || !assert_fields.is_empty() {
        out.push('\n');
    }
    for (base_name, expected) in base_size_asserts {
        out.push_str(&format!(
            "static_assert(sizeof({base_name}) == {expected:#x}, \"\");\n"
        ));
    }
    for off in assert_fields {
        out.push_str(&format!(
            "static_assert(__builtin_offsetof({ident}, m_{off:x}) == {off:#x}, \"\");\n"
        ));
    }
    Some(out)
}

fn emit_vtable_slots(
    out: &mut String,
    vt: &VtableSpec,
    unit_addrs: &BTreeSet<u64>,
    member_sigs: &HashMap<u64, (&'static str, Vec<&'static str>)>,
    emitted_virtuals: &mut BTreeSet<u64>,
    pad_tag: &mut usize,
) {
    let Some(&max_slot) = vt.slots.keys().next_back() else {
        // Ensure the struct stays polymorphic (8-byte vptr) even if a table had 0 rows.
        out.push_str(&format!("  virtual void vpad_s{}_0();\n", *pad_tag));
        *pad_tag += 1;
        return;
    };
    let mut pending_pads = 0u64;
    for slot in 0..=max_slot {
        if let Some((va, _)) = vt.slots.get(&slot)
            && unit_addrs.contains(va)
            && emitted_virtuals.insert(*va)
        {
            emit_vtable_pad(out, "  ", pending_pads, pad_tag);
            pending_pads = 0;
            let (ret, params) = &member_sigs[va];
            out.push_str(&format!(
                "  virtual {ret} FUN_{va:x}({});\n",
                format_param_list(params)
            ));
        } else {
            pending_pads += 1;
        }
    }
    emit_vtable_pad(out, "  ", pending_pads, pad_tag);
}

fn emit_fields_in_range(
    out: &mut String,
    fields: &[(u64, FieldType)],
    field_hints: &BTreeMap<u64, String>,
    start_cursor: u64,
    end_exclusive: u64,
    assert_fields: &mut Vec<u64>,
    _base_offset: Option<u64>,
) -> u64 {
    let mut cursor = start_cursor;
    for &(off, ft) in fields {
        if off < start_cursor || off >= end_exclusive {
            continue;
        }
        if off + ft.size > end_exclusive {
            continue;
        }
        if off > cursor {
            let gap = off - cursor;
            out.push_str(&format!("  char pad_{cursor:x}[{gap}];\n"));
        }
        if let Some(hint) = field_hints.get(&off) {
            out.push_str(&format!("  {} m_{off:x}; // serialize: {hint}\n", ft.cpp));
        } else {
            out.push_str(&format!("  {} m_{off:x};\n", ft.cpp));
        }
        assert_fields.push(off);
        cursor = off + ft.size;
    }
    cursor
}

fn emit_non_virtual_members(
    out: &mut String,
    unit_addrs: &BTreeSet<u64>,
    emitted_virtuals: &BTreeSet<u64>,
    member_sigs: &HashMap<u64, (&'static str, Vec<&'static str>)>,
) {
    for &addr in unit_addrs {
        if emitted_virtuals.contains(&addr) {
            continue;
        }
        let (ret, params) = &member_sigs[&addr];
        out.push_str(&format!(
            "  {ret} FUN_{addr:x}({});\n",
            format_param_list(params)
        ));
    }
}
