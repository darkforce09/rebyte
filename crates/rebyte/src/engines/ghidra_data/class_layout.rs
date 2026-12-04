//! RTTI inheritance chains, vftable summaries, constructor pseudo-C, and C++ class identifiers.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use super::database_access::{DbStamp, db_stamp, pseudo_c_batch, with_ghidra_db};
use super::vtable_index::cached_ghidra_vtables_for_class;
use rebyte_core::number_text::head;
use rebyte_core::{db_access as store, units as recipe, workspace as paths};

/// Formats a class's RTTI inheritance chain and vftables, cached for the 32 most recent classes.
pub fn class_layout(name: &str, relevant: &BTreeSet<u64>) -> Result<String, crate::Error> {
    static CACHE: OnceLock<Mutex<LayoutCache>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        Mutex::new(LayoutCache {
            entries: HashMap::new(),
            order: Vec::new(),
        })
    });
    let key = layout_key(name, relevant);
    if let Ok(guard) = cache.lock()
        && let Some(hit) = guard.entries.get(&key)
    {
        return Ok(hit.clone());
    }
    let root = paths::root()?;
    let ghidra_db = store::export_db_path_for(&root);
    let text = class_layout_in(&ghidra_db, name, relevant)?;
    if let Ok(mut guard) = cache.lock() {
        if !guard.entries.contains_key(&key) {
            guard.order.push(key.clone());
            while guard.order.len() > 32 {
                let oldest = guard.order.remove(0);
                guard.entries.remove(&oldest);
            }
        }
        guard.entries.insert(key, text.clone());
    }
    Ok(text)
}

struct LayoutCache {
    entries: HashMap<String, String>,
    order: Vec<String>,
}

/// One vftable's `((rva, this_offset), [(slot, address, function)])` rows.
pub(crate) type VtableGroup = ((String, String), Vec<(u64, u64, String)>);

/// Process-cached per-class vftable groups and RTTI inheritance graph loaded from `ghidra.db`.
pub(crate) struct GhidraLayoutIndex {
    pub(crate) vtables_by_class: HashMap<String, Vec<VtableGroup>>,
    /// `class_name -> direct base class names` parsed from `ghidra.rtti_classes.direct_bases`.
    pub(crate) direct_bases: HashMap<String, Vec<String>>,
    /// `(class_name, this_offset) -> max slot count` across that class's emitted vtables.
    vtable_slot_counts: HashMap<(String, u64), u64>,
}

/// Splits a comma-separated C++ `direct_bases` list while respecting nested `<...>` template args.
pub(crate) fn parse_direct_bases(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in raw.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let item = raw[start..idx].trim();
                if !item.is_empty() {
                    out.push(item.to_string());
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    let tail = raw[start..].trim();
    if !tail.is_empty() {
        out.push(tail.to_string());
    }
    out
}

fn is_universal_root_base(name: &str) -> bool {
    name.starts_with("BaseRefCount<")
        || name.starts_with("RefCountBaseT<")
        || name == "RefCount"
        || name == "RemoveLLinks"
        || name.starts_with("RemoveSoftLinks<")
        || name == "NoCopy"
}

impl GhidraLayoutIndex {
    fn has_any_vtable_at(&self, class_name: &str, this_offset: u64) -> bool {
        self.vtable_slot_counts
            .contains_key(&(class_name.to_string(), this_offset))
    }

    /// Walks up the RTTI primary inheritance chain of `class_name` to identify the oldest ancestor
    /// whose emitted vtable at `this_offset` already contains `slot`.
    pub(crate) fn slot_defining_class(
        &self,
        class_name: &str,
        this_offset: u64,
        slot: u64,
    ) -> String {
        let mut defining = class_name;
        let mut current = class_name;
        let mut visited = HashSet::from([class_name]);
        while let Some(bases) = self.direct_bases.get(current) {
            // MSVC places the first polymorphic direct base at `this_offset == 0`; secondary
            // vtables at `this_offset > 0` are inherited along the base that already owns that
            // exact `this_offset`.
            let next = bases
                .iter()
                .find(|base| self.has_any_vtable_at(base.as_str(), this_offset))
                .or_else(|| bases.first());
            let Some(base) = next else {
                break;
            };
            if !visited.insert(base.as_str()) {
                break;
            }
            if let Some(&len) = self.vtable_slot_counts.get(&(base.clone(), this_offset)) {
                if slot < len {
                    defining = base.as_str();
                } else {
                    break;
                }
            }
            current = base.as_str();
        }
        defining.to_string()
    }

    fn ancestor_distances<'a>(
        &'a self,
        start: &'a str,
        max_depth: usize,
    ) -> HashMap<&'a str, usize> {
        let mut dists = HashMap::from([(start, 0usize)]);
        let mut frontier = vec![(start, 0usize)];
        while let Some((cls, d)) = frontier.pop() {
            if d >= max_depth {
                continue;
            }
            if let Some(bases) = self.direct_bases.get(cls) {
                for base in bases {
                    let next_d = d + 1;
                    let update = dists.get(base.as_str()).is_none_or(|&prev| next_d < prev);
                    if update {
                        dists.insert(base.as_str(), next_d);
                        frontier.push((base.as_str(), next_d));
                    }
                }
            }
        }
        dists
    }

    /// Returns the shortest RTTI inheritance distance when `target_class` and `candidate_class`
    /// are close enough in the same hierarchy to serve as vtable-slot sibling exemplars, rejecting
    /// unrelated classes and distant cousins sharing only a universal root like `BaseRefCount<1>`.
    pub(crate) fn exemplar_lineage_distance(
        &self,
        target_class: &str,
        candidate_class: &str,
    ) -> Option<usize> {
        if target_class == candidate_class {
            return Some(0);
        }
        let target_anc = self.ancestor_distances(target_class, 3);
        let cand_anc = self.ancestor_distances(candidate_class, 3);
        let mut best: Option<usize> = None;
        for (&anc, &dt) in &target_anc {
            let Some(&dc) = cand_anc.get(anc) else {
                continue;
            };
            let allowed = if is_universal_root_base(anc) {
                dt <= 1 && dc <= 1
            } else {
                dt <= 2 && dc <= 2
            };
            if !allowed {
                continue;
            }
            let total = dt + dc;
            if best.is_none_or(|prev| total < prev) {
                best = Some(total);
            }
        }
        best
    }
}

type RttiTreeLines = Vec<(usize, String)>;

fn load_rtti_tree(ghidra_db: &Path) -> Result<Arc<RttiTreeLines>, crate::Error> {
    static CACHE: OnceLock<Mutex<HashMap<DbStamp, Arc<RttiTreeLines>>>> = OnceLock::new();
    let stamp = db_stamp(ghidra_db)?;
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&stamp)
        .cloned()
    {
        return Ok(hit);
    }
    let lines: RttiTreeLines = with_ghidra_db(ghidra_db, |db| {
        Ok(db
            .ghidra()
            .rtti_tree()?
            .into_iter()
            .map(|row| (row.indent as usize, row.text))
            .collect())
    })?;
    let loaded = Arc::new(lines);
    let mut guard = cache.lock().unwrap_or_else(|error| error.into_inner());
    guard.retain(|key, _| key.0 != stamp.0 || *key == stamp);
    Ok(guard.entry(stamp).or_insert(loaded).clone())
}

/// Loads and caches the full per-class vftable group map for `ghidra_db`.
pub(crate) fn load_ghidra_layout_index(
    ghidra_db: &Path,
) -> Result<Arc<GhidraLayoutIndex>, crate::Error> {
    static INDEX: OnceLock<Mutex<HashMap<DbStamp, Arc<GhidraLayoutIndex>>>> = OnceLock::new();
    let stamp = db_stamp(ghidra_db)?;
    let cache = INDEX.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&stamp)
        .cloned()
    {
        return Ok(hit);
    }
    let (rows, rtti_rows) = with_ghidra_db(ghidra_db, |db| {
        Ok((
            db.ghidra().all_vtables()?,
            db.ghidra().all_rtti_direct_bases()?,
        ))
    })?;
    let mut vtables_by_class: HashMap<String, Vec<VtableGroup>> = HashMap::new();
    let mut vtable_slot_counts: HashMap<(String, u64), u64> = HashMap::new();
    for vt in rows {
        let slot_count = vt.slots.iter().map(|s| s.slot + 1).max().unwrap_or(0);
        vtable_slot_counts
            .entry((vt.class_name.clone(), vt.this_offset))
            .and_modify(|prev| *prev = (*prev).max(slot_count))
            .or_insert(slot_count);
        let group_key = (
            format!("{:#x}", vt.vftable_rva),
            format!("{:#x}", vt.this_offset),
        );
        let entries: Vec<(u64, u64, String)> = vt
            .slots
            .into_iter()
            .map(|s| (s.slot, s.function_va, s.function))
            .collect();
        vtables_by_class
            .entry(vt.class_name)
            .or_default()
            .push((group_key, entries));
    }
    let mut direct_bases: HashMap<String, Vec<String>> = HashMap::with_capacity(rtti_rows.len());
    for (class_name, bases_raw) in rtti_rows {
        let parsed = parse_direct_bases(&bases_raw);
        if !parsed.is_empty() {
            direct_bases.insert(class_name, parsed);
        }
    }
    let loaded = Arc::new(GhidraLayoutIndex {
        vtables_by_class,
        direct_bases,
        vtable_slot_counts,
    });
    let mut guard = cache.lock().unwrap_or_else(|error| error.into_inner());
    guard.retain(|key, _| key.0 != stamp.0 || *key == stamp);
    Ok(guard.entry(stamp).or_insert(loaded).clone())
}

fn layout_key(name: &str, relevant: &BTreeSet<u64>) -> String {
    format!("{name}\0{relevant:?}")
}

/// Formats a class's RTTI inheritance chain and vftables from an explicit Ghidra database path.
pub fn class_layout_in(
    ghidra_db: &Path,
    name: &str,
    relevant: &BTreeSet<u64>,
) -> Result<String, crate::Error> {
    let lines = load_rtti_tree(ghidra_db)?;
    let mut chain: Vec<String> = Vec::new();
    for (idx, (line_indent, line)) in lines.iter().enumerate() {
        if !rtti_line_matches(line, name) {
            continue;
        }
        let mut indent = *line_indent;
        chain.push(line.clone());
        for above in (0..idx).rev() {
            let (depth, ref text) = lines[above];
            if !text.is_empty() && depth < indent {
                chain.push(text.clone());
                indent = depth;
            }
            if indent == 0 {
                break;
            }
        }
        break;
    }
    let tables = cached_ghidra_vtables_for_class(ghidra_db, name)?;
    let mut text = format!(
        "Inheritance, this class first, then each ancestor (from the game's RTTI):\n{}",
        if chain.is_empty() {
            "- (no RTTI)".to_string()
        } else {
            chain
                .iter()
                .map(|c| format!("- {}", head(c, 200)))
                .collect::<Vec<_>>()
                .join("\n")
        }
    );
    let class_prefix = format!("{name}::");
    for vt in tables.iter() {
        let mut shown = Vec::new();
        for s in &vt.slots {
            if s.slot < 90
                || s.function.starts_with(&class_prefix)
                || relevant.contains(&s.function_va)
            {
                shown.push(format!(
                    "  slot {} (+{:#x}): {:#x} {}",
                    s.slot,
                    s.slot * 8,
                    s.function_va,
                    s.function
                ));
                if shown.len() == 140 {
                    break;
                }
            }
        }
        let table_va = rebyte_core::project::active().target.image_base + vt.vftable_rva;
        text += &format!(
            "\n\nvftable at {table_va:#x}, for the sub-object at offset {:#x} ({} total slots):\n{}",
            vt.this_offset,
            vt.slots.len(),
            shown.join("\n")
        );
    }
    Ok(text)
}

/// Checks whether an RTTI tree line matches `^\s*<name>(\s+\[|$)`.
pub(super) fn rtti_line_matches(line: &str, name: &str) -> bool {
    let trimmed = line.trim_start();
    if !trimmed.starts_with(name) {
        return false;
    }
    let rest = &trimmed[name.len()..];
    if rest.is_empty() {
        return true;
    }
    rest.starts_with(|c: char| c.is_whitespace()) && rest.trim_start().starts_with('[')
}

/// Collects pseudo-C of a unit's constructors and destructor (bodies writing `vftable;`), smallest first.
pub fn constructors(unit: &recipe::UnitFile, limit: usize) -> Result<String, crate::Error> {
    let mut rows: Vec<&recipe::UnitFunction> = unit.rows.iter().collect();
    rows.sort_by_key(|row| row.bytes);
    let addrs: Vec<u64> = rows.iter().map(|row| row.address).collect();
    let pseudos = pseudo_c_batch(&addrs)?;
    let mut bodies = Vec::new();
    for row in rows {
        if let Some(body) = pseudos.get(&row.address)
            && body.contains("vftable;")
        {
            bodies.push(body.as_str());
        }
    }
    let joined = bodies.join("\n\n");
    if joined.is_empty() {
        return Ok("(none found)".to_string());
    }
    Ok(head(&joined, limit * 80).to_string())
}

/// Returns the bare class identifier after the last `::` when it is a plain C++ identifier.
pub fn identifier(name: &str) -> String {
    let last = name.rsplit("::").next().unwrap_or("");
    if !last.is_empty()
        && last
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && last.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        last.to_string()
    } else {
        String::new()
    }
}
