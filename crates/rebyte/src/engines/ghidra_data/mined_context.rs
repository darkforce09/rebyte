//! Formats per-function statically mined facts from `analysis.db` (`sqf_commands`, `strings`,
//! `rtti_lambdas`, `extracted_fields`) for prompt placement strictly below `# Task` so the
//! target-independent KV-cache prefix remains byte-identical across sibling functions.

use std::collections::BTreeSet;
use std::path::Path;

use rebyte_storage::GhidraExtractedField;

use super::database_access::{with_ghidra_db, workspace_ghidra_db};

const MAX_STRINGS: usize = 12;
const MAX_LAMBDAS: usize = 8;
const MAX_FIELDS: usize = 16;

/// Loads deterministically extracted serialization/config fields for `class_name` from `ghidra_db`.
pub fn extracted_fields_for_class_in(
    ghidra_db: &Path,
    class_name: &str,
) -> Result<Vec<GhidraExtractedField>, crate::Error> {
    if class_name.is_empty() {
        return Ok(Vec::new());
    }
    with_ghidra_db(ghidra_db, |db| {
        Ok(db.ghidra().extracted_fields_for_class(class_name)?)
    })
}

/// Renders mined context facts for `(address, class_name)` from the workspace `analysis.db`,
/// returning an empty string when no mined facts exist or `analysis.db` is unavailable.
pub fn format_mined_context(address: u64, class_name: &str) -> String {
    let Ok(ghidra_db) = workspace_ghidra_db() else {
        return String::new();
    };
    format_mined_context_in(&ghidra_db, address, class_name)
}

/// Renders mined context facts for `(address, class_name)` from an explicit `analysis.db` path.
pub(crate) fn format_mined_context_in(ghidra_db: &Path, address: u64, class_name: &str) -> String {
    let Ok((sqf, strings, lambdas, fields)) = with_ghidra_db(ghidra_db, |db| {
        let g = db.ghidra();
        let sqf = g.sqf_commands_for_handler(address)?;
        let strings = g.strings_for_function(address)?;
        let lambdas = if class_name.is_empty() {
            Vec::new()
        } else {
            g.rtti_lambdas_for_class(class_name)?
        };
        let fields = if class_name.is_empty() {
            Vec::new()
        } else {
            g.extracted_fields_for_class(class_name)?
        };
        Ok((sqf, strings, lambdas, fields))
    }) else {
        return String::new();
    };

    let mut sections = Vec::new();

    if !sqf.is_empty() {
        let mut lines = vec!["### SQF Command Registration".to_string()];
        for cmd in sqf.iter().take(4) {
            let mut line = format!("- `{}` (`{}`)", cmd.command_name, cmd.arity_kind);
            if !cmd.category.is_empty() {
                line.push_str(&format!(" [{}]", truncate_clean(&cmd.category, 48)));
            }
            if !cmd.docstring.is_empty() {
                line.push_str(&format!(": {}", truncate_clean(&cmd.docstring, 200)));
            }
            lines.push(line);
            if !cmd.example.is_empty() {
                lines.push(format!(
                    "  Example: `{}`",
                    truncate_clean(&cmd.example, 160)
                ));
            }
        }
        sections.push(lines.join("\n"));
    }

    if !strings.is_empty() {
        let mut lines = vec!["### Referenced Strings".to_string()];
        for s in strings.iter().take(MAX_STRINGS) {
            let uniq = if s.fn_ref_count == 1 { " [unique]" } else { "" };
            lines.push(format!(
                "- `{:#x}`{uniq}: `{}`",
                s.va,
                truncate_clean(&s.text, 120)
            ));
        }
        if strings.len() > MAX_STRINGS {
            lines.push(format!(
                "- *(+{} more referenced strings)*",
                strings.len() - MAX_STRINGS
            ));
        }
        sections.push(lines.join("\n"));
    }

    if !lambdas.is_empty() {
        let mut seen = BTreeSet::new();
        let mut lines = vec![format!(
            "### Exact C++ Method Signatures in `{class_name}` (from RTTI lambdas)"
        )];
        for l in &lambdas {
            if seen.insert(l.enclosing_sig.as_str()) {
                lines.push(format!("- `{}`", l.enclosing_sig));
                if seen.len() >= MAX_LAMBDAS {
                    break;
                }
            }
        }
        if lines.len() > 1 {
            sections.push(lines.join("\n"));
        }
    }

    if !fields.is_empty() {
        let mut lines = vec![format!(
            "### Serialization / Config Fields in `{class_name}`"
        )];
        for f in fields.iter().take(MAX_FIELDS) {
            let ty = if f.field_type.is_empty() {
                String::new()
            } else {
                format!(" ({})", f.field_type)
            };
            lines.push(format!("- `+{:#x}` `{}`{ty}", f.offset, f.field_name));
        }
        if fields.len() > MAX_FIELDS {
            lines.push(format!(
                "- *(+{} more mined fields)*",
                fields.len() - MAX_FIELDS
            ));
        }
        sections.push(lines.join("\n"));
    }

    if sections.is_empty() {
        String::new()
    } else {
        format!(
            "## Statically Mined Facts (read-only hints)\n\n{}",
            sections.join("\n\n")
        )
    }
}

/// Renders `analysis.db::inlined_runs` helper-extraction hints for `address` from the workspace
/// `analysis.db`, returning an empty string when none exist or the database is unavailable.
pub fn format_inlined_helpers(address: u64) -> String {
    let Ok(ghidra_db) = workspace_ghidra_db() else {
        return String::new();
    };
    format_inlined_helpers_in(&ghidra_db, address)
}

/// Renders `analysis.db::inlined_runs` helper-extraction hints for `address` from an explicit
/// `analysis.db` path, mapping recurring inlined primitives to canonical engine headers.
pub fn format_inlined_helpers_in(ghidra_db: &Path, address: u64) -> String {
    let Ok(runs) = with_ghidra_db(ghidra_db, |db| {
        Ok(db.ghidra().inlined_runs_for_function(address)?)
    }) else {
        return String::new();
    };
    if runs.is_empty() {
        return String::new();
    }
    let mut lines = vec![
        "## Inlined Engine Primitives (from `analysis.db::inlined_runs`)".to_string(),
        "Prefer canonical `engine/primitives.h` / `engine/canon_bases.h` types or `static __forceinline` helpers over open-coding repeated expansions:".to_string(),
    ];
    for (pattern, occurrences) in runs.iter().take(8) {
        let hint = match pattern.as_str() {
            "~RStringB" => {
                "`RStringB` / `RString` destruction (`engine/primitives.h`: `_InterlockedDecrement` refcount -> `FUN_140141280` on 0)"
            }
            "RStringB_ctor" => {
                "`RStringB` / `RString` construction/intern (`engine/primitives.h`: `FUN_140146520`)"
            }
            "LOCK_refcount" => {
                "atomic reference count (`engine/primitives.h` / `engine/canon_bases.h`: `Ref<T>` / `RefCount` `_InterlockedIncrement`/`_InterlockedDecrement`)"
            }
            "virtual_deleting_dtor" => {
                "virtual deleting destructor dispatch (`engine/canon_bases.h`: `vtable[0](ptr, 1)` via `delete` on polymorphic base)"
            }
            "AutoArray_realloc" => {
                "`AutoArray<T>` growth/reallocation (`engine/primitives.h`: `FUN_1401437e0` / `Realloc`)"
            }
            _ => "repeated inlined pattern — consider a `static __forceinline` helper",
        };
        lines.push(format!("- `{pattern}` (×{occurrences}): {hint}"));
    }
    lines.join("\n")
}

fn truncate_clean(s: &str, max_chars: usize) -> String {
    let single_line: String = s
        .chars()
        .map(|c| {
            if c == '\n' || c == '\r' || c == '\t' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let trimmed = single_line.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.replace('`', "'")
    } else {
        let cut: String = trimmed.chars().take(max_chars).collect();
        format!("{}...", cut.replace('`', "'"))
    }
}
