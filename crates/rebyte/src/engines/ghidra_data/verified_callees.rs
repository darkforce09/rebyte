//! Live in-memory index of verified C++ function signatures, compact bodies, and vtable-slot
//! sibling exemplars scanned from `/engine/src/` and updated incrementally on every accept.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use super::class_layout::{GhidraLayoutIndex, load_ghidra_layout_index};
use super::database_access::ghidra_functions;
use rebyte_core::number_text::head;
use rebyte_core::source_sections::parse_cpp_sections;
use rebyte_core::{db_access as store, units as recipe, workspace as paths};
use rebyte_storage::CanonicalSignatureRecord;

/// Maximum original byte size for which a callee's verified C++ body is cached inline.
const MAX_VERIFIED_BODY_BYTES: u64 = 220;
/// Maximum character length of a cached compact callee C++ body.
const MAX_VERIFIED_BODY_CHARS: usize = 480;

/// Verified C++ metadata for one already-accepted engine function.
#[derive(Debug, Clone)]
pub struct VerifiedCallee {
    pub address: u64,
    pub area: String,
    pub unit_name: String,
    pub size: u64,
    /// Exact C++ function signature (e.g., `void FUN_140141280(void* table, const char** key)`).
    pub cpp_signature: String,
    /// Ready-to-paste `extern` declaration for free functions (or `None` for class members).
    pub extern_decl: Option<String>,
    pub is_member: bool,
    pub owner_class: Option<String>,
    /// Compact verified C++ body for small callees (`<= 220 B`), helping callers match ABI/inlining.
    pub compact_body: Option<String>,
    /// Deterministic 1-line semantic summary (`<= 120` chars) emitted when full body is omitted.
    pub one_line_summary: String,
}

/// One virtual-table slot ownership record `(owner_class, defining_class, this_offset, slot)`.
type ScopedVtableSlot = (String, String, u64, u64);

#[derive(Default)]
pub(super) struct VerifiedCalleeIndex {
    by_addr: HashMap<u64, VerifiedCallee>,
    /// `(defining_class, this_offset, slot)` -> verified `(owner_class, address)` overrides.
    by_vtable_slot: HashMap<(String, u64, u64), Vec<(String, u64)>>,
    /// `function_va` -> scoped vtable slots `(owner_class, defining_class, this_offset, slot)`.
    addr_to_slots: HashMap<u64, Vec<ScopedVtableSlot>>,
    layout: Option<Arc<GhidraLayoutIndex>>,
}

impl VerifiedCalleeIndex {
    pub(super) fn with_layout(layout: Arc<GhidraLayoutIndex>) -> Self {
        let mut idx = Self {
            layout: Some(Arc::clone(&layout)),
            ..Self::default()
        };
        let mut class_names: Vec<&String> = layout.vtables_by_class.keys().collect();
        class_names.sort();
        for class_name in class_names {
            let Some(groups) = layout.vtables_by_class.get(class_name) else {
                continue;
            };
            for ((_, off_hex), slots) in groups {
                let off = u64::from_str_radix(off_hex.strip_prefix("0x").unwrap_or(off_hex), 16)
                    .unwrap_or(0);
                for &(slot, va, _) in slots {
                    let defining = layout.slot_defining_class(class_name, off, slot);
                    let entry = (class_name.clone(), defining, off, slot);
                    let list = idx.addr_to_slots.entry(va).or_default();
                    if !list.contains(&entry) {
                        list.push(entry);
                    }
                }
            }
        }
        idx
    }

    pub(super) fn insert(&mut self, entry: VerifiedCallee) {
        let addr = entry.address;
        if let Some(slots) = self.addr_to_slots.get(&addr) {
            for (owner_class, defining, off, slot) in slots {
                let bucket = self
                    .by_vtable_slot
                    .entry((defining.clone(), *off, *slot))
                    .or_default();
                let item = (owner_class.clone(), addr);
                if !bucket.contains(&item) {
                    bucket.push(item);
                }
            }
        }
        self.by_addr.insert(addr, entry);
    }

    pub(super) fn exemplars_for(&self, target_address: u64, limit: usize) -> Vec<VerifiedCallee> {
        if limit == 0 {
            return Vec::new();
        }
        let Some(layout) = self.layout.as_deref() else {
            return Vec::new();
        };
        let Some(target_slots) = self.addr_to_slots.get(&target_address) else {
            return Vec::new();
        };
        let mut ranked: Vec<(usize, u64)> = Vec::new();
        for (target_owner, defining, off, slot) in target_slots {
            let Some(candidates) = self.by_vtable_slot.get(&(defining.clone(), *off, *slot)) else {
                continue;
            };
            for (cand_owner, va) in candidates {
                if *va == target_address {
                    continue;
                }
                let Some(dist) = layout.exemplar_lineage_distance(target_owner, cand_owner) else {
                    continue;
                };
                ranked.push((dist, *va));
            }
        }
        ranked.sort_unstable();
        let mut out = Vec::new();
        let mut seen_units = HashSet::new();
        for (_, va) in ranked {
            let Some(entry) = self.by_addr.get(&va) else {
                continue;
            };
            if entry.compact_body.is_none() {
                continue;
            }
            if !seen_units.insert(entry.unit_name.clone()) {
                continue;
            }
            out.push(entry.clone());
            if out.len() >= limit {
                break;
            }
        }
        out
    }

    fn build_from_repo(root: &Path) -> Self {
        let ghidra_db = store::export_db_path_for(root);
        let mut idx = match load_ghidra_layout_index(&ghidra_db) {
            Ok(layout) => Self::with_layout(layout),
            Err(_) => Self::default(),
        };
        let Ok(units) = recipe::units(None) else {
            return idx;
        };
        let export_map = ghidra_functions().ok();
        let mut file_cache: HashMap<String, HashMap<u64, String>> = HashMap::new();
        let mut canonical_rows: Vec<CanonicalSignatureRecord> = Vec::new();
        let now = store::unix_now();
        for unit in units {
            if unit.area == "battleye" {
                continue;
            }
            for row in &unit.rows {
                if !matches!(
                    row.state,
                    recipe::FunctionState::Identical
                        | recipe::FunctionState::Equivalent
                        | recipe::FunctionState::Generated
                        | recipe::FunctionState::Library
                ) || row.source.is_empty()
                {
                    continue;
                }
                let sections = file_cache.entry(row.source.clone()).or_insert_with(|| {
                    let path = paths::resolve_engine_path(root, &row.source);
                    let Ok(text) = std::fs::read_to_string(&path) else {
                        return HashMap::new();
                    };
                    parse_cpp_sections(&text).into_iter().collect()
                });
                let Some(cpp_code) = sections.get(&row.address) else {
                    continue;
                };
                let size = export_map
                    .as_ref()
                    .and_then(|m| m.get(&row.address))
                    .map(|g| g.bytes)
                    .unwrap_or(row.bytes);
                if let Some(entry) =
                    build_verified_callee(row.address, &unit.area, &unit.name, size, cpp_code)
                {
                    canonical_rows.push(to_canonical_record(&entry, &row.source, now));
                    idx.insert(entry);
                }
            }
        }
        if !canonical_rows.is_empty() && store::worktree_for(root) == "main" {
            let _ = store::write_db(root, move |db, _| {
                db.canonical_signatures().replace_all(&canonical_rows)
            });
        }
        idx
    }
}

fn to_canonical_record(
    entry: &VerifiedCallee,
    source_file: &str,
    updated_at: i64,
) -> CanonicalSignatureRecord {
    CanonicalSignatureRecord {
        address: entry.address,
        area: entry.area.clone(),
        unit_name: entry.unit_name.clone(),
        size: entry.size,
        cpp_signature: entry.cpp_signature.clone(),
        extern_decl: entry.extern_decl.clone(),
        is_member: entry.is_member,
        owner_class: entry.owner_class.clone().unwrap_or_default(),
        source_file: source_file.to_string(),
        one_line_summary: entry.one_line_summary.clone(),
        updated_at,
    }
}

const MAX_CACHED_CHECKOUTS: usize = 3;
type CalleeCacheMap = HashMap<PathBuf, (u64, Arc<RwLock<VerifiedCalleeIndex>>)>;

static VERIFIED_CALLEES: OnceLock<Mutex<CalleeCacheMap>> = OnceLock::new();
static VERIFIED_CALLEES_TICK: AtomicU64 = AtomicU64::new(0);

fn checkout_key() -> Option<PathBuf> {
    paths::root().ok().map(|r| paths::resolve_path(&r))
}

fn global_index() -> Arc<RwLock<VerifiedCalleeIndex>> {
    let Some(key) = checkout_key() else {
        return Arc::new(RwLock::new(VerifiedCalleeIndex::default()));
    };
    let map = VERIFIED_CALLEES.get_or_init(|| Mutex::new(HashMap::new()));
    let tick = VERIFIED_CALLEES_TICK.fetch_add(1, Ordering::Relaxed);
    {
        let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((last, idx)) = guard.get_mut(&key) {
            *last = tick;
            return Arc::clone(idx);
        }
    }
    let built = Arc::new(RwLock::new(VerifiedCalleeIndex::build_from_repo(&key)));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((last, idx)) = guard.get_mut(&key) {
        *last = tick;
        return Arc::clone(idx);
    }
    while guard.len() >= MAX_CACHED_CHECKOUTS {
        let Some(oldest) = guard
            .iter()
            .min_by_key(|(_, (t, _))| *t)
            .map(|(k, _)| k.clone())
        else {
            break;
        };
        guard.remove(&oldest);
    }
    guard.insert(key, (tick, Arc::clone(&built)));
    built
}

/// Warms the checkout-scoped verified C++ callee index sequentially before parallel workers start.
pub fn warm_verified_callees() {
    let _ = global_index();
}

/// Looks up an already-verified C++ callee signature and optional compact body by virtual address.
pub fn lookup_verified_callee(address: u64) -> Option<VerifiedCallee> {
    let idx = global_index();
    let guard = idx.read().ok()?;
    guard.by_addr.get(&address).cloned()
}

/// Records or updates one newly accepted function in the active checkout's live verified-callee index.
pub fn record_verified_callee(
    address: u64,
    area: &str,
    unit_name: &str,
    size: u64,
    cpp_code: &str,
) {
    let Some(key) = checkout_key() else {
        return;
    };
    let Some(map) = VERIFIED_CALLEES.get() else {
        return;
    };
    let lock = {
        let guard = map.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(&key).map(|(_, idx)| Arc::clone(idx))
    };
    let Some(lock) = lock else {
        return;
    };
    let Some(entry) = build_verified_callee(address, area, unit_name, size, cpp_code) else {
        return;
    };
    if store::worktree_for(&key) == "main" {
        let rec = to_canonical_record(&entry, "", store::unix_now());
        let _ = store::write_db(&key, move |db, _| db.canonical_signatures().upsert(&rec));
    }
    if let Ok(mut guard) = lock.write() {
        guard.insert(entry);
    }
}

/// Returns up to `limit` verified sibling/ancestor implementations of the same RTTI-scoped virtual
/// table slot as `target_address` (excluding `target_address` itself), prioritizing closest lineage.
pub fn verified_vtable_slot_exemplars(target_address: u64, limit: usize) -> Vec<VerifiedCallee> {
    let idx = global_index();
    let Ok(guard) = idx.read() else {
        return Vec::new();
    };
    guard.exemplars_for(target_address, limit)
}

/// Parses a verified function's signature, ownership, and optional compact body from its C++ block.
pub fn build_verified_callee(
    address: u64,
    area: &str,
    unit_name: &str,
    size: u64,
    cpp_code: &str,
) -> Option<VerifiedCallee> {
    let sig = extract_cpp_signature(cpp_code, address)?;
    let needle = format!("FUN_{address:x}");
    let (is_member, owner_class) = detect_owner(&sig, &needle);
    let extern_decl = if is_member {
        None
    } else {
        Some(format!("extern {sig};"))
    };
    let compact_body = if size <= MAX_VERIFIED_BODY_BYTES {
        let trimmed = cpp_code.trim();
        if !trimmed.is_empty() {
            Some(if trimmed.chars().count() > MAX_VERIFIED_BODY_CHARS {
                format!("{}\n// ...", head(trimmed, MAX_VERIFIED_BODY_CHARS))
            } else {
                trimmed.to_string()
            })
        } else {
            None
        }
    } else {
        None
    };
    let one_line_summary = super::callee_summary::summarize_verified_body(&sig, cpp_code, address);
    Some(VerifiedCallee {
        address,
        area: area.to_string(),
        unit_name: unit_name.to_string(),
        size,
        cpp_signature: sig,
        extern_decl,
        is_member,
        owner_class,
        compact_body,
        one_line_summary,
    })
}

fn detect_owner(sig: &str, needle: &str) -> (bool, Option<String>) {
    let Some(pos) = sig.find(needle) else {
        return (false, None);
    };
    let before = sig[..pos].trim_end();
    let Some(prefix) = before.strip_suffix("::") else {
        return (false, None);
    };
    let owner = prefix
        .split_whitespace()
        .last()
        .unwrap_or("")
        .trim_start_matches(['*', '&']);
    if owner.is_empty() {
        (true, None)
    } else {
        (true, Some(owner.to_string()))
    }
}

/// Extracts the clean C++ signature defining `FUN_<address>` from an accepted `.cpp` section.
pub fn extract_cpp_signature(cpp_code: &str, address: u64) -> Option<String> {
    let needle = format!("FUN_{address:x}");
    let lines: Vec<&str> = cpp_code.lines().collect();
    let mut brace_depth = 0i32;
    let mut def_line = None;
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") || trimmed.starts_with('#') {
            continue;
        }
        if brace_depth == 0
            && !trimmed.starts_with("extern ")
            && !trimmed.ends_with(';')
            && contains_fun_call_head(trimmed, &needle)
        {
            def_line = Some(idx);
            break;
        }
        let opens = trimmed.bytes().filter(|&b| b == b'{').count() as i32;
        let closes = trimmed.bytes().filter(|&b| b == b'}').count() as i32;
        brace_depth = (brace_depth + opens - closes).max(0);
    }
    let idx = def_line?;
    let mut start = idx;
    for prev in (0..idx).rev() {
        let pt = lines[prev].trim();
        if pt.is_empty()
            || pt.starts_with("//")
            || pt.starts_with('#')
            || pt.ends_with(';')
            || pt.ends_with('{')
            || pt.ends_with('}')
        {
            break;
        }
        start = prev;
    }
    let mut joined = String::new();
    for line in &lines[start..] {
        if !joined.is_empty() {
            joined.push(' ');
        }
        if let Some((before_brace, _)) = line.split_once('{') {
            joined.push_str(before_brace.trim());
            break;
        }
        joined.push_str(line.trim());
        if joined.len() > 600 {
            break;
        }
    }
    let cleaned = joined
        .replace("__declspec(noinline)", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let cleaned = cleaned.trim_end_matches(';').trim();
    if cleaned.contains(&needle) && cleaned.contains('(') && cleaned.contains(')') {
        Some(cleaned.to_string())
    } else {
        None
    }
}

fn contains_fun_call_head(line: &str, needle: &str) -> bool {
    let bytes = line.as_bytes();
    let mut from = 0;
    while let Some(rel) = line[from..].find(needle) {
        let pos = from + rel;
        let end = pos + needle.len();
        let before_ok =
            pos == 0 || !(bytes[pos - 1].is_ascii_alphanumeric() || bytes[pos - 1] == b'_');
        let after_ok = line[end..].trim_start().starts_with('(');
        if before_ok && after_ok {
            return true;
        }
        from = end;
    }
    false
}
