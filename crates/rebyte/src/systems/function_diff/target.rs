//! Loads one function's two sides: the game's bytes, and the compiled object, either compiled
//! now from the unit's source (cached by content) or read from a given `.obj`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;

use crate::Error;
use crate::engines::binary::byte_compare::{self, Compared};
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data;
use crate::engines::msvc;
use rebyte_core::{units as recipe, workspace as paths};

/// Where the compiled side comes from.
#[derive(Debug, Clone, Default)]
pub struct DiffSource {
    pub address: u64,
    /// Compile this `.cpp` instead of the unit's source (includes from its own checkout).
    pub source: Option<PathBuf>,
    /// Read this already compiled object; nothing is compiled.
    pub obj: Option<PathBuf>,
    /// Compile the unit's source in this linked worktree (`.worktrees/<name>`).
    pub worktree: Option<String>,
}

/// How the compiled side was obtained.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CompileInfo {
    pub source: Option<PathBuf>,
    pub obj: Option<PathBuf>,
    pub compiled: bool,
    pub cache_hit: bool,
    pub seconds: f64,
}

/// One function, both sides loaded.
pub struct Target {
    pub address: u64,
    pub unit_name: String,
    /// The unit's class for Kuna type assertions (none for free functions).
    pub class_name: Option<String>,
    pub symbol_name: String,
    pub size: usize,
    pub image: Arc<OrigImage>,
    pub coff: ObjectFile,
    pub symbol: usize,
    pub section: usize,
    pub obj_bytes: Arc<[u8]>,
    pub compile: CompileInfo,
}

impl Target {
    /// The checker's byte comparison of the two sides.
    pub fn compare(&self) -> Compared {
        byte_compare::compare(
            &self.image,
            &self.coff,
            self.symbol,
            self.section,
            self.address,
            self.size,
        )
    }
}

fn unit_row(address: u64) -> Result<Option<(recipe::UnitFile, recipe::UnitFunction)>, Error> {
    for unit in recipe::units(None)? {
        if let Some(row) = unit.row(address).cloned() {
            return Ok(Some((unit, row)));
        }
    }
    Ok(None)
}

/// Include folders in the verifier's order (`unit_check::compile` `compile_unit_to_disk`):
/// the unit's area, the source file's own area, then `engine/include`, all under `checkout`.
fn include_dirs(checkout: &Path, area: &str, source: &Path) -> Vec<PathBuf> {
    let engine_include = paths::engine_include_dir(checkout);
    let mut search = Vec::new();
    let area_include = engine_include.join(area);
    if area_include.is_dir() {
        search.push(area_include);
    }
    if let Ok(rel) = source.strip_prefix(paths::engine_src_dir(checkout))
        && let Some(src_area) = rel.components().next()
    {
        let src_area_include = engine_include.join(src_area.as_os_str());
        if src_area_include.is_dir() && !search.contains(&src_area_include) {
            search.push(src_area_include);
        }
    }
    search.push(engine_include);
    search
}

fn checkout_root(src: &DiffSource) -> Result<PathBuf, Error> {
    let root = paths::root()?;
    if let Some(name) = &src.worktree {
        return Ok(paths::resolve_worktree_checkout(
            &paths::main_checkout(&root),
            name,
        )?);
    }
    if let Some(source) = &src.source {
        let absolute = paths::resolve_path(source);
        if let Some(found) = paths::find_root(&absolute) {
            return Ok(found);
        }
    }
    Ok(root)
}

fn read(path: &Path) -> Result<Vec<u8>, Error> {
    std::fs::read(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })
}

fn compile(
    src: &DiffSource,
    found: Option<&(recipe::UnitFile, recipe::UnitFunction)>,
) -> Result<(Vec<u8>, CompileInfo), Error> {
    let checkout = checkout_root(src)?;
    let (area, row_source, flags) = match found {
        Some((unit, row)) => (unit.area.as_str(), row.source.as_str(), row.flags.trim()),
        None => ("", "", ""),
    };
    let source = match &src.source {
        Some(path) => paths::resolve_path(path),
        None if !row_source.is_empty() => paths::resolve_engine_path(&checkout, row_source),
        None => {
            return Err(Error::Service(format!(
                "{:#x} has no unit source; pass --source or --obj",
                src.address
            )));
        }
    };
    if !source.is_file() {
        return Err(Error::Service(format!(
            "source {} does not exist",
            source.display()
        )));
    }
    let includes = include_dirs(&checkout, area, &source);
    let flags = if flags.is_empty() {
        msvc::toolset::FLAGS
    } else {
        flags
    };
    let cache_hit = msvc::obj_cache_key(&source, &includes, flags)
        .and_then(|key| msvc::obj_cache_path(&key).ok())
        .is_some_and(|path| path.is_file());
    let started = Instant::now();
    let name = format!("diff_{:x}", src.address);
    let (obj, log) = msvc::compile_unit(&source, &includes, flags, Some(&name))?;
    let seconds = started.elapsed().as_secs_f64();
    let Some(obj) = obj else {
        let errors: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("error"))
            .take(30)
            .collect();
        let text = if errors.is_empty() {
            log.trim().to_string()
        } else {
            errors.join("\n")
        };
        return Err(Error::Service(format!(
            "compiling {} failed:\n{text}",
            source.display()
        )));
    };
    let bytes = read(&obj)?;
    msvc::cleanup_scratch_obj(&obj);
    Ok((
        bytes,
        CompileInfo {
            source: Some(source),
            obj: None,
            compiled: true,
            cache_hit,
            seconds,
        },
    ))
}

/// Loads both sides of `src.address`.
pub fn load_target(src: &DiffSource) -> Result<Target, Error> {
    let image = OrigImage::load_cached(&paths::executable()?)?;
    let found = unit_row(src.address)?;
    let (recorded, unit_name, class_name, decorated) = match &found {
        Some((unit, row)) => (
            row.bytes as usize,
            format!("{}/{}", unit.area, unit.stem),
            (!unit.free()).then(|| unit.name.clone()),
            row.symbol.clone(),
        ),
        None => {
            let functions = ghidra_data::ghidra_functions()?;
            let info = functions.get(&src.address).ok_or_else(|| {
                Error::Service(format!(
                    "function {:#x} is in no unit and not in the Ghidra export",
                    src.address
                ))
            })?;
            (info.bytes as usize, info.owner.clone(), None, String::new())
        }
    };
    let size = disasm::code_size_bounded(
        &image,
        src.address,
        recorded,
        ghidra_data::next_function_address(src.address),
    );
    if size == 0 {
        return Err(Error::Service(format!(
            "function {:#x} has 0 bytes in the game image",
            src.address
        )));
    }
    let (bytes, compile) = match &src.obj {
        Some(path) => (
            read(path)?,
            CompileInfo {
                obj: Some(path.clone()),
                ..CompileInfo::default()
            },
        ),
        None => compile(src, found.as_ref())?,
    };
    let coff = ObjectFile::from_bytes(&bytes)?;
    let (symbol, section) = coff
        .function(src.address, &decorated)
        .or_else(|| coff.function(src.address, ""))
        .ok_or_else(|| {
            Error::Service(format!(
                "FUN_{:x} is not defined in the compiled object",
                src.address
            ))
        })?;
    let symbol_name = coff.symbols[symbol]
        .as_ref()
        .map_or_else(|| format!("FUN_{:x}", src.address), |s| s.name.clone());
    Ok(Target {
        address: src.address,
        unit_name,
        class_name,
        symbol_name,
        size,
        image,
        coff,
        symbol,
        section,
        obj_bytes: bytes.into(),
        compile,
    })
}

/// A target from an object already in memory (the agent's last compiled candidate).
pub fn target_from_object(
    image: Arc<OrigImage>,
    address: u64,
    size: usize,
    unit_name: String,
    class_name: Option<String>,
    coff: ObjectFile,
    obj_bytes: Arc<[u8]>,
) -> Option<Target> {
    let (symbol, section) = coff.function(address, "")?;
    let symbol_name = coff.symbols[symbol].as_ref()?.name.clone();
    Some(Target {
        address,
        unit_name,
        class_name,
        symbol_name,
        size,
        image,
        coff,
        symbol,
        section,
        obj_bytes,
        compile: CompileInfo::default(),
    })
}
