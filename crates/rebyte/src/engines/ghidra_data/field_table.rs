//! Scans Ghidra pseudo-C for `this + offset` and `param_N + offset` field accesses.

use std::collections::{BTreeMap, BTreeSet};

use super::class_layout::class_layout;
use super::database_access::pseudo_c_batch;
use rebyte_core::units as recipe;

/// Formats every offset from `this` or `param_N` accessed by `unit`'s functions.
pub fn field_table(unit: &recipe::UnitFile) -> Result<String, crate::Error> {
    let addrs: Vec<u64> = unit.rows.iter().map(|row| row.address).collect();
    let batch = pseudo_c_batch(&addrs)?;
    let mut pseudos = Vec::with_capacity(unit.rows.len());
    for row in &unit.rows {
        pseudos.push(
            batch
                .get(&row.address)
                .cloned()
                .unwrap_or_else(|| "(no pseudo-C)".to_string()),
        );
    }
    let layout = if unit.free() {
        String::new()
    } else {
        class_layout(&unit.name, &BTreeSet::new())?
    };
    Ok(field_table_for(unit.free(), &pseudos, &layout))
}

/// Known `Object`/`Entity`/`EntityAI` field offsets annotated in field tables.
/// Sorted strictly ascending by offset for `binary_search_by_key`.
pub const KNOWN_ENTITY_FIELDS: [(u64, &str); 26] = [
    (0xa4, "int (Object::visitorId)"),
    (0xa8, "int (Object::objectId)"),
    (0xc8, "void* (Object::shape)"),
    (0xd0, "void* (Object::visualState)"),
    (0xf0, "float* (Object::damageBlock)"),
    (0x158, "bool (Entity::stateByte)"),
    (0x159, "unsigned char (Object::kind)"),
    (0x168, "int (Object::objectFlags)"),
    (0x170, "EntityType* (ObjectTyped::type)"),
    (0x178, "EntityType* (Entity::altType)"),
    (0x184, "float (Entity::stepOffset)"),
    (0x1b4, "int (Entity::stateStamp)"),
    (0x1bc, "float (Entity::simulationPrecision)"),
    (0x1c4, "float (Entity::accumulatedTime)"),
    (0x1cc, "unsigned char (Entity::simulationImportance)"),
    (0x1cd, "unsigned char (Entity::simulationFlags)"),
    (0x218, "void* (Entity::ambient)"),
    (0x260, "AutoArray<float> (Entity::hitDamage)"),
    (0x2c0, "Vector3 (Entity::angularVelocity)"),
    (0x2cc, "Vector3 (Entity::angularMomentum)"),
    (0x440, "float (Entity::mass)"),
    (0x444, "Vector3 (Entity::centreOfMass)"),
    (0x452, "unsigned char (Entity::entityFlags, bit 4 = local)"),
    (0x498, "int[2] (Entity::networkId)"),
    (0x5e4, "int (EntityAI::aiFlags)"),
    (0x5f0, "long long (EntityAI::subComponentHolder)"),
];

/// Builds a field-offset table from explicit pseudo-C bodies and RTTI class layout text.
pub fn field_table_for(free: bool, pseudos: &[String], layout: &str) -> String {
    let mut seen: BTreeMap<(String, u64), (BTreeSet<String>, u64)> = BTreeMap::new();
    for body in pseudos {
        for (base, at, kind) in field_accesses(body, free) {
            let entry = seen.entry((base, at)).or_insert((BTreeSet::new(), 0));
            entry.1 += 1;
            if !kind.is_empty() {
                entry.0.insert(kind);
            }
        }
    }
    let is_entity = !free
        && ["Object", "Entity", "EntityAI"]
            .iter()
            .any(|anc| layout.contains(anc));
    let mut lines = Vec::new();
    for ((base, at), (types, count)) in &seen {
        let prefix = if free {
            format!("{base} + {at:#x}")
        } else {
            format!("{at:#x}")
        };
        let hint = if is_entity
            && let Ok(idx) = KNOWN_ENTITY_FIELDS.binary_search_by_key(at, |&(off, _)| off)
        {
            format!(" [known: {}]", KNOWN_ENTITY_FIELDS[idx].1)
        } else {
            String::new()
        };
        let types = if types.is_empty() {
            "untyped".to_string()
        } else {
            types.iter().cloned().collect::<Vec<_>>().join(", ")
        };
        lines.push(format!("- {prefix}: {types} ({count}x){hint}"));
    }
    if lines.is_empty() {
        return "(none seen)".to_string();
    }
    lines.truncate(400);
    lines.join("\n")
}

/// Extracts `(base, offset, cast_type)` field accesses from a Ghidra pseudo-C body.
pub(crate) fn field_accesses(body: &str, free: bool) -> Vec<(String, u64, String)> {
    let bytes = body.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let Some(base) = field_base_at(body, at, free) else {
            at += 1;
            continue;
        };
        let after = at + base.len();
        if let Some((offset, end)) = field_offset_at(body, after, b'+') {
            found.push((base, offset, cast_kind_before(body, at)));
            at = end;
        } else if let Some((offset, end)) = field_offset_at(body, after, b'[') {
            found.push((base, offset, String::new()));
            at = end;
        } else {
            at += 1;
        }
    }
    found
}

fn field_base_at(body: &str, at: usize, free: bool) -> Option<String> {
    let bytes = body.as_bytes();
    if free {
        if bytes.get(at..at + 6) == Some(b"param_")
            && let Some(digit) = bytes.get(at + 6)
            && matches!(digit, b'1'..=b'4')
        {
            return Some(format!("param_{}", *digit as char));
        }
        return None;
    }
    if bytes.get(at..at + 4) == Some(b"this") {
        return Some("this".to_string());
    }
    None
}

/// Parses ` + OFF` or `[OFF]` after a base pointer, returning `(offset, end_index)`.
fn field_offset_at(body: &str, after: usize, sep: u8) -> Option<(u64, usize)> {
    let bytes = body.as_bytes();
    let mut at = after;
    if sep == b'+' {
        if bytes.get(at..at + 3) != Some(b" + ") {
            return None;
        }
        at += 3;
    } else {
        if bytes.get(at) != Some(&b'[') {
            return None;
        }
        at += 1;
    }
    let (offset, at) = field_number(body, at)?;
    let at = if sep == b'+' {
        if bytes.get(at) == Some(&b')') {
            at + 1
        } else {
            at
        }
    } else if bytes.get(at) == Some(&b']') {
        at + 1
    } else {
        return None;
    };
    Some((offset, at))
}

/// Parses a `0x<hex>` or decimal integer literal at `at`, returning `(value, end_index)`.
fn field_number(body: &str, at: usize) -> Option<(u64, usize)> {
    let bytes = body.as_bytes();
    if bytes.get(at..at + 2) == Some(b"0x") {
        let mut end = at + 2;
        while end < bytes.len() && matches!(bytes[end], b'0'..=b'9' | b'a'..=b'f') {
            end += 1;
        }
        if end > at + 2 {
            return u64::from_str_radix(&body[at + 2..end], 16)
                .ok()
                .map(|v| (v, end));
        }
    }
    let mut end = at;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end > at {
        return body[at..end].parse::<u64>().ok().map(|v| (v, end));
    }
    None
}

/// Extracts the cast type from an immediately preceding `*((TYPE *)(` expression, if present.
fn cast_kind_before(body: &str, base_at: usize) -> String {
    let pre = &body[..base_at];
    if let Some(without_opt) = pre.strip_suffix('(')
        && let Some(kind) = cast_before(without_opt)
    {
        return kind;
    }
    cast_before(pre).unwrap_or_default()
}

/// Extracts the type text when `without_opt` ends with `*(INNER*)(`.
fn cast_before(without_opt: &str) -> Option<String> {
    let without_cast_paren = without_opt.strip_suffix('(')?;
    let inner_full = without_cast_paren.strip_suffix("*)")?;
    let open = inner_full.rfind("*(")?;
    let inner = &inner_full[open + 2..];
    if inner.bytes().any(|b| b == b'(' || b == b')') {
        return None;
    }
    cast_kind(inner)
}

fn cast_kind(inner: &str) -> Option<String> {
    for end in 1..=inner.len() {
        if !inner.is_char_boundary(end) {
            continue;
        }
        let group = &inner[..end];
        let rest = &inner[end..];
        if !rest.is_empty() && rest != " " {
            continue;
        }
        let core = group.strip_suffix('*').unwrap_or(group);
        if core.is_empty() || group.len() - core.len() > 1 || core.contains('*') {
            continue;
        }
        if !core
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b' ')
        {
            continue;
        }
        return Some(group.to_string());
    }
    None
}
