//! Verifies a single unit row backed by a pinned `msvc:<lib>#<member>` archive member.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use super::archive::{ParsedArchive, cached_archive, parse_msvc_source, resolve_msvc_lib};
use super::compare_function::compare_library_function;
use super::known_rows::resolve_library_symbols;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::msvc;
use crate::systems::verify::check_types::{self, FunctionCheck};
use crate::systems::verify::emulation_check;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

type FileStamp = Option<(u64, SystemTime)>;
type MemberKey = (PathBuf, FileStamp, usize);

fn file_stamp(path: &Path) -> FileStamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

/// Parses and caches a COFF object member per `(canonical_lib_path, file_stamp, member_index)`
/// so repeated verification of rows from the same archive member parses the COFF once.
fn cached_member_coff(
    lib_path: &Path,
    archive: &ParsedArchive,
    member_index: usize,
) -> Result<Option<Arc<ObjectFile>>, crate::Error> {
    static CACHE: OnceLock<Mutex<HashMap<MemberKey, Arc<ObjectFile>>>> = OnceLock::new();
    let canonical = std::fs::canonicalize(lib_path).unwrap_or_else(|_| lib_path.to_path_buf());
    let key = (canonical, file_stamp(lib_path), member_index);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&key)
        .cloned()
    {
        return Ok(Some(hit));
    }
    let Some((bytes, _)) = archive.coff_member(member_index) else {
        return Ok(None);
    };
    let parsed = Arc::new(ObjectFile::from_bytes(bytes)?);
    let mut guard = cache.lock().unwrap_or_else(|p| p.into_inner());
    Ok(Some(guard.entry(key).or_insert(parsed).clone()))
}

/// Verifies a single unit row backed by `msvc:<lib>#<member>` directly against the
/// pinned MSVC archive, without invoking `cl.exe` or Wine, using the default time budget.
pub fn verify_msvc_row(row: &recipe::UnitFunction) -> Result<FunctionCheck, crate::Error> {
    verify_msvc_row_with_seconds(row, None)
}

/// Verifies a single unit row backed by `msvc:<lib>#<member>` directly against the
/// pinned MSVC archive with an optional per-function emulator time budget in seconds.
pub fn verify_msvc_row_with_seconds(
    row: &recipe::UnitFunction,
    seconds: Option<u64>,
) -> Result<FunctionCheck, crate::Error> {
    let Some((lib_spec, member_index)) = parse_msvc_source(&row.source) else {
        return Ok(FunctionCheck {
            verdict: "no-build".to_string(),
            text: Some(format!("invalid msvc library source `{}`", row.source)),
            ..FunctionCheck::default()
        });
    };
    let lib_path = resolve_msvc_lib(lib_spec)?;
    let archive = cached_archive(&lib_path)?;
    let coff: Arc<ObjectFile> = match cached_member_coff(&lib_path, &archive, member_index)? {
        Some(parsed) => {
            if parsed.function_by_symbol(&row.symbol).is_some() {
                parsed
            } else if let Some(fallback) = archive.find_coff_with_symbol(&row.symbol) {
                Arc::new(fallback)
            } else {
                parsed
            }
        }
        None => match archive.find_coff_with_symbol(&row.symbol) {
            Some(found) => Arc::new(found),
            None => {
                return Ok(FunctionCheck {
                    verdict: "no-function".to_string(),
                    notes: vec![format!(
                        "member #{member_index} / symbol `{}` not found in {lib_spec}",
                        row.symbol
                    )],
                    ..FunctionCheck::default()
                });
            }
        },
    };
    let Some((sym_idx, sec_idx)) = coff.function_by_symbol(&row.symbol) else {
        return Ok(FunctionCheck {
            verdict: "no-function".to_string(),
            notes: vec![format!(
                "symbol `{}` not found in {lib_spec}#{member_index}",
                row.symbol
            )],
            ..FunctionCheck::default()
        });
    };
    let image = OrigImage::load_cached(&paths::executable()?)?;
    let cmp = compare_library_function(
        &image,
        &coff,
        sym_idx,
        sec_idx,
        row.address,
        row.bytes as usize,
    );
    if cmp.matched {
        return Ok(FunctionCheck {
            verdict: "identical".to_string(),
            same: Some(cmp.same),
            bytes: Some(cmp.bytes),
            notes: cmp.notes,
            ..FunctionCheck::default()
        });
    }
    if row.state == recipe::FunctionState::Library {
        let mut symbols = resolve_library_symbols(&image, &coff, &row.source);
        symbols.remove(&row.symbol);
        let mut mangled: Vec<String> = coff
            .symbols
            .iter()
            .flatten()
            .filter(|sym| sym.name.starts_with('?'))
            .map(|sym| sym.name.clone())
            .collect();
        mangled.sort_unstable();
        mangled.dedup();
        let undecorated = msvc::demangle(&mangled)?;
        let root = paths::root()?;
        let export = rebyte_core::db_access::export_db_path_for(&root);
        let cache_db = rebyte_core::db_access::db_path_for(&root);
        let options = emulation_check::Options {
            runs: check_types::RUNS,
            min_runs: check_types::RUNS,
            min_coverage: 1.0,
            seconds: seconds.map(|s| s.max(1)).unwrap_or(check_types::SECONDS) as f64,
            strict_float: false,
        };
        let report = emulation_check::check(
            &coff,
            &image,
            &emulation_check::Target {
                address: row.address,
                size: row.bytes as usize,
                decorated: &row.symbol,
                symbols: &symbols,
                undecorated: &undecorated,
                export: &export,
                cache: Some(&cache_db),
                options: &options,
                progress: None,
            },
        )?;
        return Ok(FunctionCheck {
            verdict: report.verdict.clone(),
            same: Some(cmp.same),
            bytes: Some(cmp.bytes),
            notes: cmp.notes,
            report: Some(report),
            ..FunctionCheck::default()
        });
    }
    Ok(FunctionCheck {
        verdict: "differs".to_string(),
        same: Some(cmp.same),
        bytes: Some(cmp.bytes),
        notes: cmp.notes,
        ..FunctionCheck::default()
    })
}
