//! Value formatting and symbol lookup helpers for divergence diagnostics.

use std::collections::HashMap;

use super::super::runner::run_diff::on_stack;
use crate::engines::binary::object_file::address_of_name;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::signature::SlotKind;
use crate::engines::emulator::WriteMap;
use crate::engines::emulator::seeded_values::ARENA;

pub(super) fn short_decl_name(declaration: &str) -> String {
    let head = declaration
        .find("__cdecl ")
        .map(|at| declaration[at + "__cdecl ".len()..].trim_start())
        .unwrap_or(declaration);
    head.split('(').next().unwrap_or(head).trim().to_string()
}

pub(super) fn build_addr_names(
    symbols: &HashMap<String, u64>,
    undecorated: &HashMap<String, String>,
) -> HashMap<u64, String> {
    let mut names = HashMap::new();
    for (mangled, decl) in undecorated {
        if let Some(addr) = address_of_name(mangled) {
            let short = short_decl_name(decl);
            if !short.is_empty() {
                names.insert(addr, short);
            }
        }
    }
    for (name, &addr) in symbols {
        let short = undecorated
            .get(name)
            .map(|decl| short_decl_name(decl))
            .unwrap_or_else(|| name.clone());
        if !short.is_empty() {
            names.entry(addr).or_insert(short);
        }
    }
    names
}

pub(super) fn is_arena_ptr(value: u64) -> bool {
    (ARENA..ARENA + (1u64 << 40)).contains(&value)
}

pub(super) fn sign_extend(value: u64, bits: u32) -> i64 {
    match bits {
        8 => (value as u8) as i8 as i64,
        16 => (value as u16) as i16 as i64,
        32 => (value as u32) as i32 as i64,
        _ => value as i64,
    }
}

pub(super) fn format_float32_hint(bits: u32) -> Option<String> {
    let f = f32::from_bits(bits);
    if f.is_finite() && (f == 0.0 || (1e-6..=1e7).contains(&f.abs())) {
        Some(format!("{f}f"))
    } else {
        None
    }
}

pub(super) fn label_address(
    addr: u64,
    ptr_bases: &[(u64, String)],
    orig: &OrigImage,
    addr_names: &HashMap<u64, String>,
) -> String {
    let mut best: Option<(u64, &str)> = None;
    for (base, label) in ptr_bases {
        if addr >= *base {
            let off = addr - *base;
            if off < 0x10000 && best.is_none_or(|(best_off, _)| off < best_off) {
                best = Some((off, label.as_str()));
            }
        }
    }
    if let Some((off, label)) = best {
        return if off == 0 {
            label.to_string()
        } else {
            format!("{label}+{off:#x}")
        };
    }
    if on_stack(addr) {
        return format!("stack({addr:#x})");
    }
    if let Some(name) = addr_names.get(&addr) {
        return format!("{addr:#x} ({name})");
    }
    if orig.section_of(addr).is_some() {
        return format!("global {addr:#x}");
    }
    format!("{addr:#x}")
}

pub(super) fn format_value(
    kind: SlotKind,
    bits: u32,
    value: u64,
    ptr_bases: &[(u64, String)],
    orig: &OrigImage,
    addr_names: &HashMap<u64, String>,
    show_raw_ptr: bool,
) -> String {
    if kind == SlotKind::Float {
        return if bits <= 32 {
            let f = f32::from_bits(value as u32);
            format!("{f}f ({:#010x})", value as u32)
        } else {
            let f = f64::from_bits(value);
            format!("{f} ({value:#018x})")
        };
    }
    if bits == 64 && (is_arena_ptr(value) || addr_names.contains_key(&value)) {
        let labeled = label_address(value, ptr_bases, orig, addr_names);
        return if show_raw_ptr && !labeled.starts_with("0x") {
            format!("{value:#x} ({labeled})")
        } else if show_raw_ptr {
            format!("{value:#x} (ptr)")
        } else {
            labeled
        };
    }
    let signed = sign_extend(value, bits);
    if signed != 0 && (-1_000_000..=1_000_000).contains(&signed) {
        format!("{value:#x} ({signed})")
    } else {
        format!("{value:#x}")
    }
}

pub(super) fn format_bytes_value(
    writes: &WriteMap,
    start: u64,
    len: usize,
    ptr_bases: &[(u64, String)],
    orig: &OrigImage,
    addr_names: &HashMap<u64, String>,
) -> String {
    let present: Vec<Option<u8>> = (0..len)
        .map(|i| writes.get(&(start + i as u64)).copied())
        .collect();
    if present.iter().all(Option::is_none) {
        return "unwritten".to_string();
    }
    if present.iter().all(Option::is_some) {
        let mut raw = [0u8; 8];
        for (i, byte) in present.iter().enumerate() {
            raw[i] = byte.unwrap_or(0);
        }
        let val = u64::from_le_bytes(raw);
        let hex = match len {
            1 => format!("{val:#04x}"),
            2 => format!("{val:#06x}"),
            4 => {
                if let Some(hint) = format_float32_hint(val as u32) {
                    format!("{val:#010x} ({hint})")
                } else {
                    let s = val as u32 as i32;
                    if s != 0 && (-1_000_000..=1_000_000).contains(&s) {
                        format!("{val:#010x} ({s})")
                    } else {
                        format!("{val:#010x}")
                    }
                }
            }
            8 => {
                if is_arena_ptr(val) || addr_names.contains_key(&val) {
                    let labeled = label_address(val, ptr_bases, orig, addr_names);
                    format!("{val:#018x} ({labeled})")
                } else {
                    format!("{val:#018x}")
                }
            }
            _ => format!("{val:#x}"),
        };
        return hex;
    }
    present
        .iter()
        .map(|b| b.map_or_else(|| "--".to_string(), |v| format!("{v:02x}")))
        .collect::<Vec<_>>()
        .join(" ")
}
