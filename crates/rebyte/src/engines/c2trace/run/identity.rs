//! Object-file identity: proves a traced compile produced exactly the stock compile's output.
//!
//! Every section must match by name, flags, bytes and relocations (relocation symbols compared by
//! name). Only `.debug$*` and `.chks64` are skipped: with `/Z7` they embed the path of the
//! `cl.exe` that ran, which differs between the stock and staged toolchains.

use crate::engines::binary::object_file::ObjectFile;

/// Outcome of a successful identity check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectIdentity {
    /// Sections compared byte for byte.
    pub sections_checked: usize,
    /// Code bytes compared.
    pub code_bytes: usize,
}

fn skipped(name: &str) -> bool {
    name.starts_with(".debug$") || name == ".chks64"
}

fn symbol_name(obj: &ObjectFile, index: u32) -> &str {
    obj.symbols
        .get(index as usize)
        .and_then(Option::as_ref)
        .map_or("", |symbol| symbol.name.as_str())
}

/// Compares two object files; `Err` names the first difference.
pub fn compare_objects(stock: &[u8], test: &[u8]) -> Result<ObjectIdentity, String> {
    let a = ObjectFile::from_bytes(stock).map_err(|error| format!("stock object: {error}"))?;
    let b = ObjectFile::from_bytes(test).map_err(|error| format!("traced object: {error}"))?;
    if a.sections.len() != b.sections.len() {
        return Err(format!(
            "section count differs: {} vs {}",
            a.sections.len(),
            b.sections.len()
        ));
    }
    let mut identity = ObjectIdentity {
        sections_checked: 0,
        code_bytes: 0,
    };
    for (index, (left, right)) in a.sections.iter().zip(&b.sections).enumerate() {
        if left.name != right.name {
            return Err(format!(
                "section {index} name differs: {} vs {}",
                left.name, right.name
            ));
        }
        if skipped(&left.name) {
            continue;
        }
        if left.flags != right.flags {
            return Err(format!("section {index} ({}) flags differ", left.name));
        }
        if left.data != right.data {
            let at = left
                .data
                .iter()
                .zip(&right.data)
                .position(|(x, y)| x != y)
                .unwrap_or(left.data.len().min(right.data.len()));
            return Err(format!(
                "section {index} ({}) bytes differ at +{at:#x} ({} vs {} bytes)",
                left.name,
                left.data.len(),
                right.data.len()
            ));
        }
        if left.relocs.len() != right.relocs.len() {
            return Err(format!(
                "section {index} ({}) relocation count differs",
                left.name
            ));
        }
        for (x, y) in left.relocs.iter().zip(&right.relocs) {
            if x.offset != y.offset
                || x.kind != y.kind
                || symbol_name(&a, x.symbol) != symbol_name(&b, y.symbol)
            {
                return Err(format!(
                    "section {index} ({}) relocation at +{:#x} differs",
                    left.name, x.offset
                ));
            }
        }
        identity.sections_checked += 1;
        if left.name.starts_with(".text") {
            identity.code_bytes += left.data.len();
        }
    }
    Ok(identity)
}
