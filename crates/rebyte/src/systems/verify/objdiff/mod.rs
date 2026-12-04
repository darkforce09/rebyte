//! Exports Win64 COFF `.obj` pairs (`target.obj` + optional `base.obj`) and `objdiff.json`
//! for interactive side-by-side diffing in `objdiff`.

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::Error;
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::{ObjectFile, build_orig_function_coff};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data;
use crate::engines::msvc;
use rebyte_core::{units as recipe, workspace as paths};

/// Configuration for [`export_objdiff`].
#[derive(Debug, Clone)]
pub struct ObjdiffOptions {
    /// Target function virtual address (e.g. `0x1405ac8e0`).
    pub address: u64,
    /// Output directory (default: `.rebyte/tmp/objdiff/0x<addr>`).
    pub out_dir: Option<PathBuf>,
    /// Whether to compile the unit's current `.cpp` into `base.obj` when source exists.
    pub compile_base: bool,
}

/// Summary of exported `objdiff` artifacts.
#[derive(Debug, Clone)]
pub struct ObjdiffExport {
    pub out_dir: PathBuf,
    pub target_obj: PathBuf,
    pub base_obj: Option<PathBuf>,
    pub config_json: PathBuf,
    pub symbol_name: String,
    pub orig_bytes: usize,
    pub match_pct: Option<f32>,
    pub unit_name: String,
}

fn find_unit_for_address(
    address: u64,
) -> Result<Option<(recipe::UnitFile, recipe::UnitFunction)>, Error> {
    let units = recipe::units(None)?;
    for unit in units {
        if let Some(row) = unit.row(address).cloned() {
            return Ok(Some((unit, row)));
        }
    }
    Ok(None)
}

fn resolve_include_dirs(root: &Path, unit: &recipe::UnitFile, source: &Path) -> Vec<PathBuf> {
    let mut search = Vec::new();
    let engine_include = paths::engine_include_dir(root);
    let area_include = engine_include.join(&unit.area);
    if area_include.is_dir() {
        search.push(area_include);
    }
    if let Ok(rel_src) = source.strip_prefix(paths::engine_src_dir(root))
        && let Some(src_area) = rel_src.components().next()
    {
        let src_area_include = engine_include.join(src_area.as_os_str());
        if src_area_include.is_dir() && !search.contains(&src_area_include) {
            search.push(src_area_include);
        }
    }
    search.push(engine_include);
    search
}

/// Exports `target.obj`, optional `base.obj`, and `objdiff.json` for `opts.address`.
pub fn export_objdiff(opts: &ObjdiffOptions) -> Result<ObjdiffExport, Error> {
    let root = paths::root()?;
    let orig = OrigImage::load_cached(&paths::executable()?)?;
    let found = find_unit_for_address(opts.address)?;

    let (recorded_bytes, unit_name) = match &found {
        Some((unit, row)) => (row.bytes as usize, format!("{}/{}", unit.area, unit.stem)),
        None => {
            let ghidra = ghidra_data::ghidra_functions()?;
            let info = ghidra.get(&opts.address).ok_or_else(|| {
                Error::Service(format!(
                    "function {:#x} not found in units or ghidra.db",
                    opts.address
                ))
            })?;
            (info.bytes as usize, info.owner.clone())
        }
    };
    let size = disasm::code_size_bounded(
        &orig,
        opts.address,
        recorded_bytes,
        ghidra_data::next_function_address(opts.address),
    );
    if size == 0 {
        return Err(Error::Service(format!(
            "function {:#x} has 0 bytes in orig image",
            opts.address
        )));
    }

    let out_dir = opts.out_dir.clone().unwrap_or_else(|| {
        paths::tmp_for(&root)
            .join("objdiff")
            .join(format!("{:#x}", opts.address))
    });
    std::fs::create_dir_all(&out_dir).map_err(|source| Error::Io {
        op: "creating",
        path: out_dir.clone(),
        source,
    })?;

    let mut symbol_name = format!("FUN_{:x}", opts.address);
    let mut base_obj: Option<PathBuf> = None;
    let mut match_pct: Option<f32> = None;

    if opts.compile_base
        && let Some((unit, row)) = &found
        && !row.source.is_empty()
    {
        let source_path = paths::resolve_engine_path(&root, &row.source);
        if source_path.is_file() {
            let includes = resolve_include_dirs(&root, unit, &source_path);
            let flags = if row.flags.trim().is_empty() {
                msvc::toolset::FLAGS
            } else {
                row.flags.as_str()
            };
            let scratch_name = format!("objdiff_{:x}", opts.address);
            if let (Some(obj_path), _) =
                msvc::compile_unit(&source_path, &includes, flags, Some(&scratch_name))?
            {
                let dest_base = out_dir.join("base.obj");
                let raw_obj = std::fs::read(&obj_path).map_err(|source| Error::Read {
                    path: obj_path.clone(),
                    source,
                })?;
                msvc::cleanup_scratch_obj(&obj_path);
                if let Ok(coff) = ObjectFile::from_bytes(&raw_obj)
                    && let Some((sym_idx, sec_idx)) = coff.function(opts.address, &row.symbol)
                {
                    if let Some(sym) = coff.symbols.get(sym_idx).and_then(Option::as_ref) {
                        symbol_name = sym.name.clone();
                    }
                    let orig_bytes = orig.read(opts.address, size);
                    let recomp_bytes = coff.code_of(sym_idx, sec_idx);
                    if let Ok(diff) =
                        disasm::classified_diff_with_metrics(&orig_bytes, &recomp_bytes)
                    {
                        match_pct = Some(diff.metrics.match_pct);
                    }
                }
                std::fs::write(&dest_base, raw_obj).map_err(|source| Error::Io {
                    op: "writing",
                    path: dest_base.clone(),
                    source,
                })?;
                base_obj = Some(dest_base);
            }
        }
    }

    let target_bytes = build_orig_function_coff(&orig, opts.address, size, &symbol_name);
    let target_obj = out_dir.join("target.obj");
    std::fs::write(&target_obj, target_bytes).map_err(|source| Error::Io {
        op: "writing",
        path: target_obj.clone(),
        source,
    })?;

    let mut unit_cfg = json!({
        "name": format!("{unit_name}::{:#x}", opts.address),
        "target_path": "target.obj",
    });
    if base_obj.is_some()
        && let Some(obj) = unit_cfg.as_object_mut()
    {
        obj.insert("base_path".to_string(), json!("base.obj"));
    }
    let config = json!({
        "$schema": "https://raw.githubusercontent.com/encounter/objdiff/main/config.schema.json",
        "build_base": false,
        "build_target": false,
        "units": [unit_cfg],
    });
    let config_json = out_dir.join("objdiff.json");
    let config_text = serde_json::to_string_pretty(&config)
        .map_err(|err| Error::Service(format!("serialize objdiff.json: {err}")))?;
    std::fs::write(&config_json, config_text).map_err(|source| Error::Io {
        op: "writing",
        path: config_json.clone(),
        source,
    })?;

    Ok(ObjdiffExport {
        out_dir,
        target_obj,
        base_obj,
        config_json,
        symbol_name,
        orig_bytes: size,
        match_pct,
        unit_name,
    })
}
