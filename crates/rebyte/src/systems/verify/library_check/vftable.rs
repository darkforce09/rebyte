//! Orig vftable address lookup, MSVC mangled vftable-to-class matching, and EH funclet detection.

use std::sync::Arc;

use crate::engines::ghidra_data::vtable_index::{self, VtableMap};

/// Process-wide cache of `vftable_va -> class_name` loaded from the Ghidra database.
pub(crate) fn cached_vtables_by_va() -> Arc<VtableMap> {
    vtable_index::cached_vtables_by_va()
}

/// Checks whether an MSVC mangled vftable symbol (`??_7<Class>@@6B...`) matches a
/// Ghidra class name from `vtables`.
pub fn vftable_symbol_matches_class(mangled_vftable: &str, orig_class: &str) -> bool {
    let Some(rest) = mangled_vftable.strip_prefix("??_7") else {
        return true;
    };
    let Some(end) = rest.find("@@6B") else {
        return false;
    };
    let encoded = &rest[..end];
    if let Some(inner) = encoded.strip_prefix("?$") {
        // Template class vftable: extract template stem plus every concrete identifier
        // (namespace, class, struct, enum, or anonymous-namespace tag) and require all
        // of them to appear in `orig_class`.
        let mut parts = inner.split('@').filter(|s| !s.is_empty());
        let Some(stem) = parts.next() else {
            return false;
        };
        if !orig_class.contains(stem) {
            return false;
        }
        for part in parts {
            if let Some(hex) = part.strip_prefix("?A0x") {
                let anon = format!("_anon_{}", hex.to_ascii_uppercase());
                if !orig_class.contains(&anon) {
                    return false;
                }
                continue;
            }
            if part.starts_with('?') {
                continue;
            }
            // Extract identifier after MSVC type prefix (`W4`, `V`, `U`, or plain namespace).
            let ident = if let Some(at) = part.rfind("W4") {
                &part[at + 2..]
            } else if part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                if let Some(rest) = part.strip_prefix('V').or_else(|| part.strip_prefix('U'))
                    && rest.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                    && rest.len() >= 3
                    && !part.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                {
                    rest
                } else if part.chars().any(|c| c.is_ascii_lowercase()) && part.len() >= 3 {
                    part
                } else {
                    ""
                }
            } else {
                ""
            };
            if ident.len() >= 3
                && ident.chars().any(|c| c.is_ascii_lowercase())
                && !orig_class.contains(ident)
            {
                return false;
            }
        }
        return true;
    }
    // Non-template class: `Sub@Ns1@Ns2` -> `Ns2::Ns1::Sub` (with `?A0x...` -> `_anon_...`).
    let mut segments: Vec<String> = encoded
        .split('@')
        .filter(|s| !s.is_empty())
        .map(|seg| {
            if let Some(hex) = seg.strip_prefix("?A0x") {
                format!("_anon_{}", hex.to_ascii_uppercase())
            } else {
                seg.to_string()
            }
        })
        .collect();
    segments.reverse();
    let expected = segments.join("::");
    !expected.is_empty() && orig_class == expected
}

/// Returns whether a mangled symbol is an MSVC EH funclet (`?dtor$`, `?catch$`, `?fin$`, `?filt$`).
pub(crate) fn is_eh_funclet(symbol: &str) -> bool {
    symbol.starts_with("?dtor$")
        || symbol.starts_with("?catch$")
        || symbol.starts_with("?fin$")
        || symbol.starts_with("?filt$")
}
