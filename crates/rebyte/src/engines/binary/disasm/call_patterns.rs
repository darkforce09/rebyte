//! Call/jump decoding, compared global pointer extraction, result-sign tests, stack probes, and
//! calls that never return.

use capstone::{Capstone, Insn};

use super::engine::{branch_target, read_orig_bytes, rip_target, with_engine};
use crate::engines::binary::orig_image::OrigImage;

/// Decodes the first instruction in `bytes` and returns `(is_call, insn_len)` if it is a
/// `call` (`true`) or `jmp` (`false`), or `None` otherwise (used for CodeView call-site mapping).
pub fn call_or_jmp_info(bytes: &[u8]) -> Option<(bool, usize)> {
    let slice = &bytes[..bytes.len().min(15)];
    if slice.is_empty() {
        return None;
    }
    with_engine(|engine| {
        let insns = engine.disasm_count(slice, 0, 1)?;
        let Some(first) = insns.iter().next() else {
            return Ok(None);
        };
        let mnem = first.mnemonic().unwrap_or("");
        let len = first.bytes().len();
        if mnem == "call" {
            Ok(Some((true, len)))
        } else if mnem == "jmp" {
            Ok(Some((false, len)))
        } else {
            Ok(None)
        }
    })
    .ok()
    .flatten()
}

pub(super) fn compared_addresses_from_insns(
    engine: &Capstone,
    orig: &OrigImage,
    insns: &[Insn<'_>],
) -> Vec<u64> {
    let mut found = std::collections::BTreeSet::new();
    for (index, instruction) in insns.iter().enumerate() {
        if instruction.mnemonic() != Some("lea") {
            continue;
        }
        let Some(target) = rip_target(engine, instruction) else {
            continue;
        };
        if orig.section_of(target).is_none() {
            continue;
        }
        let register = instruction
            .op_str()
            .unwrap_or("")
            .split(',')
            .next()
            .unwrap_or("")
            .trim();
        for later in insns.iter().skip(index + 1).take(3) {
            let mut operands = later.op_str().unwrap_or("").split(',').map(str::trim);
            let first = operands.next();
            if later.mnemonic() == Some("cmp")
                && (first == Some(register) || operands.any(|op| op == register))
            {
                found.insert(target);
                break;
            }
            if first == Some(register) {
                break;
            }
        }
    }
    found.into_iter().collect()
}

/// Addresses the function compares a value with: the targets of its `lea reg, [rip + …]` whose
/// register is an operand of a `cmp` within the next three instructions, before it is written
/// again. `p == &global` is taken only when a seeded pointer is one of these.
pub fn compared_addresses(
    orig: &OrigImage,
    address: u64,
    size: usize,
) -> Result<Vec<u64>, crate::Error> {
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        let instructions = engine.disasm_all(&bytes, address)?;
        Ok(compared_addresses_from_insns(engine, orig, &instructions))
    })
}

/// How many instructions may stand between a call and the `test eax, eax` on its result.
const RESULT_TEST_WINDOW: usize = 4;

/// The index of the `test eax, eax` that tests the result of the call at `call_index`: right
/// after the call, or behind up to [`RESULT_TEST_WINDOW`] instructions that leave `eax` as the
/// call returned it (`movsxd rbx, eax` and `lea rdi, [rsi + 0x2990]` do; a write to `eax`, a
/// further call, a jump or a return end the search).
fn result_test_after(insns: &[Insn<'_>], call_index: usize) -> Option<usize> {
    for (step, next) in insns
        .iter()
        .enumerate()
        .skip(call_index + 1)
        .take(RESULT_TEST_WINDOW + 1)
    {
        let mnemonic = next.mnemonic().unwrap_or("");
        let operands = next.op_str().unwrap_or("");
        if mnemonic == "test" && operands == "eax, eax" {
            return Some(step);
        }
        let leaves_flow = mnemonic == "call" || mnemonic == "ret" || mnemonic.starts_with('j');
        let destination = operands.split(',').next().unwrap_or("").trim();
        let writes_result = matches!(destination, "rax" | "eax" | "ax" | "al" | "ah")
            && !matches!(mnemonic, "cmp" | "test" | "push");
        if leaves_flow || writes_result {
            return None;
        }
    }
    None
}

/// Whether one of the instructions updates a 32-bit counter in memory with a locked instruction:
/// `lock xadd dword ptr […], r32`, `lock dec dword ptr […]` or `lock inc dword ptr […]`. That is
/// how the game counts references to a shared object; what follows usually compares the old
/// count with 1 and frees the object.
pub(super) fn counts_references_from_insns(insns: &[Insn<'_>]) -> bool {
    insns.iter().any(|instruction| {
        matches!(
            instruction.mnemonic(),
            Some("lock xadd" | "lock dec" | "lock inc")
        ) && instruction
            .op_str()
            .is_some_and(|operands| operands.starts_with("dword ptr ["))
    })
}

/// Whether the function at `address` updates a reference count with a locked instruction
/// ([`counts_references_from_insns`]).
pub fn counts_references(
    orig: &OrigImage,
    address: u64,
    size: usize,
) -> Result<bool, crate::Error> {
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        let instructions = engine.disasm_all(&bytes, address)?;
        Ok(counts_references_from_insns(&instructions))
    })
}

pub(super) fn tests_result_sign_from_insns(engine: &Capstone, insns: &[Insn<'_>]) -> bool {
    const SIGNED: [&str; 6] = ["s", "ns", "l", "ge", "le", "g"];
    for (index, instruction) in insns.iter().enumerate() {
        if instruction.mnemonic() != Some("call") || branch_target(engine, instruction).is_some() {
            continue;
        }
        let Some(test_index) = result_test_after(insns, index) else {
            continue;
        };
        let reads_sign = insns.iter().skip(test_index + 1).take(2).any(|later| {
            let mnemonic = later.mnemonic().unwrap_or("");
            ["j", "cmov", "set"].iter().any(|kind| {
                mnemonic
                    .strip_prefix(kind)
                    .is_some_and(|condition| SIGNED.contains(&condition))
            })
        });
        if reads_sign {
            return true;
        }
    }
    false
}

/// Whether the function tests the sign of an indirect call's result: a `call` through a register
/// or memory, `test eax, eax` on its result ([`result_test_after`]), and within the next two instructions a jump, a
/// conditional move or a set that reads the sign. A comparator handed to a sort is called this
/// way, and `cmp(a, b) < 0` is taken only when a stand-in result is negative.
pub fn tests_result_sign(
    orig: &OrigImage,
    address: u64,
    size: usize,
) -> Result<bool, crate::Error> {
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        let instructions = engine.disasm_all(&bytes, address)?;
        Ok(tests_result_sign_from_insns(engine, &instructions))
    })
}

/// The compiler's stack probe (`__chkstk`), byte for byte. A function with a frame of a page or
/// more calls it with the frame's size in `rax` before it moves the stack pointer down. The
/// probe saves `r10` and `r11`, touches every page between the stack's committed end
/// (`gs:[0x10]`) and the frame's low end, so the system commits them in order, restores the two
/// registers and returns: no register differs afterwards.
pub const STACK_PROBE: [u8; 78] = [
    0x48, 0x83, 0xec, 0x10, 0x4c, 0x89, 0x14, 0x24, 0x4c, 0x89, 0x5c, 0x24, 0x08, 0x4d, 0x33, 0xdb,
    0x4c, 0x8d, 0x54, 0x24, 0x18, 0x4c, 0x2b, 0xd0, 0x4d, 0x0f, 0x42, 0xd3, 0x65, 0x4c, 0x8b, 0x1c,
    0x25, 0x10, 0x00, 0x00, 0x00, 0x4d, 0x3b, 0xd3, 0x73, 0x16, 0x66, 0x41, 0x81, 0xe2, 0x00, 0xf0,
    0x4d, 0x8d, 0x9b, 0x00, 0xf0, 0xff, 0xff, 0x41, 0xc6, 0x03, 0x00, 0x4d, 0x3b, 0xd3, 0x75, 0xf0,
    0x4c, 0x8b, 0x14, 0x24, 0x4c, 0x8b, 0x5c, 0x24, 0x08, 0x48, 0x83, 0xc4, 0x10, 0xc3,
];

pub(super) fn stack_probes_from_insns(
    engine: &Capstone,
    orig: &OrigImage,
    insns: &[Insn<'_>],
) -> Vec<u64> {
    let mut found = std::collections::BTreeSet::new();
    for instruction in insns {
        if instruction.mnemonic() == Some("call")
            && let Some(target) = branch_target(engine, instruction)
            && orig.bytes_eq(target as u64, &STACK_PROBE)
        {
            found.insert(target as u64);
        }
    }
    found.into_iter().collect()
}

/// The targets of the function's direct calls that never return. The compiler emits nothing the
/// call could return to: `int3` padding or the function's end at `end` follows it.
pub(super) fn noreturn_targets_from_insns(
    engine: &Capstone,
    orig: &OrigImage,
    insns: &[Insn<'_>],
    end: u64,
) -> Vec<u64> {
    let mut found = std::collections::BTreeSet::new();
    for instruction in insns {
        if instruction.mnemonic() != Some("call") {
            continue;
        }
        let Some(target) = branch_target(engine, instruction) else {
            continue;
        };
        let after = instruction.address() + instruction.bytes().len() as u64;
        if after >= end || orig.bytes_eq(after, &[0xcc]) {
            found.insert(target as u64);
        }
    }
    found.into_iter().collect()
}

/// The stack probes the function calls: the targets of its direct calls that hold
/// [`STACK_PROBE`].
pub fn stack_probes(orig: &OrigImage, address: u64, size: usize) -> Result<Vec<u64>, crate::Error> {
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        let insns = engine.disasm_all(&bytes, address)?;
        Ok(stack_probes_from_insns(engine, orig, &insns))
    })
}
