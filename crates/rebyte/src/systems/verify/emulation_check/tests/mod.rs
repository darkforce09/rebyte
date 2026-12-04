mod indirect_calls;
mod verdicts;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use super::runner::run_diff::STACK_PROBE_NAME;
use super::{Options, Report, Target, check};
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;

pub(crate) const ADDRESS: u64 = IMAGE_BASE + 0x1000;
pub(crate) const NAME: &str = "?f_FUN_140001000";

pub(crate) fn image_with(code: &[u8]) -> Arc<OrigImage> {
    let mut data = vec![0u8; 0x600];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let at = 0x80 + 24 + 0xf0;
    data[at + 8..at + 12].copy_from_slice(&0x100u32.to_le_bytes());
    data[at + 12..at + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    data[at + 16..at + 20].copy_from_slice(&0x100u32.to_le_bytes());
    data[at + 20..at + 24].copy_from_slice(&0x400u32.to_le_bytes());
    data[at + 36..at + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    data[0x400..0x400 + code.len()].copy_from_slice(code);
    Arc::new(OrigImage::from_bytes(data).expect("parse the fixture"))
}

pub(crate) fn object_with(code: &[u8]) -> ObjectFile {
    let mut data = vec![0u8; 0x200];
    data[0..2].copy_from_slice(&0x8664u16.to_le_bytes());
    data[2..4].copy_from_slice(&1u16.to_le_bytes());
    data[8..12].copy_from_slice(&0x120u32.to_le_bytes());
    data[12..16].copy_from_slice(&1u32.to_le_bytes());
    data[20..28].copy_from_slice(b".text\0\0\0");
    data[36..40].copy_from_slice(&(code.len() as u32).to_le_bytes());
    data[40..44].copy_from_slice(&0x100u32.to_le_bytes());
    data[52..54].copy_from_slice(&0u16.to_le_bytes());
    data[56..60].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    data[0x100..0x100 + code.len()].copy_from_slice(code);
    data[0x120..0x124].copy_from_slice(&0u32.to_le_bytes());
    data[0x124..0x128].copy_from_slice(&4u32.to_le_bytes());
    data[0x12c..0x12e].copy_from_slice(&1i16.to_le_bytes());
    data[0x12e..0x130].copy_from_slice(&0x20u16.to_le_bytes());
    data[0x130] = 2;
    let name = format!("{NAME}\0");
    data[0x132..0x136].copy_from_slice(&(4 + name.len() as u32).to_le_bytes());
    data[0x136..0x136 + name.len()].copy_from_slice(name.as_bytes());
    ObjectFile::from_bytes(&data).expect("parse the fixture")
}

pub(crate) fn undecorated() -> HashMap<String, String> {
    HashMap::from([(NAME.to_string(), "int __cdecl f(int)".to_string())])
}

/// An object like [`object_with`]'s whose code calls the undefined `__chkstk`: a second symbol,
/// and one rel32 relocation to it at offset `field`.
pub(crate) fn object_calling_the_probe(code: &[u8], field: u32) -> ObjectFile {
    let mut data = vec![0u8; 0x200];
    data[0..2].copy_from_slice(&0x8664u16.to_le_bytes());
    data[2..4].copy_from_slice(&1u16.to_le_bytes());
    data[8..12].copy_from_slice(&0x120u32.to_le_bytes());
    data[12..16].copy_from_slice(&2u32.to_le_bytes());
    data[20..28].copy_from_slice(b".text\0\0\0");
    data[36..40].copy_from_slice(&(code.len() as u32).to_le_bytes());
    data[40..44].copy_from_slice(&0x100u32.to_le_bytes());
    data[44..48].copy_from_slice(&0xe0u32.to_le_bytes());
    data[52..54].copy_from_slice(&1u16.to_le_bytes());
    data[56..60].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    data[0xe0..0xe4].copy_from_slice(&field.to_le_bytes());
    data[0xe4..0xe8].copy_from_slice(&1u32.to_le_bytes());
    data[0xe8..0xea].copy_from_slice(&4u16.to_le_bytes());
    data[0x100..0x100 + code.len()].copy_from_slice(code);
    data[0x124..0x128].copy_from_slice(&4u32.to_le_bytes());
    data[0x12c..0x12e].copy_from_slice(&1i16.to_le_bytes());
    data[0x12e..0x130].copy_from_slice(&0x20u16.to_le_bytes());
    data[0x130] = 2;
    data[0x132..0x13a].copy_from_slice(STACK_PROBE_NAME.as_bytes());
    data[0x142] = 2;
    let name = format!("{NAME}\0");
    data[0x144..0x148].copy_from_slice(&(4 + name.len() as u32).to_le_bytes());
    data[0x148..0x148 + name.len()].copy_from_slice(name.as_bytes());
    ObjectFile::from_bytes(&data).expect("parse the fixture")
}

pub(crate) fn check_case(orig_code: &[u8], recomp_code: &[u8], cache: Option<&Path>) -> Report {
    check_object(orig_code, orig_code.len(), &object_with(recomp_code), cache)
}

/// Checks `coff` against the first `size` bytes of `orig_code`; the rest of it is other code
/// of the orig.
pub(crate) fn check_object(
    orig_code: &[u8],
    size: usize,
    coff: &ObjectFile,
    cache: Option<&Path>,
) -> Report {
    let orig = image_with(orig_code);
    let symbols = HashMap::new();
    let undecorated = undecorated();
    let options = Options {
        runs: 250,
        min_runs: 250,
        min_coverage: 1.0,
        seconds: 60.0,
        strict_float: false,
    };
    check(
        coff,
        &orig,
        &Target {
            address: ADDRESS,
            size,
            decorated: "",
            symbols: &symbols,
            undecorated: &undecorated,
            export: Path::new(""),
            cache,
            options: &options,
            progress: None,
        },
    )
    .expect("check")
}

/// A function with a two-page frame that returns its first argument through the frame's
/// lowest cell, or its second when `wrong`; `target` is the rel32 of its call to the probe.
pub(crate) fn framed(target: u32, wrong: bool) -> Vec<u8> {
    let store: [u8; 3] = if wrong {
        [0x89, 0x14, 0x24] // mov [rsp], edx
    } else {
        [0x89, 0x0c, 0x24] // mov [rsp], ecx
    };
    [
        &[0xb8, 0x00, 0x20, 0x00, 0x00][..], // mov eax, 0x2000
        &[0xe8][..],                         // call the probe
        &target.to_le_bytes()[..],
        &[0x48, 0x2b, 0xe0][..], // sub rsp, rax
        &store[..],
        &[0x8b, 0x04, 0x24][..],                         // mov eax, [rsp]
        &[0x48, 0x81, 0xc4, 0x00, 0x20, 0x00, 0x00][..], // add rsp, 0x2000
        &[0xc3][..],
    ]
    .concat()
}

/// The orig's side of the stack-probe cases: [`framed`], then the probe at offset 0x40.
pub(crate) fn framed_orig() -> (Vec<u8>, usize) {
    let mut code = framed(0x36, false);
    let size = code.len();
    code.resize(0x40, 0xcc);
    code.extend_from_slice(&disasm::STACK_PROBE);
    (code, size)
}
