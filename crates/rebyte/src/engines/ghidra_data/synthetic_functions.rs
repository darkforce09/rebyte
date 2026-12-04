//! Classifies compiler-synthesized functions such as import thunks, deleting destructors, and adjustor thunks.

use std::collections::HashMap;
#[cfg(test)]
use std::path::Path;

#[cfg(test)]
use super::database_access::pseudo_c_batch_in;
use super::database_access::{orig_image, pseudo_c, pseudo_c_batch};
use crate::engines::binary::orig_image::OrigImage;

/// Returns the synthetic-function reason for `address`, or an empty string if normal code.
pub fn synthetic_reason(address: u64, size: u64) -> Result<String, crate::Error> {
    let image = orig_image()?;
    if size == 6 && image.bytes_eq(address, b"\xff\x25") {
        return Ok("import thunk".to_string());
    }
    let body = pseudo_c(address)?;
    Ok(synthetic_reason_from_pseudo(size, &body).to_string())
}

/// Batch-classifies `(address, size)` pairs, returning a map from synthetic function address
/// to its non-empty reason (normal functions are omitted).
pub fn synthetic_reasons_batch(
    rows: &[(u64, u64)],
) -> Result<HashMap<u64, &'static str>, crate::Error> {
    if rows.is_empty() {
        return Ok(HashMap::new());
    }
    let image = orig_image()?;
    synthetic_reasons_batch_with(rows, &image, pseudo_c_batch)
}

#[cfg(test)]
pub(super) fn synthetic_reasons_batch_in(
    ghidra_db: &Path,
    image: &OrigImage,
    rows: &[(u64, u64)],
) -> Result<HashMap<u64, &'static str>, crate::Error> {
    if rows.is_empty() {
        return Ok(HashMap::new());
    }
    synthetic_reasons_batch_with(rows, image, |addrs| pseudo_c_batch_in(ghidra_db, addrs))
}

fn synthetic_reasons_batch_with(
    rows: &[(u64, u64)],
    image: &OrigImage,
    fetch_pseudo: impl FnOnce(&[u64]) -> Result<HashMap<u64, String>, crate::Error>,
) -> Result<HashMap<u64, &'static str>, crate::Error> {
    let mut out = HashMap::new();
    let mut pending: Vec<(u64, u64)> = Vec::new();
    for &(address, size) in rows {
        if size == 6 && image.bytes_eq(address, b"\xff\x25") {
            out.insert(address, "import thunk");
        } else {
            pending.push((address, size));
        }
    }
    if !pending.is_empty() {
        let addrs: Vec<u64> = pending.iter().map(|&(addr, _)| addr).collect();
        let pseudos = fetch_pseudo(&addrs)?;
        for (address, size) in pending {
            if let Some(body) = pseudos.get(&address) {
                let reason = synthetic_reason_from_pseudo(size, body);
                if !reason.is_empty() {
                    out.insert(address, reason);
                }
            }
        }
    }
    Ok(out)
}

/// Classifies `address` as a synthetic function using an explicit image and pseudo-C body.
pub fn synthetic_reason_in(
    address: u64,
    size: u64,
    image: &OrigImage,
    pseudo: &str,
) -> &'static str {
    if size == 6 && image.bytes_eq(address, b"\xff\x25") {
        return "import thunk";
    }
    synthetic_reason_from_pseudo(size, pseudo)
}

fn synthetic_reason_from_pseudo(size: u64, pseudo: &str) -> &'static str {
    if pseudo.contains("if ((param_2 & 1) != 0)") {
        return "deleting destructor";
    }
    if size <= 16 && has_adjustor_call(pseudo) {
        return "adjustor thunk";
    }
    ""
}

/// Checks whether `body` contains a `FUN_14[0-9a-f]{7}(this + -` adjustor-thunk call.
fn has_adjustor_call(body: &str) -> bool {
    let bytes = body.as_bytes();
    let mut at = 0;
    while at + 6 < bytes.len() {
        if let Some(found) = body[at..].find("FUN_14") {
            let pos = at + found + 6;
            let hex = &bytes[pos..pos + 7.min(bytes.len().saturating_sub(pos))];
            if hex.len() == 7
                && hex.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                && body[pos + 7..].starts_with("(this + -")
            {
                return true;
            }
            at = pos;
        } else {
            return false;
        }
    }
    false
}
