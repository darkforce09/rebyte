//! Deterministic x86-64 call-site register-write arity census for unverified callees.
//!
//! Scans up to 6 callers of an unverified callee in `OrigImage`, walks backward up to 8
//! instructions before each direct `call <callee>`, and summarizes observed Win64 integer
//! (`RCX/RDX/R8/R9`), float (`XMM0..XMM3`), and stack (`[rsp+0x20+]`) argument writes.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind, Register};

use super::call_graph::callees;
use super::database_access::ghidra_functions;
use crate::engines::binary::orig_image::OrigImage;

const MAX_CALLERS_PER_CALLEE: usize = 6;
const LOOKBACK_INSNS: usize = 8;

type ReverseCallMap = HashMap<u64, Vec<u64>>;

/// Reverse call graph (`callee -> callers`) built lazily once per process from `callees()`.
static CALLERS_CACHE: OnceLock<Mutex<Option<Arc<ReverseCallMap>>>> = OnceLock::new();

fn callers_of(callee: u64) -> Vec<u64> {
    let lock = CALLERS_CACHE.get_or_init(|| Mutex::new(None));
    let map = {
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref cached) = *guard {
            Arc::clone(cached)
        } else {
            let mut rev: HashMap<u64, Vec<u64>> = HashMap::new();
            if let Ok(graph) = callees() {
                for (&caller, targets) in graph.iter() {
                    for &t in targets {
                        rev.entry(t).or_default().push(caller);
                    }
                }
            }
            for list in rev.values_mut() {
                list.sort_unstable();
            }
            let built = Arc::new(rev);
            *guard = Some(Arc::clone(&built));
            built
        }
    };
    map.get(&callee).cloned().unwrap_or_default()
}

/// Observed Win64 argument register writes aggregated across callers of one callee.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArityCensus {
    pub sites: usize,
    pub int_slots: BTreeSet<u8>,
    pub float_slots: BTreeSet<u8>,
    pub uses_stack_args: bool,
}

impl ArityCensus {
    /// Formats a concise 1-line empirical Win64 ABI hint, or `None` when fewer than 1 site was seen.
    pub fn format_hint(&self) -> Option<String> {
        if self.sites == 0 {
            return None;
        }
        const INT_NAMES: [&str; 4] = ["RCX", "RDX", "R8", "R9"];
        const FLT_NAMES: [&str; 4] = ["XMM0", "XMM1", "XMM2", "XMM3"];
        let ints: Vec<&str> = self
            .int_slots
            .iter()
            .filter_map(|&i| INT_NAMES.get(usize::from(i)).copied())
            .collect();
        let flts: Vec<&str> = self
            .float_slots
            .iter()
            .filter_map(|&i| FLT_NAMES.get(usize::from(i)).copied())
            .collect();
        let mut parts = Vec::new();
        if !ints.is_empty() {
            parts.push(format!("int=[{}]", ints.join(", ")));
        }
        if !flts.is_empty() {
            parts.push(format!("float=[{}]", flts.join(", ")));
        }
        if self.uses_stack_args {
            parts.push("stack_args([rsp+0x20+])".to_string());
        }
        if parts.is_empty() {
            parts.push("no register args written".to_string());
        }
        Some(format!(
            "call-site arity census ({} site{}): {}",
            self.sites,
            if self.sites == 1 { "" } else { "s" },
            parts.join(", ")
        ))
    }
}

fn int_arg_slot(reg: Register) -> Option<u8> {
    use Register as R;
    match reg {
        R::RCX | R::ECX | R::CX | R::CL | R::CH => Some(0),
        R::RDX | R::EDX | R::DX | R::DL | R::DH => Some(1),
        R::R8 | R::R8D | R::R8W | R::R8L => Some(2),
        R::R9 | R::R9D | R::R9W | R::R9L => Some(3),
        _ => None,
    }
}

fn float_arg_slot(reg: Register) -> Option<u8> {
    match reg {
        Register::XMM0 => Some(0),
        Register::XMM1 => Some(1),
        Register::XMM2 => Some(2),
        Register::XMM3 => Some(3),
        _ => None,
    }
}

/// Analyzes raw x86-64 bytes of one caller slice `[base_va..]` for direct calls to `callee_va`,
/// recording written Win64 argument registers and stack slots into `census`.
pub fn scan_caller_bytes(base_va: u64, bytes: &[u8], callee_va: u64, census: &mut ArityCensus) {
    if bytes.is_empty() {
        return;
    }
    let mut decoder = Decoder::with_ip(64, bytes, base_va, DecoderOptions::NONE);
    let mut insns = Vec::with_capacity(bytes.len() / 3);
    while decoder.can_decode() {
        insns.push(decoder.decode());
    }
    for (idx, insn) in insns.iter().enumerate() {
        let is_direct_call = insn.mnemonic() == Mnemonic::Call
            && matches!(
                insn.op0_kind(),
                OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64
            )
            && insn.near_branch_target() == callee_va;
        if !is_direct_call {
            continue;
        }
        census.sites += 1;
        let lo = idx.saturating_sub(LOOKBACK_INSNS);
        for prev in insns[lo..idx].iter().rev() {
            if matches!(
                prev.mnemonic(),
                Mnemonic::Call | Mnemonic::Ret | Mnemonic::Jmp
            ) {
                break;
            }
            if prev.op_count() == 0 {
                continue;
            }
            match prev.op0_kind() {
                OpKind::Register => {
                    let r = prev.op0_register();
                    if matches!(prev.mnemonic(), Mnemonic::Cmp | Mnemonic::Test) {
                        continue;
                    }
                    if let Some(slot) = int_arg_slot(r) {
                        census.int_slots.insert(slot);
                    } else if let Some(slot) = float_arg_slot(r) {
                        census.float_slots.insert(slot);
                    }
                }
                OpKind::Memory
                    if prev.memory_base() == Register::RSP
                        && prev.memory_index() == Register::None
                        && prev.memory_displacement64() >= 0x20
                        && prev.memory_displacement64() <= 0x60
                        && matches!(
                            prev.mnemonic(),
                            Mnemonic::Mov
                                | Mnemonic::Movss
                                | Mnemonic::Movsd
                                | Mnemonic::Movaps
                                | Mnemonic::Movups
                        ) =>
                {
                    census.uses_stack_args = true;
                }
                _ => {}
            }
        }
    }
}

/// Computes an empirical call-site arity census for `callee_va` across up to 6 callers in `image`.
pub fn arity_census_for(image: &OrigImage, callee_va: u64) -> ArityCensus {
    let mut census = ArityCensus::default();
    let callers = callers_of(callee_va);
    if callers.is_empty() {
        return census;
    }
    let Ok(fn_meta) = ghidra_functions() else {
        return census;
    };
    for caller in callers.into_iter().take(MAX_CALLERS_PER_CALLEE) {
        let size = fn_meta
            .get(&caller)
            .map(|r| r.bytes.min(8192) as usize)
            .unwrap_or(0);
        if size == 0 {
            continue;
        }
        if let Some(bytes) = image.slice_at(caller, size) {
            scan_caller_bytes(caller, bytes, callee_va, &mut census);
        }
    }
    census
}
