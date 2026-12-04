//! Pure-Rust Win64 AMD64 COFF `.obj` writer for exporting target game functions to `objdiff`.

use std::collections::HashMap;

use iced_x86::{Decoder, DecoderOptions};

use super::{Reloc, Section, Symbol};
use crate::engines::binary::orig_image::OrigImage;

/// `IMAGE_FILE_MACHINE_AMD64`.
const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;
/// `.text` characteristics: `CNT_CODE | MEM_EXECUTE | MEM_READ | ALIGN_16BYTES`.
const TEXT_SECTION_FLAGS: u32 = 0x6050_0020;
/// `IMAGE_SCN_LNK_NRELOC_OVFL`: extended relocation count stored in reloc slot 0.
const IMAGE_SCN_LNK_NRELOC_OVFL: u32 = 0x0100_0000;
/// `IMAGE_SYM_CLASS_EXTERNAL`.
const IMAGE_SYM_CLASS_EXTERNAL: u8 = 2;
/// COFF function symbol type (`DT_FUNCTION << 4`).
const IMAGE_SYM_TYPE_FUNCTION: u16 = 0x20;

/// Serializes `sections` and `symbols` into a valid Win64 AMD64 COFF `.obj` byte buffer.
pub fn write_coff(sections: &[Section], symbols: &[Symbol]) -> Vec<u8> {
    let section_count = sections.len() as u16;
    let headers_end = 20usize + 40usize * sections.len();

    // Build string table for symbol names longer than 8 bytes.
    let mut string_table = Vec::<u8>::new();
    string_table.extend_from_slice(&0u32.to_le_bytes()); // patched with total size below
    let mut sym_name_entries: Vec<[u8; 8]> = Vec::with_capacity(symbols.len());
    for sym in symbols {
        let raw = sym.name.as_bytes();
        let mut field = [0u8; 8];
        if raw.len() <= 8 {
            field[..raw.len()].copy_from_slice(raw);
        } else {
            let offset = string_table.len() as u32;
            string_table.extend_from_slice(raw);
            string_table.push(0);
            field[4..8].copy_from_slice(&offset.to_le_bytes());
        }
        sym_name_entries.push(field);
    }
    let strtab_size = string_table.len() as u32;
    string_table[0..4].copy_from_slice(&strtab_size.to_le_bytes());

    // Lay out raw section data and relocation tables sequentially after section headers.
    struct Layout {
        raw_ptr: u32,
        reloc_ptr: u32,
        reloc_count_u16: u16,
        overflow_count: Option<u32>,
        flags: u32,
    }
    let mut cursor = headers_end;
    let mut layouts = Vec::with_capacity(sections.len());
    for sec in sections {
        let raw_ptr = if sec.data.is_empty() {
            0
        } else {
            let p = cursor as u32;
            cursor += sec.data.len();
            p
        };
        let (reloc_ptr, reloc_count_u16, overflow_count, flags) = if sec.relocs.is_empty() {
            (0, 0, None, sec.flags)
        } else if sec.relocs.len() >= 0xffff {
            let p = cursor as u32;
            let total = (sec.relocs.len() + 1) as u32;
            cursor += (total as usize) * 10;
            (
                p,
                0xffff,
                Some(total),
                sec.flags | IMAGE_SCN_LNK_NRELOC_OVFL,
            )
        } else {
            let p = cursor as u32;
            cursor += sec.relocs.len() * 10;
            (p, sec.relocs.len() as u16, None, sec.flags)
        };
        layouts.push(Layout {
            raw_ptr,
            reloc_ptr,
            reloc_count_u16,
            overflow_count,
            flags,
        });
    }

    let symtab_ptr = if symbols.is_empty() {
        0u32
    } else {
        cursor as u32
    };
    let mut out = Vec::with_capacity(cursor + symbols.len() * 18 + string_table.len());

    // COFF File Header (20 bytes).
    out.extend_from_slice(&IMAGE_FILE_MACHINE_AMD64.to_le_bytes());
    out.extend_from_slice(&section_count.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
    out.extend_from_slice(&symtab_ptr.to_le_bytes());
    out.extend_from_slice(&(symbols.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // SizeOfOptionalHeader
    out.extend_from_slice(&0u16.to_le_bytes()); // Characteristics

    // Section Headers (40 bytes each).
    for (sec, lay) in sections.iter().zip(&layouts) {
        let mut name_buf = [0u8; 8];
        let raw_name = sec.name.as_bytes();
        let copy_len = raw_name.len().min(8);
        name_buf[..copy_len].copy_from_slice(&raw_name[..copy_len]);
        out.extend_from_slice(&name_buf);
        out.extend_from_slice(&0u32.to_le_bytes()); // VirtualSize
        out.extend_from_slice(&0u32.to_le_bytes()); // VirtualAddress
        out.extend_from_slice(&(sec.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&lay.raw_ptr.to_le_bytes());
        out.extend_from_slice(&lay.reloc_ptr.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // PointerToLinenumbers
        out.extend_from_slice(&lay.reloc_count_u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // NumberOfLinenumbers
        out.extend_from_slice(&lay.flags.to_le_bytes());
    }

    // Section Raw Data + Relocations.
    for (sec, lay) in sections.iter().zip(&layouts) {
        out.extend_from_slice(&sec.data);
        if let Some(total) = lay.overflow_count {
            out.extend_from_slice(&total.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
        }
        for reloc in &sec.relocs {
            out.extend_from_slice(&reloc.offset.to_le_bytes());
            out.extend_from_slice(&reloc.symbol.to_le_bytes());
            out.extend_from_slice(&reloc.kind.to_le_bytes());
        }
    }

    // Symbol Table (18 bytes per symbol).
    for (sym, name_field) in symbols.iter().zip(&sym_name_entries) {
        out.extend_from_slice(name_field);
        out.extend_from_slice(&sym.value.to_le_bytes());
        out.extend_from_slice(&sym.section.to_le_bytes());
        out.extend_from_slice(&sym.kind.to_le_bytes());
        out.push(sym.storage);
        out.push(0); // NumberOfAuxSymbols
    }

    // String Table.
    out.extend_from_slice(&string_table);
    out
}

/// Builds a standalone Win64 COFF `.obj` representing the original game function at
/// `[address, address + size)` with symbol `symbol_name` and synthesized `REL32*` relocations
/// for external calls, tail jumps, and RIP-relative data references.
pub fn build_orig_function_coff(
    orig: &OrigImage,
    address: u64,
    size: usize,
    symbol_name: &str,
) -> Vec<u8> {
    let mut text = orig.read(address, size);
    let fn_end = address.saturating_add(size as u64);

    let mut symbols = vec![Symbol {
        name: symbol_name.to_string(),
        value: 0,
        section: 1,
        kind: IMAGE_SYM_TYPE_FUNCTION,
        storage: IMAGE_SYM_CLASS_EXTERNAL,
    }];
    let mut sym_by_name: HashMap<String, u32> = HashMap::new();
    let mut intern_ext = |name: String, symbols: &mut Vec<Symbol>| -> u32 {
        if let Some(&idx) = sym_by_name.get(&name) {
            return idx;
        }
        let idx = symbols.len() as u32;
        symbols.push(Symbol {
            name: name.clone(),
            value: 0,
            section: 0,
            kind: 0,
            storage: IMAGE_SYM_CLASS_EXTERNAL,
        });
        sym_by_name.insert(name, idx);
        idx
    };

    let mut relocs = Vec::new();
    let raw_snapshot = text.clone();
    let mut decoder = Decoder::with_ip(64, &raw_snapshot, address, DecoderOptions::NONE);
    while decoder.can_decode() {
        let insn = decoder.decode();
        let off = insn.ip().saturating_sub(address) as usize;
        let len = insn.len();
        if off + len > text.len() {
            break;
        }
        let consts = decoder.get_constant_offsets(&insn);
        if (insn.is_call_near() || insn.is_jmp_near())
            && consts.has_immediate()
            && consts.immediate_size() == 4
        {
            let target = insn.near_branch_target();
            if target < address || target >= fn_end {
                let rel_off = off + consts.immediate_offset();
                if rel_off + 4 <= text.len() {
                    let trailing = len.saturating_sub(consts.immediate_offset() + 4);
                    text[rel_off..rel_off + 4].fill(0);
                    let sym = intern_ext(format!("FUN_{target:x}"), &mut symbols);
                    relocs.push(Reloc {
                        offset: rel_off as u32,
                        symbol: sym,
                        kind: 4 + trailing.min(5) as u16,
                    });
                }
            }
        } else if insn.is_ip_rel_memory_operand()
            && consts.has_displacement()
            && consts.displacement_size() == 4
        {
            let target = insn.ip_rel_memory_address();
            let rel_off = off + consts.displacement_offset();
            if rel_off + 4 <= text.len() {
                let trailing = len.saturating_sub(consts.displacement_offset() + 4);
                text[rel_off..rel_off + 4].fill(0);
                let is_exec = orig.section_of(target).is_some_and(|s| s.executable);
                let ext_name = if is_exec {
                    format!("FUN_{target:x}")
                } else {
                    format!("DAT_{target:x}")
                };
                let sym = intern_ext(ext_name, &mut symbols);
                relocs.push(Reloc {
                    offset: rel_off as u32,
                    symbol: sym,
                    kind: 4 + trailing.min(5) as u16,
                });
            }
        }
    }

    let section = Section {
        name: ".text".to_string(),
        data: text,
        flags: TEXT_SECTION_FLAGS,
        relocs,
    };
    write_coff(&[section], &symbols)
}
