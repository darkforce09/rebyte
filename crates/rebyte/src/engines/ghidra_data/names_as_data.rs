//! Read-only provenance-tagged symbol name hints ("Names as Data") derived from Ghidra symbols,
//! SQF command registrations, RTTI/vtable inheritance, RTTI lambda descriptors, source-file path
//! strings, and unique function strings. Used strictly as prompt comments — never renames
//! `FUN_14...` code symbols (preserving Core Project Law 6).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{OnceLock, RwLock};

use super::class_layout::load_ghidra_layout_index;
use super::database_access::{
    GhidraFn, ghidra_functions, load_ghidra_functions, with_ghidra_db, workspace_ghidra_db,
};

/// Provenance and confidence tier of one read-only name annotation, ordered highest-to-lowest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameOrigin {
    /// Direct non-placeholder symbol name from `analysis.db`.
    GhidraSymbol,
    /// SQF scripting operator handler mined from `InitModuleGameState*`.
    SqfCommand,
    /// Inherited virtual-method name propagated across `(defining_class, this_offset, slot)`.
    VtableInherited,
    /// Exact C++ enclosing method signature mined from an RTTI lambda/local-class descriptor.
    RttiLambdaOwner,
    /// Source-file path string uniquely referenced by this function.
    SourceFile,
    /// Unique non-trivial literal string referenced only by this function.
    UniqueString,
}

impl NameOrigin {
    /// Short human-readable provenance tag rendered inside prompt comments.
    pub fn tag(self) -> &'static str {
        match self {
            Self::GhidraSymbol => "ghidra",
            Self::SqfCommand => "sqf",
            Self::VtableInherited => "vtable-slot",
            Self::RttiLambdaOwner => "rtti-lambda",
            Self::SourceFile => "source-file",
            Self::UniqueString => "string",
        }
    }
}

/// One provenance-tagged read-only symbol name hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameHint {
    pub name: String,
    pub origin: NameOrigin,
}

fn is_placeholder_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return true;
    }
    let tail = trimmed.rsplit("::").next().unwrap_or(trimmed);
    tail.starts_with("FUN_")
        || tail.starts_with("thunk_FUN_")
        || tail.starts_with("vfunc_")
        || tail.starts_with("sub_")
}

#[derive(Default)]
struct NamesIndex {
    hints: HashMap<u64, NameHint>,
}

impl NamesIndex {
    fn build(ghidra_db: &Path) -> Self {
        let fns = ghidra_functions().ok();
        Self {
            hints: build_names_map(ghidra_db, fns.as_deref()),
        }
    }
}

/// Builds provenance-tagged symbol name hints from `ghidra_db` across all 6 provenance tiers:
/// `GhidraSymbol > SqfCommand > VtableInherited > RttiLambdaOwner > SourceFile > UniqueString`.
pub(super) fn build_names_map(
    ghidra_db: &Path,
    fns: Option<&HashMap<u64, GhidraFn>>,
) -> HashMap<u64, NameHint> {
    let mut hints: HashMap<u64, NameHint> = HashMap::new();
    let owned_fns;
    let fns_ref = match fns {
        Some(map) => Some(map),
        None => {
            owned_fns = load_ghidra_functions(ghidra_db).ok();
            owned_fns.as_ref()
        }
    };

    // Tier 1: Direct non-placeholder Ghidra symbol names.
    if let Some(fns) = fns_ref {
        for (&addr, info) in fns.iter() {
            if !is_placeholder_name(&info.name) {
                hints.insert(
                    addr,
                    NameHint {
                        name: info.name.clone(),
                        origin: NameOrigin::GhidraSymbol,
                    },
                );
            }
        }
    }

    // Load mined tables in one thread-local read-only DB session.
    let mined = with_ghidra_db(ghidra_db, |db| {
        let g = db.ghidra();
        Ok((
            g.all_sqf_commands()?,
            g.all_rtti_lambdas()?,
            g.all_unique_function_strings()?,
        ))
    })
    .ok();

    // Tier 2: SQF command handler registrations.
    if let Some((ref sqf_cmds, _, _)) = mined {
        let mut by_handler: BTreeMap<u64, Vec<String>> = BTreeMap::new();
        for cmd in sqf_cmds {
            let label = format!("sqf::{}", cmd.command_name);
            let entry = by_handler.entry(cmd.handler_va).or_default();
            if !entry.contains(&label) {
                entry.push(label);
            }
        }
        for (va, labels) in by_handler {
            let joined = if labels.len() <= 2 {
                labels.join(", ")
            } else {
                format!("{}, {} (+{})", labels[0], labels[1], labels.len() - 2)
            };
            hints.entry(va).or_insert(NameHint {
                name: joined,
                origin: NameOrigin::SqfCommand,
            });
        }
    }

    // Tier 3: RTTI-scoped virtual slot inheritance `(defining_class, this_offset, slot)`.
    if let Ok(layout) = load_ghidra_layout_index(ghidra_db) {
        let mut slot_names: HashMap<(String, u64, u64), HashSet<String>> = HashMap::new();
        let mut slot_unnamed: BTreeMap<(String, u64, u64), Vec<u64>> = BTreeMap::new();
        for (class_name, groups) in &layout.vtables_by_class {
            for ((_, off_hex), slots) in groups {
                let off = u64::from_str_radix(off_hex.strip_prefix("0x").unwrap_or(off_hex), 16)
                    .unwrap_or(0);
                for &(slot, va, ref fn_name) in slots {
                    let defining = layout.slot_defining_class(class_name, off, slot);
                    let key = (defining, off, slot);
                    if !is_placeholder_name(fn_name) {
                        let method = fn_name.rsplit("::").next().unwrap_or(fn_name).to_string();
                        slot_names.entry(key).or_default().insert(method);
                    } else if !hints.contains_key(&va) {
                        slot_unnamed.entry(key).or_default().push(va);
                    }
                }
            }
        }
        for (key, vas) in slot_unnamed {
            if let Some(names) = slot_names.get(&key)
                && names.len() == 1
                && let Some(only_name) = names.iter().next()
            {
                for va in vas {
                    hints.entry(va).or_insert_with(|| NameHint {
                        name: only_name.clone(),
                        origin: NameOrigin::VtableInherited,
                    });
                }
            }
        }
    }

    // Tier 4: RTTI lambda/local-class enclosing C++ method signatures.
    if let (Some(fns), Some((_, lambdas, _))) = (fns_ref, mined.as_ref()) {
        let by_lambda: HashMap<&str, &str> = lambdas
            .iter()
            .map(|l| (l.lambda_class.as_str(), l.enclosing_sig.as_str()))
            .collect();
        for (&addr, info) in fns.iter() {
            if !hints.contains_key(&addr)
                && !info.owner.is_empty()
                && let Some(&sig) = by_lambda.get(info.owner.as_str())
            {
                hints.insert(
                    addr,
                    NameHint {
                        name: sig.to_string(),
                        origin: NameOrigin::RttiLambdaOwner,
                    },
                );
            }
        }
    }

    // Tiers 5 & 6: Source-file path strings and unique literal strings per function.
    if let Some((_, _, ref unique_strings)) = mined {
        let mut by_fn: BTreeMap<u64, Vec<&str>> = BTreeMap::new();
        for (va, text) in unique_strings {
            if !hints.contains_key(va) {
                by_fn.entry(*va).or_default().push(text.as_str());
            }
        }
        for (va, texts) in by_fn {
            if let Some(src) = texts.iter().find_map(|t| extract_source_file_hint(t)) {
                hints.insert(
                    va,
                    NameHint {
                        name: src,
                        origin: NameOrigin::SourceFile,
                    },
                );
            } else if let Some(label) = texts.iter().find_map(|t| sanitize_unique_string_hint(t)) {
                hints.insert(
                    va,
                    NameHint {
                        name: label,
                        origin: NameOrigin::UniqueString,
                    },
                );
            }
        }
    }

    hints
}

fn extract_source_file_hint(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.len() < 5 || trimmed.len() > 260 {
        return None;
    }
    if !(trimmed.contains('\\') || trimmed.contains('/')) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let is_source = [".cpp", ".hpp", ".cxx", ".hxx", ".inl", ".c", ".h"]
        .iter()
        .any(|ext| lower.ends_with(ext));
    if !is_source {
        return None;
    }
    let norm = trimmed.replace('\\', "/");
    let parts: Vec<&str> = norm.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() >= 2 {
        Some(format!(
            "{}/{}",
            parts[parts.len() - 2],
            parts[parts.len() - 1]
        ))
    } else {
        parts.last().map(|s| (*s).to_string())
    }
}

fn sanitize_unique_string_hint(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.len() < 4 || trimmed.len() > 96 {
        return None;
    }
    if !trimmed.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
        return None;
    }
    let alpha_count = trimmed.bytes().filter(u8::is_ascii_alphabetic).count();
    if alpha_count < 3 {
        return None;
    }
    let sanitized = trimmed.replace("*/", "* /");
    let capped: String = sanitized.chars().take(48).collect();
    Some(format!("\"{capped}\""))
}

static NAMES_INDEX: OnceLock<RwLock<NamesIndex>> = OnceLock::new();

fn global_names() -> &'static RwLock<NamesIndex> {
    NAMES_INDEX.get_or_init(|| {
        let index = workspace_ghidra_db()
            .map(|db| NamesIndex::build(&db))
            .unwrap_or_default();
        RwLock::new(index)
    })
}

/// Warms the read-only Names-as-Data index sequentially before parallel workers start.
pub fn warm_names_as_data() {
    let _ = global_names();
}

/// Returns the read-only provenance-tagged name hint for `address`, if known.
pub fn name_hint(address: u64) -> Option<NameHint> {
    let guard = global_names().read().ok()?;
    guard.hints.get(&address).cloned()
}

/// Formats an inline comment hint such as `/* MaintainMainThread [ghidra] */`, or `None`.
pub fn format_name_comment(address: u64) -> Option<String> {
    let hint = name_hint(address)?;
    Some(format!("/* {} [{}] */", hint.name, hint.origin.tag()))
}

/// Pure helper checking whether a Ghidra symbol name is a meaningful human/RTTI name.
pub fn is_meaningful_symbol_name(name: &str) -> bool {
    !is_placeholder_name(name)
}
