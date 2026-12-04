//! Mined MSVC 14.43 compiler insights cookbook (`rebyte inspect insights` and opt-in prompt
//! context injection below `# Task`).

mod miner;
mod prompt;

#[cfg(test)]
mod tests;

use rebyte_core::job_context::emit_stdout;
use rebyte_core::{db_access as store, workspace as paths};
use rebyte_storage::{CompilerInsightRecord, format_hex_addr};

use crate::Error;

pub use miner::{DEFAULT_MIN_SUPPORT, mine_from_calls, mine_from_db};
pub use prompt::{
    DEFAULT_PROMPT_INSIGHTS_LIMIT, DEFAULT_PROMPT_INSIGHTS_MAX_CHARS, format_insights_for_prompt,
    select_relevant_insights,
};

/// `rebyte inspect insights [--mine] [--limit N] [--json]`: displays (and optionally re-mines)
/// recurring MSVC 14.43 failure-to-fix patterns stored in ephemeral `cache.compiler_insights`.
pub fn inspect_insights(mine: bool, limit: Option<usize>, json: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    let rows: Vec<CompilerInsightRecord> = if mine {
        let now = store::unix_now();
        let mined = store::write_db(&root, move |db, _| {
            mine_from_db(db, DEFAULT_MIN_SUPPORT, now)
        })?;
        match limit {
            Some(n) => mined.into_iter().take(n).collect(),
            None => mined,
        }
    } else {
        let (db, _) = store::open_ro_fresh(&root)?;
        db.compiler_insights().list(limit)?
    };

    if json {
        let payload: Vec<_> = rows
            .iter()
            .map(|r| {
                serde_json::json!({
                    "id": r.id,
                    "pattern_key": r.pattern_key,
                    "divergence_kind": r.divergence_kind,
                    "msvc_pattern": r.msvc_pattern,
                    "fix_hint": r.fix_hint,
                    "support_count": r.support_count,
                    "confidence": r.confidence,
                    "example_addrs": r.example_addrs.iter().map(|a| format_hex_addr(*a)).collect::<Vec<_>>(),
                    "updated_at": r.updated_at,
                })
            })
            .collect();
        emit_stdout(serde_json::to_string_pretty(&payload).unwrap_or_default());
        return Ok(0);
    }

    if rows.is_empty() {
        if mine {
            emit_stdout(format!(
                "no compiler insights met support threshold (>= {DEFAULT_MIN_SUPPORT} recoveries)"
            ));
        } else {
            emit_stdout(
                "no cached compiler insights (run `rebyte inspect insights --mine` to mine local telemetry)",
            );
        }
        return Ok(0);
    }

    emit_stdout(format!("compiler insights ({} pattern(s)):", rows.len()));
    for r in &rows {
        let addrs: Vec<String> = r
            .example_addrs
            .iter()
            .take(4)
            .map(|a| format_hex_addr(*a))
            .collect();
        emit_stdout(format!(
            "  {:26}  div={:<15}  support={:<4}  conf={:>5.1}%  examples=[{}]",
            r.pattern_key,
            r.divergence_kind,
            r.support_count,
            r.confidence * 100.0,
            addrs.join(", ")
        ));
        emit_stdout(format!("    pattern: {}", r.msvc_pattern));
        emit_stdout(format!("    fix:     {}", r.fix_hint));
    }
    Ok(0)
}

/// Loads up to `max_items` relevant cached compiler insights from `cache.compiler_insights` and
/// formats them within `max_chars`. Returns an empty string when no workspace/DB is open or the
/// cache has no mined entries.
pub fn load_prompt_insights(
    listing: &str,
    pseudo_c: &str,
    max_items: usize,
    max_chars: usize,
) -> String {
    let Ok(root) = paths::root() else {
        return String::new();
    };
    let Ok((db, _)) = store::open_ro_fresh(&root) else {
        return String::new();
    };
    let Ok(all) = db.compiler_insights().list(None) else {
        return String::new();
    };
    if all.is_empty() {
        return String::new();
    }
    let selected = select_relevant_insights(&all, listing, pseudo_c, max_items);
    format_insights_for_prompt(&selected, max_chars)
}
