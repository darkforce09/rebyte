//! Minimal decoded instruction steps for splitting merged code blocks.

use super::engine::{branch_target, read_orig_bytes, with_engine};
use crate::engines::binary::orig_image::OrigImage;

/// Minimal decoded instruction for splitting merged code blocks without exposing `capstone`.
#[derive(Debug, Clone)]
pub struct JumpStep {
    pub address: u64,
    pub bytes: u64,
    pub mnemonic: String,
    pub jump: Option<u64>,
}

impl JumpStep {
    /// Returns the virtual address immediately following this instruction.
    pub fn end(&self) -> u64 {
        self.address + self.bytes
    }

    /// Returns `true` when this instruction unconditionally exits the block (`jmp` or `ret*`).
    pub fn leaves(&self) -> bool {
        self.mnemonic == "jmp" || self.mnemonic.starts_with("ret")
    }
}

/// Decodes `size` bytes at `address` into [`JumpStep`] entries.
pub fn decode_jumps(
    orig: &OrigImage,
    address: u64,
    size: u64,
) -> Result<Vec<JumpStep>, crate::Error> {
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size as usize);
        Ok(engine
            .disasm_all(&bytes, address)?
            .iter()
            .map(|instruction| {
                let mnemonic = instruction.mnemonic().unwrap_or("").to_string();
                let jump = mnemonic
                    .starts_with('j')
                    .then(|| branch_target(engine, instruction))
                    .flatten()
                    .map(|target| target as u64);
                JumpStep {
                    address: instruction.address(),
                    bytes: instruction.bytes().len() as u64,
                    mnemonic,
                    jump,
                }
            })
            .collect())
    })
}
