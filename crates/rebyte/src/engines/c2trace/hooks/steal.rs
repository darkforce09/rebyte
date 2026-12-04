//! Plans the bytes a hook displaces: whole instructions, checked safe, with relocation descriptors.
//!
//! A hook overwrites 5 bytes at its site with `jmp rel32` to a trampoline. The instructions it
//! covers move into the trampoline, so each one gets a descriptor telling the proxy how to rebuild
//! it there (`c2_proxy.c` kinds 0 to 4). A site is refused when moving it could change behaviour:
//! it is not on an instruction boundary, a displaced instruction cannot run elsewhere (`ret`,
//! `int`, `loop`, `jrcxz`, indirect branches), the detour would run past the function, or any
//! branch of the function lands strictly inside the displaced bytes.

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction};

/// Bytes the detour `jmp rel32` overwrites.
pub const DETOUR_LEN: usize = 5;
/// Most bytes the proxy accepts as displaced (`steal <= 48`).
pub const MAX_STEAL: usize = 48;
/// Most displaced instructions the proxy accepts (`MAX_INSNS`).
pub const MAX_DISPLACED: usize = 12;

/// How the proxy rebuilds one displaced instruction in the trampoline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relocation {
    /// Copied byte for byte (kind 0).
    Copy,
    /// Conditional branch rebuilt as `0F 8x rel32` to the same target (kind 1).
    Jcc {
        /// Condition nibble (`0..=15`).
        condition: u8,
        /// Branch target RVA.
        target_rva: u32,
    },
    /// `jmp rel32` to the same target (kind 2).
    Jmp {
        /// Branch target RVA.
        target_rva: u32,
    },
    /// `call rel32` to the same target (kind 3).
    Call {
        /// Call target RVA.
        target_rva: u32,
    },
    /// Copied with its RIP-relative `disp32` patched to keep pointing at the same address (kind 4).
    RipRelative {
        /// Offset of the `disp32` inside the instruction.
        displacement_offset: u8,
        /// Address the operand refers to, as an RVA.
        target_rva: u32,
    },
}

/// One displaced instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Displaced {
    /// Instruction length in bytes.
    pub len: u8,
    /// How the proxy rebuilds it.
    pub relocation: Relocation,
}

impl Displaced {
    /// The proxy's `i <len> <kind> <cc> <disp_off> <tgt_rva>` descriptor line.
    pub fn descriptor(&self) -> String {
        let (kind, cc, disp, target) = match self.relocation {
            Relocation::Copy => (0, 0, 0, 0),
            Relocation::Jcc {
                condition,
                target_rva,
            } => (1, condition, 0, target_rva),
            Relocation::Jmp { target_rva } => (2, 0, 0, target_rva),
            Relocation::Call { target_rva } => (3, 0, 0, target_rva),
            Relocation::RipRelative {
                displacement_offset,
                target_rva,
            } => (4, 0, displacement_offset, target_rva),
        };
        format!("i {} {kind} {cc} {disp} {target:x}", self.len)
    }
}

/// The displaced bytes of one hook site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StealPlan {
    /// RVA of the hook site.
    pub hook_rva: u32,
    /// Total displaced bytes (at least [`DETOUR_LEN`]).
    pub steal: usize,
    /// Displaced instructions in order.
    pub instructions: Vec<Displaced>,
}

/// Code of the function that contains a hook site.
#[derive(Debug, Clone, Copy)]
pub struct FunctionCode<'a> {
    /// Image base the RVAs are relative to.
    pub image_base: u64,
    /// RVA of the function's first byte.
    pub start_rva: u32,
    /// The function's bytes, up to its end.
    pub bytes: &'a [u8],
}

fn rva_of(image_base: u64, va: u64) -> Result<u32, String> {
    va.checked_sub(image_base)
        .and_then(|rva| u32::try_from(rva).ok())
        .ok_or_else(|| format!("address {va:#x} is outside the image"))
}

fn jcc_condition(bytes: &[u8]) -> Option<u8> {
    match bytes {
        [op, ..] if (0x70..=0x7f).contains(op) => Some(op - 0x70),
        [0x0f, op, ..] if (0x80..=0x8f).contains(op) => Some(op - 0x80),
        _ => None,
    }
}

fn describe(instruction: &Instruction, at_rva: u32) -> String {
    format!("{at_rva:#x}: {:?}", instruction.code())
}

/// Plans the displaced instructions for a hook at `hook_rva` inside `function`.
pub fn plan_steal(function: FunctionCode<'_>, hook_rva: u32) -> Result<StealPlan, String> {
    let start_va = function.image_base + u64::from(function.start_rva);
    let end_rva = function
        .start_rva
        .checked_add(u32::try_from(function.bytes.len()).map_err(|_| "function too large")?)
        .ok_or("function end overflows")?;
    if hook_rva < function.start_rva || hook_rva >= end_rva {
        return Err(format!(
            "{hook_rva:#x} is outside its function {:#x}..{end_rva:#x}",
            function.start_rva
        ));
    }

    let mut decoder = Decoder::with_ip(64, function.bytes, start_va, DecoderOptions::NONE);
    let all: Vec<Instruction> = decoder.iter().collect();
    let hook_va = function.image_base + u64::from(hook_rva);
    if !all.iter().any(|i| i.ip() == hook_va) {
        return Err(format!("{hook_rva:#x} is not on an instruction boundary"));
    }

    let mut decoder = Decoder::with_ip(64, function.bytes, start_va, DecoderOptions::NONE);
    let skip = (hook_va - start_va) as usize;
    decoder
        .set_position(skip)
        .map_err(|error| error.to_string())?;
    decoder.set_ip(hook_va);

    let mut steal = 0usize;
    let mut instructions = Vec::new();
    for _ in 0..MAX_DISPLACED {
        if !decoder.can_decode() {
            break;
        }
        let instruction = decoder.decode();
        let at_rva = rva_of(function.image_base, instruction.ip())?;
        if instruction.is_invalid() {
            return Err(format!("{at_rva:#x}: undecodable bytes"));
        }
        let raw_start = (instruction.ip() - start_va) as usize;
        let raw = &function.bytes[raw_start..raw_start + instruction.len()];
        let relocation = relocate(&decoder, &instruction, raw, function.image_base, at_rva)?;
        instructions.push(Displaced {
            len: instruction.len() as u8,
            relocation,
        });
        steal += instruction.len();
        if steal >= DETOUR_LEN {
            break;
        }
    }
    if steal < DETOUR_LEN {
        return Err(format!(
            "{hook_rva:#x}: fewer than {DETOUR_LEN} bytes before the function ends"
        ));
    }
    if steal > MAX_STEAL {
        return Err(format!(
            "{hook_rva:#x}: {steal} displaced bytes exceed {MAX_STEAL}"
        ));
    }
    if hook_rva as usize + steal > end_rva as usize {
        return Err(format!(
            "{hook_rva:#x}: the {steal}-byte detour runs past the function end {end_rva:#x}"
        ));
    }

    let (low, high) = (hook_va, hook_va + steal as u64);
    for instruction in &all[..] {
        let target = instruction.near_branch_target();
        if target != 0 && target > low && target < high {
            return Err(format!(
                "{} branches into the displaced bytes {hook_rva:#x}..{:#x}",
                describe(instruction, rva_of(function.image_base, instruction.ip())?),
                hook_rva as usize + steal
            ));
        }
    }
    Ok(StealPlan {
        hook_rva,
        steal,
        instructions,
    })
}

fn relocate(
    decoder: &Decoder<'_>,
    instruction: &Instruction,
    raw: &[u8],
    image_base: u64,
    at_rva: u32,
) -> Result<Relocation, String> {
    let flow = instruction.flow_control();
    if matches!(
        flow,
        FlowControl::Return | FlowControl::Interrupt | FlowControl::XbeginXabortXend
    ) || instruction.is_loop()
        || instruction.is_loopcc()
        || instruction.is_jcx_short()
    {
        return Err(format!(
            "{}: cannot be displaced",
            describe(instruction, at_rva)
        ));
    }
    if instruction.is_ip_rel_memory_operand() {
        let offsets = decoder.get_constant_offsets(instruction);
        let offset = offsets.displacement_offset();
        if !offsets.has_displacement() || offsets.displacement_size() != 4 || offset == 0 {
            return Err(format!(
                "{}: unexpected RIP-relative displacement layout",
                describe(instruction, at_rva)
            ));
        }
        if offset + 4 > instruction.len() {
            return Err(format!(
                "{}: displacement past instruction end",
                describe(instruction, at_rva)
            ));
        }
        let disp = i32::from_le_bytes([
            raw[offset],
            raw[offset + 1],
            raw[offset + 2],
            raw[offset + 3],
        ]);
        let next = instruction.next_ip();
        let target = next.wrapping_add_signed(i64::from(disp));
        if target != instruction.ip_rel_memory_address() {
            return Err(format!(
                "{}: displacement decode mismatch",
                describe(instruction, at_rva)
            ));
        }
        return Ok(Relocation::RipRelative {
            displacement_offset: offset as u8,
            target_rva: rva_of(image_base, target)?,
        });
    }
    match flow {
        FlowControl::IndirectBranch | FlowControl::IndirectCall => Err(format!(
            "{}: indirect branch cannot be displaced",
            describe(instruction, at_rva)
        )),
        FlowControl::Call => Ok(Relocation::Call {
            target_rva: rva_of(image_base, instruction.near_branch_target())?,
        }),
        FlowControl::UnconditionalBranch => Ok(Relocation::Jmp {
            target_rva: rva_of(image_base, instruction.near_branch_target())?,
        }),
        FlowControl::ConditionalBranch => {
            let condition = jcc_condition(raw).ok_or_else(|| {
                format!(
                    "{}: unsupported conditional branch",
                    describe(instruction, at_rva)
                )
            })?;
            Ok(Relocation::Jcc {
                condition,
                target_rva: rva_of(image_base, instruction.near_branch_target())?,
            })
        }
        _ => Ok(Relocation::Copy),
    }
}
