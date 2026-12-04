//! CodeView `S_CALLSITEINFO` and `S_*PROC32*` extractor for COFF `.debug$S` sections.

use std::collections::HashMap;

use iced_x86::{Decoder, DecoderOptions, OpKind, Register};

use super::call_site_map::CallSites;
use super::codeview::{
    CV_SIGNATURE_C13, DEBUG_S_SYMBOLS, IMAGE_REL_AMD64_SECREL, S_CALLSITEINFO, S_GPROC32,
    S_GPROC32_ID, S_LPROC32, S_LPROC32_ID, read_cstr, u16_le, u32_le,
};
use super::type_table::TypeTable;
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::signature::{ObjectSizes, Signature};

#[derive(Debug, Clone)]
struct RawCallSite {
    code_sec_idx: usize,
    sec_off: u64,
    is_call: bool,
    insn_len: u64,
    /// For a call that reads its target from a table (`call [register + displacement]`), the
    /// displacement.
    through: Option<i64>,
    sig: Signature,
}

/// The displacement at which the call or jump at the start of `code` reads its target, when
/// it reads it from memory a register points to.
fn table_displacement(code: &[u8]) -> Option<i64> {
    let code = &code[..code.len().min(15)];
    let insn = Decoder::with_ip(64, code, 0, DecoderOptions::NONE).decode();
    let base = insn.memory_base();
    let through_register = insn.op0_kind() == OpKind::Memory
        && insn.memory_index() == Register::None
        && insn.segment_prefix() == Register::None
        && base.is_gpr64();
    through_register.then(|| insn.memory_displacement64() as i64)
}

/// Cached per-object CodeView `.debug$T` / `.debug$S` parse shared across all functions in an object.
#[derive(Debug, Default)]
pub(crate) struct ParsedCodeView {
    raw_call_sites: Vec<RawCallSite>,
    proc_signatures: HashMap<String, Signature>,
    object_sizes: ObjectSizes,
}

fn parse_codeview(obj: &ObjectFile) -> ParsedCodeView {
    let mut parsed = ParsedCodeView::default();
    let Some(type_section) = obj.sections.iter().find(|s| s.name == ".debug$T") else {
        return parsed;
    };
    let Some(types) = TypeTable::parse(&type_section.data) else {
        return parsed;
    };
    parsed.object_sizes = types.object_sizes();

    for section in &obj.sections {
        if section.name != ".debug$S" {
            continue;
        }
        let d = &section.data;
        if d.len() < 4 || u32_le(d, 0) != Some(CV_SIGNATURE_C13) {
            continue;
        }
        // Index SECREL relocations by byte offset inside `.debug$S` for O(1) lookup.
        let secrels: HashMap<usize, u32> = section
            .relocs
            .iter()
            .filter(|r| r.kind == IMAGE_REL_AMD64_SECREL)
            .map(|r| (r.offset as usize, r.symbol))
            .collect();

        let mut pos = 4usize;
        while pos + 8 <= d.len() {
            let (Some(sub_kind), Some(sub_len)) =
                (u32_le(d, pos), u32_le(d, pos + 4).map(|l| l as usize))
            else {
                break;
            };
            pos += 8;
            if pos + sub_len > d.len() {
                break;
            }
            if sub_kind == DEBUG_S_SYMBOLS {
                let sub = &d[pos..pos + sub_len];
                let mut p = 0usize;
                while p + 4 <= sub.len() {
                    let Some(rlen) = u16_le(sub, p).map(|l| l as usize) else {
                        break;
                    };
                    if rlen < 2 || p + 2 + rlen > sub.len() {
                        break;
                    }
                    let Some(rkind) = u16_le(sub, p + 2) else {
                        break;
                    };
                    if rkind == S_CALLSITEINFO && rlen >= 14 {
                        let rec_off = pos + p;
                        let rec = &sub[p + 4..p + 2 + rlen];
                        if let (Some(off), Some(tid), Some(&sym_idx)) =
                            (u32_le(rec, 0), u32_le(rec, 8), secrels.get(&(rec_off + 4)))
                            && let Some(sym) =
                                obj.symbols.get(sym_idx as usize).and_then(Option::as_ref)
                            && sym.section > 0
                        {
                            let code_sec_idx = (sym.section - 1) as usize;
                            let sec_off = sym.value.wrapping_add(off) as usize;
                            if let Some(code_sec) = obj.sections.get(code_sec_idx)
                                && let Some(slice) = code_sec.data.get(sec_off..)
                                && let Some((is_call, insn_len)) = disasm::call_or_jmp_info(slice)
                                && let Some(sig) = types.resolve_callable(tid)
                            {
                                parsed.raw_call_sites.push(RawCallSite {
                                    code_sec_idx,
                                    sec_off: sec_off as u64,
                                    is_call,
                                    insn_len: insn_len as u64,
                                    through: table_displacement(slice),
                                    sig,
                                });
                            }
                        }
                    } else if matches!(rkind, S_LPROC32 | S_GPROC32 | S_LPROC32_ID | S_GPROC32_ID)
                        && rlen >= 38
                    {
                        let rec_off = pos + p;
                        let rec = &sub[p + 4..p + 2 + rlen];
                        if let Some(tid) = u32_le(rec, 24)
                            && let Some(mut sig) = types.resolve_callable(tid)
                        {
                            let cv_name = read_cstr(rec, 35);
                            let coff_name = secrels
                                .get(&(rec_off + 4 + 28))
                                .and_then(|&idx| {
                                    obj.symbols.get(idx as usize).and_then(Option::as_ref)
                                })
                                .map(|s| s.name.as_str())
                                .filter(|n| !n.is_empty());
                            let key = coff_name.unwrap_or(&cv_name);
                            if !key.is_empty() {
                                sig.text = sig.text.replace(" indirect(", &format!(" {key}("));
                                parsed.proc_signatures.entry(key.to_string()).or_insert(sig);
                            }
                        }
                    }
                    p += 2 + rlen;
                }
            }
            pos = (pos + sub_len + 3) & !3;
        }
    }
    parsed
}

/// Extracts all CodeView `S_CALLSITEINFO` indirect call signatures from `obj` whose code
/// sections were placed at `section_bases` in `SCRATCH`.
pub fn extract_call_sites(obj: &ObjectFile, section_bases: &HashMap<usize, u64>) -> CallSites {
    let mut sites = CallSites::default();
    if section_bases.is_empty() {
        return sites;
    }
    let parsed = obj.cached_codeview(|| parse_codeview(obj));
    for raw in &parsed.raw_call_sites {
        let Some(&base) = section_bases.get(&raw.code_sec_idx) else {
            continue;
        };
        sites.max_arity = sites.max_arity.max(raw.sig.slots.len());
        if raw.is_call {
            let ret_addr = base + raw.sec_off + raw.insn_len;
            sites.by_return_addr.insert(ret_addr, raw.sig.clone());
        } else {
            let jmp_addr = base + raw.sec_off;
            sites.by_tail_addr.insert(jmp_addr, raw.sig.clone());
        }
    }
    sites
}

/// The indirect calls our code makes in code section `section` (numbered from zero) that read
/// their target from a table: the displacement each reads at, and the call's type.
pub fn calls_through(obj: &ObjectFile, section: usize) -> Vec<(i64, &Signature)> {
    obj.cached_codeview(|| parse_codeview(obj))
        .raw_call_sites
        .iter()
        .filter(|raw| raw.code_sec_idx == section)
        .filter_map(|raw| Some((raw.through?, &raw.sig)))
        .collect()
}

/// Extracts CodeView procedure signatures (`S_GPROC32*` / `S_LPROC32*`) from a `/Z7` COFF
/// object, keyed by the procedure's COFF symbol name (as resolved from its `SECREL`
/// relocation at body+28, falling back to the CodeView record's name). Used when `undname`
/// cannot parse unmangled C (`extern "C"` / `static`) library functions.
pub fn extract_proc_signatures(obj: &ObjectFile) -> HashMap<String, Signature> {
    obj.cached_codeview(|| parse_codeview(obj))
        .proc_signatures
        .clone()
}

/// The sizes of the object types a `/Z7` COFF object describes, which bound what a stand-in
/// call writes through a slot whose declaration names one of them.
pub fn object_sizes(obj: &ObjectFile) -> &ObjectSizes {
    &obj.cached_codeview(|| parse_codeview(obj)).object_sizes
}
