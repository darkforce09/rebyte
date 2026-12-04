//! Plants the known bugs recorded as `bug.add` operations and requires the checker to report `differs` for each.

use std::sync::Arc;

use crate::runtime::worker_pool::{WorkerOutcome, resilient_map};
use crate::systems::verify::unit_check;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

#[cfg(test)]
mod tests;

/// Number of planted bugs checked concurrently during a self-test run.
pub const WORKERS: usize = 6;

/// Verdict reported when a planted bug's anchor text is no longer present in its unit source.
pub const STALE: &str = "stale (the text it edits is gone: replace the planted bug)";

/// One planted bug: a small wrong edit to an accepted function that the checker must reject as
/// `differs`.
#[derive(Debug, Clone)]
pub struct PlantedBug {
    pub class: String,
    pub address: String,
    pub old: String,
    pub new: String,
}

/// Reads the planted-bug corpus from the operation log, in the order the bugs were added.
pub fn load_bugs() -> Result<Vec<PlantedBug>, crate::Error> {
    let root = paths::root()?;
    let (db, _) = rebyte_core::db_access::open_ro_fresh(&root)?;
    Ok(db
        .oplog()
        .planted_bugs()?
        .into_iter()
        .map(|bug| PlantedBug {
            class: bug.class,
            address: format!("{:#x}", bug.address),
            old: bug.old,
            new: bug.new,
        })
        .collect())
}

/// Parses a hexadecimal orig address with an optional `0x` / `0X` prefix.
pub fn parse_address(text: &str) -> Result<u64, crate::Error> {
    let trimmed = text.trim();
    let digits = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    u64::from_str_radix(digits, 16).map_err(|error| {
        crate::Error::Service(format!("bad planted-bug address {text:?}: {error}"))
    })
}

/// Formats a short snippet as a quoted string literal with escaped backslashes, quotes, and
/// control characters for selftest output labels.
pub fn python_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(text.len() + 2);
    out.push(quote);
    for cell in text.chars() {
        match cell {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            cell if cell == quote => {
                out.push('\\');
                out.push(cell);
            }
            cell if cell.is_ascii_graphic() || cell == ' ' || !cell.is_control() => {
                out.push(cell);
            }
            cell => {
                let code = cell as u32;
                if code < 0x100 {
                    out.push_str(&format!("\\x{code:02x}"));
                } else if code < 0x10000 {
                    out.push_str(&format!("\\u{code:04x}"));
                } else {
                    out.push_str(&format!("\\U{code:08x}"));
                }
            }
        }
    }
    out.push(quote);
    out
}

/// Returns the first `keep` characters of `text`.
fn head(text: &str, keep: usize) -> String {
    text.chars().take(keep).collect()
}

/// Applies one planted edit inside the address's `// ---- 0x…` source block first, falling back
/// to the header; returns `None` when the anchor text is absent.
fn apply_bug(
    source: &str,
    header: &str,
    address: u64,
    old: &str,
    new: &str,
) -> Option<(String, String)> {
    if let Some(start) = source.find(&format!("// ---- {address:#x}")) {
        let following = start + 1;
        let end = source[following..]
            .find("// ---- 0x")
            .map(|at| following + at)
            .filter(|end| *end > 0)
            .unwrap_or(source.len());
        let block = &source[start..end];
        if block.contains(old) {
            return Some((
                format!(
                    "{}{}{}",
                    &source[..start],
                    block.replacen(old, new, 1),
                    &source[end..]
                ),
                header.to_string(),
            ));
        }
    }
    if header.contains(old) {
        return Some((source.to_string(), header.replacen(old, new, 1)));
    }
    None
}

/// Checks one planted bug, returning its formatted label and resulting verdict.
fn plant(number: usize, bug: &PlantedBug) -> Result<(String, String), crate::Error> {
    let label = format!(
        "{} {}: {} -> {}",
        bug.class,
        bug.address,
        python_repr(&head(bug.old.trim(), 50)),
        python_repr(&head(bug.new.trim(), 40))
    );
    let units = recipe::find(&bug.class)?;
    let unit = units.into_iter().next().ok_or_else(|| {
        crate::Error::Service(format!("planted bug names unknown class {}", bug.class))
    })?;
    let root = paths::root()?;
    let address = parse_address(&bug.address)?;
    let source_path = unit.source_path(&root);
    let header_path = unit.header_path(&root);
    let source = paths::read_text(&source_path)?;
    let header = paths::read_text(&header_path)?;
    let Some((source, header)) = apply_bug(&source, &header, address, &bug.old, &bug.new) else {
        return Ok((label, STALE.to_string()));
    };
    let folder = paths::selftest_tmp_dir()?.join(format!("{number:02}"));
    std::fs::create_dir_all(folder.join("include").join(&unit.area)).map_err(|source_error| {
        crate::Error::Read {
            path: folder.clone(),
            source: source_error,
        }
    })?;
    let source_name = source_path
        .file_name()
        .map(|name| name.to_owned())
        .unwrap_or_default();
    let header_name = header_path
        .file_name()
        .map(|name| name.to_owned())
        .unwrap_or_default();
    std::fs::write(folder.join(&source_name), source).map_err(|source_error| {
        crate::Error::Read {
            path: folder.join(&source_name),
            source: source_error,
        }
    })?;
    std::fs::write(
        folder.join("include").join(&unit.area).join(&header_name),
        header,
    )
    .map_err(|source_error| crate::Error::Read {
        path: folder.join("include").join(&unit.area).join(&header_name),
        source: source_error,
    })?;
    let results = unit_check::judge(
        &unit,
        &folder.join(&source_name),
        Some(&[address]),
        &[
            folder.join("include").join(&unit.area),
            folder.join("include"),
        ],
        Some(&format!("selftest_{number:02}")),
        unit_check::RUNS,
    )?;
    let verdict = results
        .get(&address)
        .map(|result| result.verdict.clone())
        .ok_or_else(|| {
            crate::Error::Service(format!(
                "the judge returned no verdict for {:#x} in {}",
                address, unit.name
            ))
        })?;
    Ok((label, verdict))
}

/// Runs the planted-bug self-test, returning `0` only when every bug is rejected as `differs`.
pub fn run() -> Result<i32, crate::Error> {
    let bugs = load_bugs()?;
    let selftest_dir = paths::selftest_tmp_dir()?;
    let _ = std::fs::remove_dir_all(&selftest_dir);
    let jobs: Arc<[(usize, PlantedBug)]> =
        Arc::from(bugs.into_iter().enumerate().collect::<Vec<_>>());
    let outcomes = resilient_map(Arc::clone(&jobs), WORKERS, |job| plant(job.0, &job.1));
    let _ = std::fs::remove_dir_all(&selftest_dir);
    let mut results = Vec::new();
    for (job, outcome) in jobs.iter().zip(outcomes) {
        match outcome {
            WorkerOutcome::Ok(Ok(pair)) => results.push(pair),
            WorkerOutcome::Ok(Err(error)) => return Err(error),
            WorkerOutcome::Panicked => results.push((
                format!("{} {}", job.1.class, job.1.address),
                "worker-died".to_string(),
            )),
            WorkerOutcome::Cancelled => {}
        }
    }
    let missed: Vec<&(String, String)> = results
        .iter()
        .filter(|(_, verdict)| verdict != "differs")
        .collect();
    for (label, verdict) in &missed {
        rebyte_core::job_context::emit_stdout(format!("NOT REJECTED ({verdict}): {label}"));
    }
    rebyte_core::job_context::emit_stdout(format!(
        "{} of {} planted bugs rejected",
        results.len() - missed.len(),
        results.len()
    ));
    Ok(i32::from(!missed.is_empty()))
}
