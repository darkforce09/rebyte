//! Lazily built per-object symbol, function-boundary, and jump-table indexes for [`ObjectFile`].

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use super::{CODE, ObjectFile};
use crate::engines::binary::call_sites::ParsedCodeView;

pub(super) struct SectionJumpTables {
    pub(super) tables: HashMap<usize, (u32, Vec<u32>)>,
    pub(super) sorted_offsets: Vec<u32>,
}

pub(super) struct ObjectIndex {
    pub(super) functions: Vec<(usize, usize)>,
    pub(super) all_functions: Vec<(usize, usize)>,
    pub(super) by_fn_name: HashMap<String, (usize, usize)>,
    pub(super) by_all_name: HashMap<String, (usize, usize)>,
    pub(super) by_fun_addr: HashMap<u64, (usize, usize)>,
    pub(super) fn_starts_by_section: Vec<Vec<u32>>,
    pub(super) all_fn_starts_by_section: Vec<Vec<u32>>,
    dollar_l_labels_by_section: Vec<Vec<(usize, u32)>>,
    jump_tables: Mutex<HashMap<usize, Arc<SectionJumpTables>>>,
}

#[derive(Default)]
pub(super) struct ObjectCache {
    pub(super) index: OnceLock<ObjectIndex>,
    pub(super) codeview: OnceLock<ParsedCodeView>,
}

impl fmt::Debug for ObjectCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ObjectCache { .. }")
    }
}

impl ObjectIndex {
    pub(super) fn build(obj: &ObjectFile) -> Self {
        let section_count = obj.sections.len();
        let mut functions = Vec::new();
        let mut all_functions = Vec::new();
        let mut by_fn_name = HashMap::new();
        let mut by_all_name = HashMap::new();
        let mut by_fun_addr = HashMap::new();
        let mut fn_starts_by_section = vec![Vec::new(); section_count];
        let mut all_fn_starts_by_section = vec![Vec::new(); section_count];
        let mut dollar_l_labels_by_section = vec![Vec::new(); section_count];

        for (index, slot) in obj.symbols.iter().enumerate() {
            let Some(symbol) = slot.as_ref() else {
                continue;
            };
            if symbol.section <= 0 {
                continue;
            }
            let section = (symbol.section - 1) as usize;
            let Some(sec) = obj.sections.get(section) else {
                continue;
            };
            if symbol.storage == 3 && symbol.kind == 0 && symbol.name.starts_with("$L") {
                dollar_l_labels_by_section[section].push((index, symbol.value));
            }
            if sec.flags & CODE == 0 {
                continue;
            }
            if symbol.kind == 0x20 && symbol.storage == 2 {
                functions.push((index, section));
                by_fn_name
                    .entry(symbol.name.clone())
                    .or_insert((index, section));
                index_fun_addrs(&symbol.name, (index, section), &mut by_fun_addr);
                fn_starts_by_section[section].push(symbol.value);
            }
            if matches!(symbol.storage, 2 | 3)
                && !symbol.name.starts_with('.')
                && !symbol.name.starts_with('$')
                && (symbol.kind == 0x20 || symbol.kind == 0)
            {
                all_functions.push((index, section));
                by_all_name
                    .entry(symbol.name.clone())
                    .or_insert((index, section));
                all_fn_starts_by_section[section].push(symbol.value);
            }
        }

        for starts in &mut fn_starts_by_section {
            starts.sort_unstable();
            starts.dedup();
        }
        for starts in &mut all_fn_starts_by_section {
            starts.sort_unstable();
            starts.dedup();
        }

        Self {
            functions,
            all_functions,
            by_fn_name,
            by_all_name,
            by_fun_addr,
            fn_starts_by_section,
            all_fn_starts_by_section,
            dollar_l_labels_by_section,
            jump_tables: Mutex::new(HashMap::new()),
        }
    }

    pub(super) fn jump_tables_for(
        &self,
        obj: &ObjectFile,
        section: usize,
    ) -> Arc<SectionJumpTables> {
        if let Some(hit) = self
            .jump_tables
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&section)
            .cloned()
        {
            return hit;
        }
        let computed = Arc::new(self.compute_jump_tables(obj, section));
        let mut guard = self.jump_tables.lock().unwrap_or_else(|e| e.into_inner());
        guard.entry(section).or_insert(computed).clone()
    }

    fn compute_jump_tables(&self, obj: &ObjectFile, section: usize) -> SectionJumpTables {
        let mut tables = HashMap::new();
        let Some(sec) = obj.sections.get(section) else {
            return SectionJumpTables {
                tables,
                sorted_offsets: Vec::new(),
            };
        };
        let Some(labels) = self.dollar_l_labels_by_section.get(section) else {
            return SectionJumpTables {
                tables,
                sorted_offsets: Vec::new(),
            };
        };
        if labels.is_empty() {
            return SectionJumpTables {
                tables,
                sorted_offsets: Vec::new(),
            };
        }
        let target_sec = (section + 1) as i16;
        let mut rva_targets: HashMap<u32, u32> = HashMap::new();
        for reloc in &sec.relocs {
            if reloc.kind != 3 {
                continue;
            }
            let Some(sym) = obj
                .symbols
                .get(reloc.symbol as usize)
                .and_then(Option::as_ref)
            else {
                continue;
            };
            if sym.section != target_sec || !matches!(sym.storage, 3 | 6) {
                continue;
            }
            let off = reloc.offset as usize;
            let addend = sec
                .data
                .get(off..off + 4)
                .and_then(|b| b.try_into().ok())
                .map(i32::from_le_bytes)
                .unwrap_or(0);
            rva_targets.insert(reloc.offset, sym.value.wrapping_add(addend as u32));
        }
        if rva_targets.is_empty() {
            return SectionJumpTables {
                tables,
                sorted_offsets: Vec::new(),
            };
        }
        let mut sorted_offsets = Vec::new();
        for &(sym_idx, sym_value) in labels {
            let mut off = sym_value;
            let mut entries = Vec::new();
            while let Some(&target_off) = rva_targets.get(&off) {
                entries.push(target_off);
                off = off.saturating_add(4);
            }
            if entries.len() >= 2 {
                sorted_offsets.push(sym_value);
                tables.insert(sym_idx, (sym_value, entries));
            }
        }
        sorted_offsets.sort_unstable();
        sorted_offsets.dedup();
        SectionJumpTables {
            tables,
            sorted_offsets,
        }
    }
}

/// Returns the smallest element strictly greater than `value` in a sorted slice.
pub(super) fn next_after(sorted: &[u32], value: u32) -> Option<u32> {
    let idx = sorted.partition_point(|&off| off <= value);
    sorted.get(idx).copied()
}

fn index_fun_addrs(name: &str, slot: (usize, usize), out: &mut HashMap<u64, (usize, usize)>) {
    let bytes = name.as_bytes();
    let mut i = 0;
    while i + 5 <= bytes.len() {
        if bytes[i..i + 4].eq_ignore_ascii_case(b"fun_") {
            let start = i + 4;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                end += 1;
            }
            if end > start {
                let hex = &name[start..end];
                let len = hex.len();
                if len <= 16
                    && (len == 1 || !hex.starts_with('0'))
                    && let Ok(addr) = u64::from_str_radix(hex, 16)
                {
                    out.entry(addr).or_insert(slot);
                }
                if len > 9
                    && hex.starts_with("14")
                    && let Ok(addr) = u64::from_str_radix(&hex[..9], 16)
                {
                    out.entry(addr).or_insert(slot);
                }
            }
            i = start;
            continue;
        }
        i += 1;
    }
}
