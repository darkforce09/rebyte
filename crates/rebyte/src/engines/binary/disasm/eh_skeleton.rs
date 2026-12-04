//! Pure-Rust PE64 `.pdata`/`.xdata` MSVC C++ EH (`FuncInfo`) parser and RAII object-lifetime
//! skeleton generator (`__CxxFrameHandler3` / `__GSHandlerCheck_EH`).

use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind, Register};

use super::pdata_check::lookup_pdata_entry;
use crate::engines::binary::orig_image::OrigImage;

const UNW_FLAG_EHANDLER: u8 = 0x01;
const UNW_FLAG_UHANDLER: u8 = 0x02;
const UNW_FLAG_CHAININFO: u8 = 0x04;

const FUNCINFO_MAGIC_MASK: u32 = 0x1fff_ffff;
const FUNCINFO_MAGIC_MIN: u32 = 0x1993_0520;
const FUNCINFO_MAGIC_MAX: u32 = 0x1993_0522;

const MAX_UNWIND_STATES: usize = 256;
const MAX_TRY_BLOCKS: usize = 64;
const MAX_CATCHES_PER_TRY: usize = 16;
const MAX_IP_MAP_ENTRIES: usize = 256;
const FUNCLET_MAX_BYTES: usize = 64;

/// One decoded `UnwindMapEntry` state transition and optional funclet destructor summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EhUnwindEntry {
    /// Zero-based EH state index.
    pub state: i32,
    /// Parent state transitioned to after running this cleanup (`-1` = root).
    pub to_state: i32,
    /// Virtual address of the cleanup funclet (`0` if this state has no action).
    pub funclet_va: u64,
    /// First external destructor/helper call or tail jump target recovered from the funclet.
    pub dtor_va: Option<u64>,
    /// Stack object address offset (`("rbp"|"rsp", disp)`) passed to the destructor, if recovered.
    pub stack_offset: Option<(&'static str, i64)>,
}

/// One decoded catch handler (`HandlerType`) attached to an MSVC `TryBlockMapEntry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EhCatchHandler {
    pub adjectives: u32,
    /// Virtual address of the RTTI `TypeDescriptor` (`0` for `catch (...)`).
    pub type_va: u64,
    pub catch_obj_disp: i32,
    /// Virtual address of the catch handler funclet.
    pub handler_va: u64,
}

/// One decoded `TryBlockMapEntry` describing a `try { ... } catch (...) { ... }` state span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EhTryBlock {
    pub try_low: i32,
    pub try_high: i32,
    pub catch_high: i32,
    pub handlers: Vec<EhCatchHandler>,
}

/// One decoded `IPtoStateMapEntry` mapping a code VA to an EH state number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EhIpState {
    pub pc_va: u64,
    pub state: i32,
}

/// Parsed MSVC x64 C++ exception-handling `FuncInfo` metadata for one function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EhFuncInfo {
    pub func_va: u64,
    pub handler_va: u64,
    pub func_info_va: u64,
    pub magic: u32,
    pub max_state: i32,
    pub unwind_help_disp: i32,
    pub eh_flags: u32,
    pub unwind_map: Vec<EhUnwindEntry>,
    pub try_blocks: Vec<EhTryBlock>,
    pub ip_to_state: Vec<EhIpState>,
}

fn read_u32(orig: &OrigImage, va: u64) -> Option<u32> {
    let bytes = orig.slice_at(va, 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_i32(orig: &OrigImage, va: u64) -> Option<i32> {
    read_u32(orig, va).map(|v| v as i32)
}

fn is_valid_funcinfo_magic(magic: u32) -> bool {
    let base = magic & FUNCINFO_MAGIC_MASK;
    (FUNCINFO_MAGIC_MIN..=FUNCINFO_MAGIC_MAX).contains(&base)
}

/// Walks up to 4 `UNW_FLAG_CHAININFO` hops to find an `UNWIND_INFO` carrying `EHANDLER`/`UHANDLER`,
/// returning `(handler_va, exception_data_va)`.
fn resolve_unwind_handler(orig: &OrigImage, mut unwind_va: u64) -> Option<(u64, u64)> {
    let base = orig.image_base();
    for _ in 0..4 {
        let hdr = orig.slice_at(unwind_va, 4)?;
        let version = hdr[0] & 0x07;
        let flags = hdr[0] >> 3;
        if version == 0 || version > 2 {
            return None;
        }
        let code_count = usize::from(hdr[2]);
        let aligned_codes = (code_count + 1) & !1;
        let tail_va = unwind_va.checked_add((4 + aligned_codes * 2) as u64)?;
        if flags & UNW_FLAG_CHAININFO != 0 {
            let chained_unwind_rva = read_u32(orig, tail_va.checked_add(8)?)? as u64;
            if chained_unwind_rva == 0 {
                return None;
            }
            unwind_va = base.checked_add(chained_unwind_rva)?;
            continue;
        }
        if flags & (UNW_FLAG_EHANDLER | UNW_FLAG_UHANDLER) == 0 {
            return None;
        }
        let handler_rva = read_u32(orig, tail_va)? as u64;
        if handler_rva == 0 {
            return None;
        }
        let handler_va = base.checked_add(handler_rva)?;
        let data_va = tail_va.checked_add(4)?;
        return Some((handler_va, data_va));
    }
    None
}

/// Disassembles a short MSVC cleanup funclet (`<= 64 B`) to extract the destructor callee target
/// and stack object offset passed in `rcx`.
fn analyze_cleanup_funclet(
    orig: &OrigImage,
    funclet_va: u64,
) -> (Option<u64>, Option<(&'static str, i64)>) {
    if funclet_va == 0 || orig.section_of(funclet_va).is_none() {
        return (None, None);
    }
    let bytes = orig.read(funclet_va, FUNCLET_MAX_BYTES);
    let mut decoder = Decoder::with_ip(64, &bytes, funclet_va, DecoderOptions::NONE);
    let mut dtor_va = None;
    let mut stack_off = None;

    while decoder.can_decode() {
        let insn = decoder.decode();
        if insn.is_invalid() {
            break;
        }
        let m = insn.mnemonic();
        if matches!(m, Mnemonic::Lea | Mnemonic::Mov)
            && insn.op_count() >= 2
            && insn.op0_kind() == OpKind::Register
            && insn.op0_register() == Register::RCX
            && insn.op1_kind() == OpKind::Memory
        {
            let base = insn.memory_base();
            let reg_name = match base {
                Register::RBP => Some("rbp"),
                Register::RSP => Some("rsp"),
                Register::RDX => Some("rdx"),
                _ => None,
            };
            if let Some(name) = reg_name {
                stack_off = Some((name, insn.memory_displacement64() as i64));
            }
        } else if m == Mnemonic::Add
            && insn.op_count() >= 2
            && insn.op0_kind() == OpKind::Register
            && insn.op0_register() == Register::RCX
            && matches!(
                insn.op1_kind(),
                OpKind::Immediate8to64 | OpKind::Immediate32to64
            )
            && stack_off.is_none()
        {
            stack_off = Some(("frame", insn.immediate64() as i64));
        }
        if m == Mnemonic::Call && insn.is_call_near() {
            dtor_va = Some(insn.near_branch_target());
            break;
        }
        if m == Mnemonic::Jmp && insn.is_jmp_short_or_near() {
            let tgt = insn.near_branch_target();
            if tgt < funclet_va || tgt >= funclet_va + FUNCLET_MAX_BYTES as u64 {
                dtor_va = Some(tgt);
                break;
            }
        }
        if matches!(m, Mnemonic::Ret | Mnemonic::Int3) {
            break;
        }
    }
    (dtor_va, stack_off)
}

fn parse_eh_func_info_uncached(orig: &OrigImage, address: u64) -> Option<EhFuncInfo> {
    let pdata = lookup_pdata_entry(orig, address)?;
    let (handler_va, data_va) = resolve_unwind_handler(orig, pdata.unwind_va)?;
    let base = orig.image_base();

    // `__CxxFrameHandler3` and `__GSHandlerCheck_EH` both store `FuncInfo` RVA at `ExceptionData+0`;
    // defensively probe `+4` if `+0` is not a valid `FuncInfo` magic.
    let mut func_info_va = None;
    for off in [0u64, 4u64] {
        let Some(rva) = read_u32(orig, data_va + off) else {
            continue;
        };
        if rva == 0 {
            continue;
        }
        let candidate = base.checked_add(u64::from(rva))?;
        if let Some(magic) = read_u32(orig, candidate)
            && is_valid_funcinfo_magic(magic)
        {
            func_info_va = Some(candidate);
            break;
        }
    }
    let func_info_va = func_info_va?;
    let magic = read_u32(orig, func_info_va)?;
    let max_state = read_i32(orig, func_info_va + 4)?;
    if max_state < 0 || max_state as usize > MAX_UNWIND_STATES {
        return None;
    }
    let disp_unwind_map = read_u32(orig, func_info_va + 8)?;
    let n_try_blocks = read_u32(orig, func_info_va + 12)? as usize;
    let disp_try_map = read_u32(orig, func_info_va + 16)?;
    let n_ip_map = read_u32(orig, func_info_va + 20)? as usize;
    let disp_ip_map = read_u32(orig, func_info_va + 24)?;
    let unwind_help_disp = read_i32(orig, func_info_va + 28)?;
    let magic_base = magic & FUNCINFO_MAGIC_MASK;
    let eh_flags = if magic_base >= 0x1993_0522 {
        read_u32(orig, func_info_va + 36).unwrap_or(0)
    } else {
        0
    };

    let mut unwind_map = Vec::with_capacity(max_state as usize);
    if max_state > 0 && disp_unwind_map != 0 {
        let map_va = base.checked_add(u64::from(disp_unwind_map))?;
        for state in 0..max_state {
            let entry_va = map_va.checked_add((state as u64) * 8)?;
            let to_state = read_i32(orig, entry_va)?;
            let action_rva = read_u32(orig, entry_va + 4)?;
            let funclet_va = if action_rva != 0 {
                base.checked_add(u64::from(action_rva)).unwrap_or(0)
            } else {
                0
            };
            let (dtor_va, stack_offset) = analyze_cleanup_funclet(orig, funclet_va);
            unwind_map.push(EhUnwindEntry {
                state,
                to_state,
                funclet_va,
                dtor_va,
                stack_offset,
            });
        }
    }

    let mut try_blocks = Vec::new();
    if n_try_blocks > 0 && n_try_blocks <= MAX_TRY_BLOCKS && disp_try_map != 0 {
        let map_va = base.checked_add(u64::from(disp_try_map))?;
        for idx in 0..n_try_blocks {
            let entry_va = map_va.checked_add((idx as u64) * 20)?;
            let Some(try_low) = read_i32(orig, entry_va) else {
                break;
            };
            let try_high = read_i32(orig, entry_va + 4).unwrap_or(try_low);
            let catch_high = read_i32(orig, entry_va + 8).unwrap_or(try_high);
            let n_catches = read_i32(orig, entry_va + 12).unwrap_or(0).max(0) as usize;
            let disp_handlers = read_u32(orig, entry_va + 16).unwrap_or(0);
            let mut handlers = Vec::new();
            if n_catches > 0 && disp_handlers != 0 {
                let h_base = base.saturating_add(u64::from(disp_handlers));
                for h_idx in 0..n_catches.min(MAX_CATCHES_PER_TRY) {
                    let hva = h_base.saturating_add((h_idx as u64) * 20);
                    let Some(adjectives) = read_u32(orig, hva) else {
                        break;
                    };
                    let type_rva = read_u32(orig, hva + 4).unwrap_or(0);
                    let catch_obj_disp = read_i32(orig, hva + 8).unwrap_or(0);
                    let handler_rva = read_u32(orig, hva + 12).unwrap_or(0);
                    handlers.push(EhCatchHandler {
                        adjectives,
                        type_va: if type_rva != 0 {
                            base.saturating_add(u64::from(type_rva))
                        } else {
                            0
                        },
                        catch_obj_disp,
                        handler_va: if handler_rva != 0 {
                            base.saturating_add(u64::from(handler_rva))
                        } else {
                            0
                        },
                    });
                }
            }
            try_blocks.push(EhTryBlock {
                try_low,
                try_high,
                catch_high,
                handlers,
            });
        }
    }

    let mut ip_to_state = Vec::new();
    if n_ip_map > 0 && disp_ip_map != 0 {
        let map_va = base.saturating_add(u64::from(disp_ip_map));
        for idx in 0..n_ip_map.min(MAX_IP_MAP_ENTRIES) {
            let eva = map_va.saturating_add((idx as u64) * 8);
            let Some(pc_rva) = read_u32(orig, eva) else {
                break;
            };
            let Some(state) = read_i32(orig, eva + 4) else {
                break;
            };
            ip_to_state.push(EhIpState {
                pc_va: base.saturating_add(u64::from(pc_rva)),
                state,
            });
        }
    }

    Some(EhFuncInfo {
        func_va: address,
        handler_va,
        func_info_va,
        magic,
        max_state,
        unwind_help_disp,
        eh_flags,
        unwind_map,
        try_blocks,
        ip_to_state,
    })
}

/// Parses and caches MSVC C++ EH [`EhFuncInfo`] for `address` from `orig`'s `.pdata`/`.xdata`.
pub fn parse_eh_func_info(orig: &OrigImage, address: u64) -> Option<Arc<EhFuncInfo>> {
    type EhCache = HashMap<(u64, u64), Option<Arc<EhFuncInfo>>>;
    static CACHE: OnceLock<RwLock<EhCache>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    let key = (orig.id(), address);
    if let Some(hit) = cache
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .cloned()
    {
        return hit;
    }
    let parsed = parse_eh_func_info_uncached(orig, address).map(Arc::new);
    let mut guard = cache.write().unwrap_or_else(|e| e.into_inner());
    if guard.len() >= 8192 {
        guard.clear();
    }
    guard.entry(key).or_insert_with(|| parsed.clone()).clone()
}

/// Formats a compact `# MSVC C++ EH Object-Lifetime Skeleton` markdown section for placement
/// strictly below `# Task` (empty string when `address` has no MSVC C++ `FuncInfo`).
pub fn build_eh_skeleton(
    orig: &OrigImage,
    address: u64,
    annotate_callee: impl Fn(u64) -> Option<String>,
) -> String {
    let Some(info) = parse_eh_func_info(orig, address) else {
        return String::new();
    };
    let mut lines = Vec::new();
    lines.push("# MSVC C++ EH Object-Lifetime Skeleton".to_string());
    lines.push(format!(
        "- FuncInfo `{:#x}` (magic `{:#x}`, maxState={}, tryBlocks={}, ehFlags={:#x}, unwindHelp={:+x})",
        info.func_info_va,
        info.magic & FUNCINFO_MAGIC_MASK,
        info.max_state,
        info.try_blocks.len(),
        info.eh_flags,
        info.unwind_help_disp
    ));
    if !info.unwind_map.is_empty() {
        lines.push("- RAII unwind states (declare stack objects in state order so MSVC emits matching unwind map):".to_string());
        for entry in info.unwind_map.iter().take(24) {
            let loc = match entry.stack_offset {
                Some((reg, disp)) if disp >= 0 => format!(" [{reg}+{disp:#x}]"),
                Some((reg, disp)) => format!(" [{reg}-{:#x}]", disp.unsigned_abs()),
                None => String::new(),
            };
            let action = match (entry.dtor_va, entry.funclet_va) {
                (Some(dtor), _) => match annotate_callee(dtor) {
                    Some(note) => format!("dtor `FUN_{dtor:x}` ({note})"),
                    None => format!("dtor `FUN_{dtor:x}`"),
                },
                (None, fva) if fva != 0 => format!("funclet `{fva:#x}`"),
                _ => "scope marker (no dtor)".to_string(),
            };
            lines.push(format!(
                "  - state {} -> {}: {action}{loc}",
                entry.state, entry.to_state
            ));
        }
        if info.unwind_map.len() > 24 {
            lines.push(format!(
                "  - *(+{} more unwind states)*",
                info.unwind_map.len() - 24
            ));
        }
    }
    if !info.try_blocks.is_empty() {
        lines.push("- `try`/`catch` regions:".to_string());
        for tb in info.try_blocks.iter().take(12) {
            let catches: Vec<String> = tb
                .handlers
                .iter()
                .map(|h| {
                    if h.type_va == 0 {
                        format!("catch(...)@{:#x}", h.handler_va)
                    } else {
                        format!("catch(type:{:#x})@{:#x}", h.type_va, h.handler_va)
                    }
                })
                .collect();
            lines.push(format!(
                "  - try states {}..={} (catchHigh={}): {}",
                tb.try_low,
                tb.try_high,
                tb.catch_high,
                if catches.is_empty() {
                    "no handlers".to_string()
                } else {
                    catches.join(", ")
                }
            ));
        }
    }
    lines.join("\n")
}
