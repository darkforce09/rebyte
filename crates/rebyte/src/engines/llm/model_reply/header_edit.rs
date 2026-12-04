//! Applies full or search-replace header edits from model replies against on-disk and active session headers.

use super as model_reply;
use crate::engines::llm::prompts::compact_header_for_prompt;

/// Resolves an optional model header edit (`// HEADER` or `// HEADER_PATCH`) against
/// `current_header`, returning `Ok(Some(updated_header))` when changed, `Ok(None)`
/// when unchanged, or `Err(feedback)` when a `// HEADER_PATCH` failed to apply.
pub fn resolve_header_edit(
    current_header: &str,
    edit: Option<&model_reply::HeaderEdit>,
) -> Result<Option<String>, String> {
    match edit {
        None => Ok(None),
        Some(model_reply::HeaderEdit::Full(text)) => {
            if text.contains(model_reply::OMITTED_NON_VIRTUAL_MARKER) {
                return Err(
                    "Refused `// HEADER`: your reply echoed the `... other non-virtual FUN_... omitted` placeholder instead of the full header. Use `// HEADER_PATCH` anchored on visible lines instead."
                        .to_string(),
                );
            }
            if text.trim() == current_header.trim() {
                Ok(None)
            } else {
                Ok(Some(text.trim().to_string() + "\n"))
            }
        }
        Some(model_reply::HeaderEdit::Patch(patch)) => {
            let patched = match model_reply::apply_header_patch(current_header, patch) {
                Ok(patched) => patched,
                Err(first_err) => {
                    let compacted = compact_header_for_prompt(current_header.trim());
                    if compacted.trim() != current_header.trim()
                        && let Ok(patched) = model_reply::apply_header_patch(&compacted, patch)
                    {
                        patched
                    } else {
                        return Err(format!(
                            "{first_err}\nQuote 1–2 unique surrounding lines in `<<<<<<< SEARCH`, or emit a full `// HEADER` block."
                        ));
                    }
                }
            };
            if patched.trim() == current_header.trim() {
                Ok(None)
            } else {
                Ok(Some(patched.trim().to_string() + "\n"))
            }
        }
        Some(model_reply::HeaderEdit::Fields(directives)) => {
            let patched = model_reply::apply_header_fields(current_header, directives)?;
            if patched.trim() == current_header.trim() {
                Ok(None)
            } else {
                Ok(Some(patched.trim().to_string() + "\n"))
            }
        }
    }
}

/// Session-aware variant of [`resolve_header_edit`] for multi-turn retries.
///
/// Keeps `on_disk_header` immutable while carrying forward an in-session
/// `active_header` across retries:
/// - `edit == None`: reuses `active_header` as-is.
/// - `edit == Some(HeaderEdit::Full(_))`: validates against `on_disk_header`,
///   returning `Ok(None)` if it reverts back to `on_disk_header`.
/// - `edit == Some(HeaderEdit::Patch(_) | HeaderEdit::Fields(_))`: applies against
///   `active_header` first (incremental refinement), falling back to `on_disk_header`
///   when the model anchored its edit on Turn 1's header.
pub fn resolve_session_header_edit(
    on_disk_header: &str,
    active_header: Option<&str>,
    edit: Option<&model_reply::HeaderEdit>,
) -> Result<Option<String>, String> {
    match edit {
        None => Ok(active_header.map(str::to_string)),
        Some(model_reply::HeaderEdit::Full(_)) => resolve_header_edit(on_disk_header, edit),
        Some(model_reply::HeaderEdit::Patch(_) | model_reply::HeaderEdit::Fields(_)) => {
            if let Some(active) = active_header {
                match resolve_header_edit(active, edit) {
                    Ok(Some(updated)) => {
                        if updated.trim() == on_disk_header.trim() {
                            Ok(None)
                        } else {
                            Ok(Some(updated))
                        }
                    }
                    Ok(None) => Ok(Some(active.to_string())),
                    Err(_) => resolve_header_edit(on_disk_header, edit),
                }
            } else {
                resolve_header_edit(on_disk_header, edit)
            }
        }
    }
}
