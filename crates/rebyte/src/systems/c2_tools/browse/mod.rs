//! `rebyte c2 symbols` and `rebyte c2 dis`: search the back end's public symbols and read its code.

use std::fmt::Write as _;

use regex::Regex;

use crate::Error;
use crate::engines::binary::disasm;
use crate::engines::c2trace::symbols::C2Image;
use crate::engines::msvc;

/// Symbols whose decorated or demangled name matches `pattern`, as report lines
/// (`rva kind size module name  demangled`), at most `limit`.
pub fn search(image: &C2Image, pattern: &str, limit: usize) -> Result<String, Error> {
    let regex =
        Regex::new(pattern).map_err(|error| Error::Service(format!("bad pattern: {error}")))?;
    let hits: Vec<_> = image
        .symbols
        .symbols()
        .iter()
        .filter(|symbol| regex.is_match(&symbol.mangled))
        .take(limit)
        .collect();
    let names: Vec<String> = hits.iter().map(|symbol| symbol.mangled.clone()).collect();
    let demangled = msvc::demangle(&names).unwrap_or_default();
    let mut out = String::new();
    for symbol in &hits {
        let _ = write!(
            out,
            "{:8x} {:4} {:6} {:24} {}",
            symbol.rva,
            symbol.kind.as_str(),
            symbol.size,
            symbol.module,
            symbol.mangled
        );
        if let Some(plain) = demangled.get(&symbol.mangled) {
            let _ = write!(out, "  {plain}");
        }
        out.push('\n');
    }
    let _ = writeln!(out, "# {} match(es) shown", hits.len());
    Ok(out)
}

/// Disassembles `count` instructions of `site` (symbol or RVA) starting `offset` bytes in.
pub fn disassemble(
    image: &C2Image,
    site: &str,
    offset: u32,
    count: usize,
) -> Result<String, Error> {
    let (rva, symbol) = image
        .symbols
        .resolve(site, image.image_base())
        .map_err(Error::Service)?;
    let start = rva + offset;
    let (_, end, label) = image.containing_function(start);
    let span = (end.saturating_sub(start) as usize)
        .max(count.saturating_mul(15))
        .clamp(16, 64 * 1024);
    let base = image.image_base();
    let bytes = image.bytes(start, span);
    let mut out = format!(
        "# {} +{offset:#x} (rva {start:x}), .pdata range ends at {end:x}\n",
        symbol.map_or(label.as_str(), |s| s.mangled.as_str()),
    );
    disasm::with_engine(|engine| {
        for instruction in engine
            .disasm_all(&bytes, base + u64::from(start))?
            .iter()
            .take(count)
        {
            let address = instruction.address() - base;
            let note = image
                .symbols
                .at(address as u32)
                .filter(|_| address != u64::from(start))
                .map(|s| format!("    ; {}", s.mangled))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{address:8x}: {} {}{note}",
                instruction.mnemonic().unwrap_or(""),
                instruction.op_str().unwrap_or("")
            );
        }
        Ok::<(), Error>(())
    })?;
    Ok(out)
}
