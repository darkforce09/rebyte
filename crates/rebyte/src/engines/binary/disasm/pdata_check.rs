//! PE64 `.pdata` (`RUNTIME_FUNCTION`) boundary cross-check against Ghidra function spans.
//!
//! Flags functions whose PE64 unwind entry extends past Ghidra's recorded byte span (indicating
//! Ghidra truncated a function early) while cleanly recognizing normal multi-entry EH/split blocks,
//! and recovers the real code size of a function whose recorded size stops mid-code.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

use super::engine::{read_orig_bytes, with_engine};
use crate::engines::binary::orig_image::OrigImage;

/// One parsed PE64 `RUNTIME_FUNCTION` entry `(begin_va, end_va)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdataEntry {
    pub begin_va: u64,
    pub end_va: u64,
    /// Address of the entry's `UNWIND_INFO` record.
    pub unwind_va: u64,
}

fn load_pdata_cached(orig: &OrigImage) -> Arc<Vec<PdataEntry>> {
    static CACHE: OnceLock<RwLock<HashMap<u64, Arc<Vec<PdataEntry>>>>> = OnceLock::new();
    let map = CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some(hit) = map
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(&orig.id())
    {
        return Arc::clone(hit);
    }
    let parsed = Arc::new(parse_pdata(orig));
    let mut guard = map.write().unwrap_or_else(|e| e.into_inner());
    Arc::clone(
        guard
            .entry(orig.id())
            .or_insert_with(|| Arc::clone(&parsed)),
    )
}

fn parse_pdata(orig: &OrigImage) -> Vec<PdataEntry> {
    let Some((va, size)) = orig.exception_directory() else {
        return Vec::new();
    };
    let raw = orig.read(va, size.min(4 * 1024 * 1024));
    let base = orig.image_base();
    let mut out = Vec::with_capacity(raw.len() / 12);
    for chunk in raw.as_chunks::<12>().0 {
        let begin_rva = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as u64;
        let end_rva = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as u64;
        let unwind_rva = u32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]) as u64;
        if begin_rva == 0 || end_rva <= begin_rva {
            continue;
        }
        out.push(PdataEntry {
            begin_va: base + begin_rva,
            end_va: base + end_rva,
            unwind_va: base + unwind_rva,
        });
    }
    out.sort_unstable_by_key(|e| (e.begin_va, e.end_va));
    out
}

/// Every `.pdata` `RUNTIME_FUNCTION` entry of `orig`, sorted by start address (parsed once per image).
pub fn pdata_entries(orig: &OrigImage) -> Arc<Vec<PdataEntry>> {
    load_pdata_cached(orig)
}

/// Looks up the exact `.pdata` `RUNTIME_FUNCTION` entry starting at `address`, if any.
pub fn lookup_pdata_entry(orig: &OrigImage, address: u64) -> Option<PdataEntry> {
    let entries = load_pdata_cached(orig);
    let idx = entries
        .binary_search_by_key(&address, |e| e.begin_va)
        .ok()?;
    Some(entries[idx])
}

/// Returns a concise diagnostic warning if PE64 `.pdata` (following `UNW_FLAG_CHAININFO`
/// entries and stripping trailing alignment padding and embedded switch jump tables) shows
/// `address` has executable code extending past `ghidra_size`.
pub fn pdata_boundary_warning(orig: &OrigImage, address: u64, ghidra_size: u64) -> Option<String> {
    let clean_size = pdata_code_size(orig, address, None)? as u64;
    if clean_size > ghidra_size {
        return Some(format!(
            "PE64 `.pdata` note: chained unwind code spans {clean_size} bytes ({address:#x}..{:#x}), wider than Ghidra's {ghidra_size} bytes — watch for truncated tail blocks.",
            address.saturating_add(clean_size)
        ));
    }
    None
}

/// `UNW_FLAG_CHAININFO`: the entry continues the function of the entry before it.
const UNW_FLAG_CHAININFO: u8 = 0x4;

/// The end of the function starting at `address` per `.pdata`: the end of its entry, carried on
/// through every directly following entry chained to it.
fn chained_pdata_end(orig: &OrigImage, address: u64) -> Option<u64> {
    let entries = load_pdata_cached(orig);
    let first = entries
        .binary_search_by_key(&address, |e| e.begin_va)
        .ok()?;
    let mut end = entries[first].end_va;
    for entry in &entries[first + 1..] {
        let flags = orig.read(entry.unwind_va, 1).first().copied().unwrap_or(0) >> 3;
        if entry.begin_va != end || flags & UNW_FLAG_CHAININFO == 0 {
            break;
        }
        end = entry.end_va;
    }
    Some(end)
}

/// Strips trailing x86-64 alignment padding (`0xCC`, `0x90`, and standard multi-byte NOPs).
fn trim_x64_padding(mut bytes: &[u8]) -> &[u8] {
    const MULTI_NOPS: &[&[u8]] = &[
        &[0x66, 0x66, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
        &[0x66, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
        &[0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
        &[0x0f, 0x1f, 0x80, 0x00, 0x00, 0x00, 0x00],
        &[0x66, 0x0f, 0x1f, 0x44, 0x00, 0x00],
        &[0x0f, 0x1f, 0x44, 0x00, 0x00],
        &[0x0f, 0x1f, 0x40, 0x00],
        &[0x66, 0x66, 0x66, 0x90],
        &[0x0f, 0x1f, 0x00],
        &[0x66, 0x66, 0x90],
        &[0x66, 0x90],
    ];
    loop {
        while let Some((&0xcc, rest)) = bytes.split_last() {
            bytes = rest;
        }
        let mut stripped = false;
        for nop in MULTI_NOPS {
            if let Some(rest) = bytes.strip_suffix(*nop) {
                bytes = rest;
                stripped = true;
                break;
            }
        }
        if stripped {
            continue;
        }
        if let Some((&0x90, rest)) = bytes.split_last() {
            bytes = rest;
            continue;
        }
        break;
    }
    bytes
}

/// Finds the start offset of a trailing 4-byte-aligned MSVC switch RVA jump table ending at
/// `rva_end` (requiring at least 2 entries, each pointing strictly into `[fn_rva, fn_rva + start)`).
fn find_rva_table_start(bytes: &[u8], rva_end: usize, fn_rva: u64) -> Option<usize> {
    if rva_end < 8 || !(fn_rva + rva_end as u64).is_multiple_of(4) {
        return None;
    }
    let mut start = rva_end;
    while start >= 4 {
        let pos = start - 4;
        let word =
            u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as u64;
        if word >= fn_rva && word < fn_rva + pos as u64 {
            start = pos;
        } else {
            break;
        }
    }
    // Tighten so every RVA in `[start..rva_end)` targets strictly before `start`.
    while start + 8 <= rva_end {
        let limit = fn_rva + start as u64;
        let all_before_start = bytes[start..rva_end].as_chunks::<4>().0.iter().all(|c| {
            let word = u32::from_le_bytes(*c) as u64;
            word >= fn_rva && word < limit
        });
        if all_before_start {
            return Some(start);
        }
        start += 4;
    }
    None
}

/// Strips trailing non-code bytes from a `.pdata` span: single/multi-byte NOPs, `0xCC` padding,
/// and contiguous trailing MSVC embedded switch RVA tables (with optional byte-index tables).
fn strip_trailing_pdata_noncode(orig: &OrigImage, address: u64, pdata_end: u64) -> usize {
    let raw_size = pdata_end.saturating_sub(address) as usize;
    if raw_size == 0 {
        return 0;
    }
    let bytes = read_orig_bytes(orig, address, raw_size);
    let fn_rva = address.saturating_sub(orig.image_base());
    let mut end = bytes.len();
    loop {
        end = trim_x64_padding(&bytes[..end]).len();
        if end < 8 {
            break;
        }
        if let Some(start) = find_rva_table_start(&bytes, end, fn_rva) {
            end = start;
            continue;
        }
        // Check for an MSVC indirect switch byte-index table immediately following an RVA table.
        let min_rva_end = end.saturating_sub(256);
        let mut stripped_indirect = false;
        let mut rva_end = end - 1;
        while rva_end >= min_rva_end && rva_end >= 8 {
            if (fn_rva + rva_end as u64).is_multiple_of(4)
                && let Some(start) = find_rva_table_start(&bytes, rva_end, fn_rva)
            {
                let k = (rva_end - start) / 4;
                let idx_slice = &bytes[rva_end..end];
                let valid_indices = (2..=256).contains(&k)
                    && idx_slice.len() >= k
                    && idx_slice.iter().all(|&b| (b as usize) < k)
                    && idx_slice.iter().any(|&b| b != idx_slice[0]);
                if valid_indices {
                    end = start;
                    stripped_indirect = true;
                    break;
                }
            }
            if rva_end == 0 {
                break;
            }
            rva_end -= 1;
        }
        if !stripped_indirect {
            break;
        }
    }
    end
}

/// Returns the true executable code size of `address` from chained `.pdata` entries after
/// stripping trailing padding and switch jump tables, refusing to cross `next_fn_va` if given.
pub fn pdata_code_size(orig: &OrigImage, address: u64, next_fn_va: Option<u64>) -> Option<usize> {
    let pdata_end = chained_pdata_end(orig, address)?;
    if let Some(next_va) = next_fn_va
        && next_va > address
        && next_va < pdata_end
    {
        return None;
    }
    let clean = strip_trailing_pdata_noncode(orig, address, pdata_end);
    if let Some(next_va) = next_fn_va
        && next_va > address
        && address.saturating_add(clean as u64) > next_va
    {
        return None;
    }
    Some(clean)
}

/// How far past the recorded size [`code_size`] decodes looking for the function's last instruction.
const CODE_SIZE_SEARCH: usize = 64;

/// The size of the code of the function at `address`, whose recorded size is `recorded`.
///
/// Recovers full chained `.pdata` code extents (minus trailing alignment padding and embedded
/// switch jump tables) whenever Ghidra truncated a function early — even past an early `ret`/`jmp`
/// or beyond 64 bytes — while preserving mid-instruction completion for leaf functions without
/// `.pdata`.
pub fn code_size(orig: &OrigImage, address: u64, recorded: usize) -> usize {
    code_size_bounded(orig, address, recorded, None)
}

/// Like [`code_size`], refusing to extend past a neighboring function starting at `next_fn_va`.
pub fn code_size_bounded(
    orig: &OrigImage,
    address: u64,
    recorded: usize,
    next_fn_va: Option<u64>,
) -> usize {
    if recorded == 0 {
        return recorded;
    }
    if let Some(pdata_clean) = pdata_code_size(orig, address, next_fn_va)
        && pdata_clean > recorded
    {
        return pdata_clean;
    }
    let max_limit = next_fn_va
        .filter(|&next| next > address)
        .map(|next| (next - address) as usize)
        .unwrap_or(usize::MAX);
    let decoded_end = with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, recorded + CODE_SIZE_SEARCH + 16);
        let insns = engine.disasm_all(&bytes, address)?;
        let mut end = 0usize;
        let mut ends_flow = false;
        let mut iter = insns.iter();
        for insn in iter.by_ref() {
            end = (insn.address() - address) as usize + insn.bytes().len();
            ends_flow = matches!(insn.mnemonic(), Some("ret" | "retf" | "jmp" | "int3"));
            if end >= recorded {
                if end == recorded && insn.mnemonic() == Some("call") {
                    ends_flow = true;
                }
                break;
            }
        }
        if end < recorded || (end == recorded && ends_flow) {
            return Ok(recorded);
        }
        loop {
            if ends_flow || bytes.get(end) == Some(&0xcc) {
                return Ok(end);
            }
            let Some(insn) = iter.next() else {
                return Ok(recorded);
            };
            end = (insn.address() - address) as usize + insn.bytes().len();
            if end > recorded + CODE_SIZE_SEARCH || end > max_limit {
                return Ok(recorded);
            }
            ends_flow = matches!(insn.mnemonic(), Some("ret" | "retf" | "jmp"));
        }
    })
    .unwrap_or(recorded);
    if decoded_end > max_limit {
        recorded
    } else {
        decoded_end
    }
}
