//! Code emission: the encoder, the `/FA` listing printer, and the IL tuple fields they read.

/// `EncEmitFunc(FUNC*)`: encodes one function.
pub const ENC_EMIT_FUNC: u32 = 0x001b_0330;
/// `LiPrintInstr(FUNC*, Tuple*, long* offset, initil**)`: with `/FA`, called once per emitted
/// tuple in emission order; `*offset` is the tuple's code offset.
pub const LI_PRINT_INSTR: u32 = 0x0050_7430;

/// IL tuple field offsets.
pub mod tuple {
    /// Next tuple (one forward chain across all blocks of a function).
    pub const NEXT: u32 = 0x0;
    /// Opcode index (u32) into the opcode-name table.
    pub const OPCODE: u32 = 0x8;
    /// Condition code (u8) of compares and conditional jumps.
    pub const CONDITION: u32 = 0x20;
}
