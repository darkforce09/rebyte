//! COFF `.lib` archive parser, process-wide archive cache, and pinned MSVC `.lib` resolution.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::engines::binary::object_file::ObjectFile;
use rebyte_core::workspace as paths;

/// Prefix for unit row `source` entries backed by a pinned MSVC `.lib` archive member.
pub const MSVC_SOURCE_PREFIX: &str = "msvc:";

/// A parsed Microsoft COFF `.lib` archive (`!<arch>\n`), storing member byte ranges
/// inside the archive buffer so zero member copies are duplicated in memory.
#[derive(Debug)]
pub struct ParsedArchive {
    data: Vec<u8>,
    /// `(offset, len, name)` for every non-linker archive member, indexed by `member_index`.
    members: Vec<(usize, usize, String)>,
}

impl ParsedArchive {
    /// Parses a COFF `.lib` archive from raw bytes.
    pub fn from_bytes(data: Vec<u8>) -> Result<Self, crate::Error> {
        if !data.starts_with(b"!<arch>\n") {
            return Err(crate::Error::BadObject(
                "not a COFF archive (missing !<arch>)",
            ));
        }
        let mut pos = 8usize;
        let mut longnames: &[u8] = &[];
        let mut members = Vec::new();
        while pos + 60 <= data.len() {
            let hdr = &data[pos..pos + 60];
            if &hdr[58..60] != b"`\n" {
                break;
            }
            let raw_name = std::str::from_utf8(&hdr[0..16]).unwrap_or("").trim();
            let size_str = std::str::from_utf8(&hdr[48..58]).unwrap_or("").trim();
            let Ok(size) = size_str.parse::<usize>() else {
                break;
            };
            let body_start = pos + 60;
            let body_end = body_start.saturating_add(size).min(data.len());
            let next = body_start.saturating_add(size).saturating_add(size & 1);
            if raw_name == "/" {
                pos = next;
                continue;
            }
            if raw_name == "//" {
                longnames = &data[body_start..body_end];
                pos = next;
                continue;
            }
            let name = if let Some(digits) = raw_name.strip_prefix('/')
                && let Ok(off) = digits.trim_end_matches('/').parse::<usize>()
                && off < longnames.len()
            {
                let rest = &longnames[off..];
                let end = rest
                    .iter()
                    .position(|&b| b == 0 || b == b'\n')
                    .unwrap_or(rest.len());
                String::from_utf8_lossy(&rest[..end]).into_owned()
            } else {
                raw_name.trim_end_matches('/').to_string()
            };
            members.push((body_start, body_end - body_start, name));
            pos = next;
        }
        Ok(Self { data, members })
    }

    /// Loads and parses a `.lib` archive from disk.
    pub fn load(path: &Path) -> Result<Self, crate::Error> {
        let data = std::fs::read(path).map_err(|source| crate::Error::Read {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_bytes(data)
    }

    /// Number of non-linker archive members.
    pub fn len(&self) -> usize {
        self.members.len()
    }

    /// Whether the archive contains no object members.
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// Returns the raw bytes and name of member `index` when it is an x64 COFF object (`0x8664`).
    pub fn coff_member(&self, index: usize) -> Option<(&[u8], &str)> {
        let (off, len, name) = self.members.get(index)?;
        let slice = self.data.get(*off..*off + *len)?;
        if slice.len() < 20 || u16::from_le_bytes([slice[0], slice[1]]) != 0x8664 {
            return None;
        }
        Some((slice, name.as_str()))
    }

    /// Fallback lookup when a member index moved across compiler patch versions: scans
    /// x64 COFF members for an exact symbol definition.
    pub fn find_coff_with_symbol(&self, symbol_name: &str) -> Option<ObjectFile> {
        for index in 0..self.members.len() {
            let Some((bytes, _)) = self.coff_member(index) else {
                continue;
            };
            let Ok(coff) = ObjectFile::from_bytes(bytes) else {
                continue;
            };
            if coff.function_by_symbol(symbol_name).is_some() {
                return Some(coff);
            }
        }
        None
    }
}

/// Process-wide cache of parsed `.lib` archives so verification reads each `.lib` once.
pub(crate) fn cached_archive(path: &Path) -> Result<Arc<ParsedArchive>, crate::Error> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Arc<ParsedArchive>>>> = OnceLock::new();
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(found) = cache
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&canonical)
        .cloned()
    {
        return Ok(found);
    }
    let loaded = Arc::new(ParsedArchive::load(&canonical)?);
    let mut guard = cache.lock().unwrap_or_else(|p| p.into_inner());
    Ok(guard.entry(canonical).or_insert(loaded).clone())
}

/// Parses `"msvc:<lib_spec>#<member_index>"` into `(<lib_spec>, <member_index>)`.
pub fn parse_msvc_source(source: &str) -> Option<(&str, usize)> {
    let rest = source.strip_prefix(MSVC_SOURCE_PREFIX)?;
    let (lib_spec, member_str) = rest.rsplit_once('#')?;
    if lib_spec.is_empty() || lib_spec.contains("..") {
        return None;
    }
    let member_index = member_str.parse::<usize>().ok()?;
    Some((lib_spec, member_index))
}

/// Locates the pinned MSVC x64 `.lib` directory alongside the pinned `cl.exe`.
pub fn msvc_lib_dir() -> Result<PathBuf, crate::Error> {
    let bin = crate::engines::msvc::toolset::compiler_bin()?;
    // `.../VC/Tools/MSVC/<ver>/bin/Hostx64/x64` -> go up 3 levels to `<ver>`.
    let ver_dir = bin
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .ok_or_else(|| {
            crate::Error::Service(format!(
                "cannot derive MSVC lib/x64 directory from {}",
                bin.display()
            ))
        })?;
    let lib_dir = ver_dir.join("lib").join("x64");
    if lib_dir.is_dir() {
        Ok(lib_dir)
    } else {
        Err(crate::Error::Service(format!(
            "MSVC x64 lib directory not found at {}",
            lib_dir.display()
        )))
    }
}

/// Locates the latest Windows SDK UCRT x64 lib directory under `.rebyte/tools/msvc/Windows Kits/10/Lib/`.
pub(crate) fn msvc_ucrt_lib_dir() -> Option<PathBuf> {
    let kits = paths::msvc_dir()
        .ok()?
        .join("Windows Kits")
        .join("10")
        .join("Lib");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(kits)
        .ok()?
        .flatten()
        .map(|entry| entry.path().join("ucrt").join("x64"))
        .filter(|dir| dir.is_dir())
        .collect();
    versions.sort();
    versions.pop()
}

/// Resolves `"msvc:<lib_spec>"` to an on-disk `.lib` path inside `.rebyte/tools/msvc/`.
pub fn resolve_msvc_lib(lib_spec: &str) -> Result<PathBuf, crate::Error> {
    if let Some(ucrt_name) = lib_spec.strip_prefix("ucrt/")
        && let Some(ucrt_dir) = msvc_ucrt_lib_dir()
    {
        let candidate = ucrt_dir.join(ucrt_name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    let lib_dir = msvc_lib_dir()?;
    let candidate = lib_dir.join(lib_spec);
    if candidate.is_file() {
        return Ok(candidate);
    }
    Err(crate::Error::Service(format!(
        "pinned MSVC archive `{lib_spec}` not found in {}",
        lib_dir.display()
    )))
}
