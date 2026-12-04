//! Resolves what a `rebyte c2` command traces: a function address (unit, flags, includes and
//! symbol from the unit recipe), optionally compiled from another source file, or a bare file.

use std::path::{Path, PathBuf};

use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;
use serde::Serialize;

use crate::Error;
use crate::engines::c2trace::hooks::MAX_FUNC_FILTER_LEN;
use crate::engines::c2trace::run::CompileInput;
use crate::engines::msvc;

/// Command-line description of a trace target.
#[derive(Debug, Clone, Default)]
pub struct TargetArgs {
    /// `0x14…` function address or a `.cpp` path.
    pub target: String,
    /// Source file to compile instead of the unit's own (e.g. a scratch prototype).
    pub source: Option<PathBuf>,
    /// Function-name filter (a substring of the decorated name), replacing the recipe symbol.
    pub function: Option<String>,
    /// Extra compiler flags.
    pub cl: Vec<String>,
    /// Linked worktree whose sources to compile (read-only).
    pub worktree: Option<String>,
}

/// A resolved trace target.
#[derive(Debug, Clone, Serialize)]
pub struct TraceTarget {
    /// Short description for report headers.
    pub label: String,
    /// Function address, when the target named one.
    pub address: Option<u64>,
    /// `area/stem` of the unit, when known.
    pub unit: Option<String>,
    /// Decorated symbol from the unit recipe, when known.
    pub symbol: Option<String>,
    /// Size of the game function in bytes, when the recipe records it.
    pub game_bytes: Option<u64>,
    /// Substrings the traced function's decorated name must contain.
    pub functions: Vec<String>,
    /// What to compile.
    #[serde(skip)]
    pub input: CompileInput,
    /// Checkout whose sources are compiled.
    #[serde(skip)]
    pub checkout: PathBuf,
}

fn parse_address(text: &str) -> Option<u64> {
    let hex = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))?;
    u64::from_str_radix(hex, 16).ok()
}

/// Include directories for a unit, as unit compiles use them: the area's include folder, the
/// source's own area folder, then `engine/include`.
pub fn unit_include_dirs(checkout: &Path, area: &str, source: &Path) -> Vec<PathBuf> {
    let engine_include = paths::engine_include_dir(checkout);
    let mut dirs = Vec::new();
    let area_include = engine_include.join(area);
    if area_include.is_dir() {
        dirs.push(area_include);
    }
    if let Ok(relative) = source.strip_prefix(paths::engine_src_dir(checkout))
        && let Some(src_area) = relative.components().next()
    {
        let candidate = engine_include.join(src_area.as_os_str());
        if candidate.is_dir() && !dirs.contains(&candidate) {
            dirs.push(candidate);
        }
    }
    dirs.push(engine_include);
    dirs
}

fn filter_from_symbol(symbol: &str, address: u64) -> String {
    let trimmed = symbol.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_FUNC_FILTER_LEN
        || trimmed.chars().any(char::is_whitespace)
    {
        format!("FUN_{address:x}")
    } else {
        trimmed.to_string()
    }
}

fn joined_flags(base: &str, extra: &[String]) -> String {
    let mut flags = base.trim().to_string();
    for flag in extra {
        flags.push(' ');
        flags.push_str(flag.trim());
    }
    flags
}

/// Resolves `args` against the checkout at `root` (or the linked worktree it names).
pub fn resolve(root: &Path, args: &TargetArgs) -> Result<TraceTarget, Error> {
    let checkout = match &args.worktree {
        Some(name) => paths::resolve_worktree_checkout(&paths::main_checkout(root), name)?,
        None => root.to_path_buf(),
    };
    let absolute = |path: &Path| {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(path))
                .unwrap_or_else(|_| path.to_path_buf())
        }
    };

    if let Some(address) = parse_address(&args.target) {
        let (unit, row) = recipe::units(None)?
            .into_iter()
            .find_map(|unit| unit.row(address).cloned().map(|row| (unit, row)))
            .ok_or_else(|| Error::Service(format!("{address:#x} is in no unit")))?;
        let unit_source = paths::resolve_engine_path(&checkout, &row.source);
        let source = match &args.source {
            Some(path) => absolute(path),
            None if !row.source.is_empty() => unit_source.clone(),
            None => {
                return Err(Error::Service(format!(
                    "{address:#x} has no source yet; pass a .cpp file to trace"
                )));
            }
        };
        if !source.is_file() {
            return Err(Error::Service(format!(
                "{} does not exist",
                source.display()
            )));
        }
        let base_flags = if row.flags.trim().is_empty() {
            msvc::default_flags_for(root)
        } else {
            row.flags.clone()
        };
        let symbol = (!row.symbol.trim().is_empty()).then(|| row.symbol.clone());
        let function = args
            .function
            .clone()
            .unwrap_or_else(|| filter_from_symbol(&row.symbol, address));
        return Ok(TraceTarget {
            label: format!("{address:#x} ({}/{})", unit.area, unit.stem),
            address: Some(address),
            unit: Some(format!("{}/{}", unit.area, unit.stem)),
            symbol,
            game_bytes: (row.bytes > 0).then_some(row.bytes),
            functions: vec![function],
            input: CompileInput {
                includes: unit_include_dirs(&checkout, &unit.area, &unit_source),
                source,
                flags: joined_flags(&base_flags, &args.cl),
            },
            checkout,
        });
    }

    let source = absolute(Path::new(&args.target));
    if !source.is_file() {
        return Err(Error::Service(format!(
            "`{}` is neither a 0x… function address nor an existing source file",
            args.target
        )));
    }
    let function = args.function.clone().ok_or_else(|| {
        Error::Service("a source-file target needs --func NAME (a decorated-name substring)".into())
    })?;
    Ok(TraceTarget {
        label: source.display().to_string(),
        address: None,
        unit: None,
        symbol: None,
        game_bytes: None,
        functions: vec![function],
        input: CompileInput {
            includes: vec![paths::engine_include_dir(&checkout)],
            source,
            flags: joined_flags(&msvc::default_flags_for(root), &args.cl),
        },
        checkout,
    })
}
