//! The game's executable as addressable bytes.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use rebyte_core::project;

use crate::Error;
use crate::engines::binary::disasm::OrigFunctionAnalysis;

#[cfg(test)]
mod tests;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// One section of the executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Where the section lives when the image is loaded at [`OrigImage::image_base`].
    pub start: u64,
    /// How many bytes it occupies there.
    pub size: u64,
    /// Offset of its bytes in the file.
    pub raw: usize,
    /// How many bytes the file holds.
    pub raw_size: usize,
    /// Whether the program may write it.
    pub writable: bool,
    /// Whether the section holds executable code.
    pub executable: bool,
}

#[derive(Default)]
struct OrigCaches {
    readonly_hits: Mutex<HashMap<Vec<u8>, Option<u64>>>,
    leaf_preserved: RwLock<HashMap<u64, u16>>,
    orig_analysis: RwLock<HashMap<(u64, usize), Arc<OrigFunctionAnalysis>>>,
    /// Addresses of the cells the relocation table names, in rising order.
    relocated: OnceLock<Vec<u64>>,
}

impl fmt::Debug for OrigCaches {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OrigCaches { .. }")
    }
}

/// The original executable's bytes with its section table.
#[derive(Debug, Clone)]
pub struct OrigImage {
    id: u64,
    image_base: u64,
    data: Vec<u8>,
    /// The sections in file order.
    pub sections: Vec<Section>,
    caches: Arc<OrigCaches>,
}

impl OrigImage {
    /// Reads and parses an executable file using the active project manifest's preferred image base.
    pub fn load(path: &Path) -> Result<Self, Error> {
        Self::load_with_base(path, project::active().target.image_base)
    }

    /// Reads and parses an executable file using an explicit `image_base`.
    pub fn load_with_base(path: &Path, image_base: u64) -> Result<Self, Error> {
        let data = std::fs::read(path).map_err(|source| Error::Read {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_bytes_with_base(data, image_base)
    }

    /// Reads and parses an executable file once per process, sharing it via `Arc`.
    pub fn load_cached(path: &Path) -> Result<Arc<Self>, Error> {
        Self::load_cached_with_base(path, project::active().target.image_base)
    }

    /// Reads and parses an executable file once per `(canonical_path, image_base)`, sharing via `Arc`.
    pub fn load_cached_with_base(path: &Path, image_base: u64) -> Result<Arc<Self>, Error> {
        type ImageCache = HashMap<(PathBuf, u64), Arc<OrigImage>>;
        static CACHE: OnceLock<Mutex<ImageCache>> = OnceLock::new();
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let key = (canonical, image_base);
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Some(hit) = cache
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .get(&key)
            .cloned()
        {
            return Ok(hit);
        }
        let loaded = Arc::new(Self::load_with_base(path, image_base)?);
        let mut guard = cache.lock().unwrap_or_else(|error| error.into_inner());
        Ok(guard.entry(key).or_insert(loaded).clone())
    }

    /// Parses executable bytes, reading PE32+ `OptionalHeader.ImageBase` when present and falling
    /// back to [`project::DEFAULT_X64_IMAGE_BASE`] for minimal synthetic test PEs.
    pub fn from_bytes(data: Vec<u8>) -> Result<Self, Error> {
        let pe = u32_at(&data, 0x3c)? as usize;
        let optional = u16_at(&data, pe + 20)? as usize;
        let base = if optional >= 32
            && u16_at(&data, pe + 24).ok() == Some(0x20b)
            && let Some(raw_base) = u64_opt(&data, pe + 24 + 24)
            && raw_base != 0
        {
            raw_base
        } else {
            project::DEFAULT_X64_IMAGE_BASE
        };
        Self::from_bytes_with_base(data, base)
    }

    /// Parses executable bytes using an explicit preferred `image_base`.
    pub fn from_bytes_with_base(data: Vec<u8>, image_base: u64) -> Result<Self, Error> {
        let pe = u32_at(&data, 0x3c)? as usize;
        let count = u16_at(&data, pe + 6)? as usize;
        let optional = u16_at(&data, pe + 20)? as usize;
        let mut sections = Vec::with_capacity(count);
        for index in 0..count {
            let at = pe + 24 + optional + 40 * index;
            let virtual_size = u32_at(&data, at + 8)? as u64;
            let rva = u32_at(&data, at + 12)? as u64;
            let raw_size = u32_at(&data, at + 16)? as usize;
            let raw = u32_at(&data, at + 20)? as usize;
            let flags = u32_at(&data, at + 36)?;
            sections.push(Section {
                start: image_base + rva,
                size: virtual_size.max(raw_size as u64),
                raw,
                raw_size,
                writable: flags & 0x8000_0000 != 0,
                executable: flags & 0x2000_0000 != 0,
            });
        }
        Ok(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            image_base,
            data,
            sections,
            caches: Arc::new(OrigCaches::default()),
        })
    }

    /// Preferred load address of this PE image.
    pub fn image_base(&self) -> u64 {
        self.image_base
    }

    /// Returns `(virtual_address, size)` of the PE32+ Exception Directory (`.pdata`), if present.
    pub fn exception_directory(&self) -> Option<(u64, usize)> {
        let pe = u32_at(&self.data, 0x3c).ok()? as usize;
        let optional = u16_at(&self.data, pe + 20).ok()? as usize;
        if optional < 144 || u16_at(&self.data, pe + 24).ok() != Some(0x20b) {
            return None;
        }
        // OptionalHeader64 DataDirectory[3] (IMAGE_DIRECTORY_ENTRY_EXCEPTION):
        // offset 112 + 3 * 8 = 136 from OptionalHeader start (pe + 24).
        let dd_off = pe + 24 + 136;
        let rva = u32_at(&self.data, dd_off).ok()? as u64;
        let size = u32_at(&self.data, dd_off + 4).ok()? as usize;
        if rva == 0 || size < 12 {
            return None;
        }
        Some((self.image_base.saturating_add(rva), size))
    }

    /// `(virtual_address, size)` of data directory `index` of a PE32+ header, if it has one.
    fn directory(&self, index: usize) -> Option<(u64, u64)> {
        let pe = u32_at(&self.data, 0x3c).ok()? as usize;
        let optional = u16_at(&self.data, pe + 20).ok()? as usize;
        let count = u32_at(&self.data, pe + 24 + 108).ok()? as usize;
        let magic = u16_at(&self.data, pe + 24).ok()?;
        if magic != 0x20b || index >= count || optional < 112 + 8 * (index + 1) {
            return None;
        }
        let at = pe + 24 + 112 + 8 * index;
        let rva = u64::from(u32_at(&self.data, at).ok()?);
        let size = u64::from(u32_at(&self.data, at + 4).ok()?);
        (rva != 0 && size != 0).then(|| (self.image_base.saturating_add(rva), size))
    }

    /// Addresses of the cells the relocation table (data directory 5) names, in rising order.
    fn relocated_cells(&self) -> Vec<u64> {
        let mut cells = Vec::new();
        let Some((start, size)) = self.directory(5) else {
            return cells;
        };
        let end = start.saturating_add(size);
        let mut at = start;
        while at.saturating_add(8) <= end {
            let head = self.read(at, 8);
            let page = u64::from(u32::from_le_bytes([head[0], head[1], head[2], head[3]]));
            let length = u64::from(u32::from_le_bytes([head[4], head[5], head[6], head[7]]));
            if length < 8 {
                break;
            }
            let entries = self.read(at + 8, (length.min(end - at) - 8) as usize);
            for entry in entries.as_chunks::<2>().0 {
                let entry = u16::from_le_bytes(*entry);
                // An entry of type 0 only pads its block.
                if entry >> 12 != 0 {
                    cells.push(self.image_base + page + u64::from(entry & 0xfff));
                }
            }
            at += length;
        }
        cells.sort_unstable();
        cells
    }

    /// Whether the loader writes any of the `size` bytes at `address`: an imported address
    /// (data directory 12) or a relocated cell of eight bytes.
    fn loader_writes(&self, address: u64, size: u64) -> bool {
        let end = address.saturating_add(size);
        if let Some((start, length)) = self.directory(12)
            && address < start.saturating_add(length)
            && start < end
        {
            return true;
        }
        let cells = self.caches.relocated.get_or_init(|| self.relocated_cells());
        let from = cells.partition_point(|&cell| cell.saturating_add(8) <= address);
        cells.get(from).is_some_and(|&cell| cell < end)
    }

    /// The four bytes at `address`, when nothing changes them once the program runs: bytes
    /// the file holds in a section the program may not write, which the loader leaves as they
    /// are.
    pub fn constant_u32(&self, address: u64) -> Option<u32> {
        if self.section_of(address)?.writable || self.loader_writes(address, 4) {
            return None;
        }
        let bytes = self.slice_at(address, 4)?;
        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Monotonic process-unique identifier for this loaded image, preserved across clones.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The section holding an address, if any.
    pub fn section_of(&self, address: u64) -> Option<&Section> {
        self.sections
            .iter()
            .find(|section| section.start <= address && address < section.start + section.size)
    }

    /// The raw in-file bytes of `section` (without trailing zero padding).
    pub fn section_raw_slice(&self, section: &Section) -> &[u8] {
        let from = section.raw.min(self.data.len());
        let until = section
            .raw
            .saturating_add(section.raw_size)
            .min(self.data.len())
            .min(from.saturating_add(section.size as usize));
        &self.data[from..until]
    }

    /// Zero-copy slice of raw file bytes at `address` when `[address, address + size)` lies
    /// completely within one section's in-file raw bytes.
    pub fn slice_at(&self, address: u64, size: usize) -> Option<&[u8]> {
        let section = self.section_of(address)?;
        let offset = usize::try_from(address - section.start).ok()?;
        let end_off = offset.checked_add(size)?;
        if end_off > section.raw_size {
            return None;
        }
        let from = section.raw.checked_add(offset)?;
        let until = from.checked_add(size)?;
        self.data.get(from..until)
    }

    /// Returns `true` iff reading `expected.len()` bytes at `address` equals `expected`
    /// (including zero-padded bytes outside raw file data or unmapped addresses).
    pub fn bytes_eq(&self, address: u64, expected: &[u8]) -> bool {
        let Some(section) = self.section_of(address) else {
            return expected.iter().all(|&b| b == 0);
        };
        let offset = address - section.start;
        if offset < section.raw_size as u64 {
            let from = section.raw.saturating_add(offset as usize);
            let raw_end = section
                .raw
                .saturating_add(section.raw_size)
                .min(self.data.len());
            let have = raw_end.saturating_sub(from).min(expected.len());
            let raw_slice = self.data.get(from..from + have).unwrap_or(&[]);
            raw_slice == &expected[..have] && expected[have..].iter().all(|&b| b == 0)
        } else {
            expected.iter().all(|&b| b == 0)
        }
    }

    /// Reads file bytes at `address` into `out`, zeroing any bytes outside the file.
    pub fn read_into(&self, address: u64, out: &mut [u8]) {
        out.fill(0);
        let Some(section) = self.section_of(address) else {
            return;
        };
        let offset = address - section.start;
        if offset < section.raw_size as u64 {
            let from = section.raw.saturating_add(offset as usize);
            let until = section
                .raw
                .saturating_add(section.raw_size)
                .min(from.saturating_add(out.len()))
                .min(self.data.len());
            let have = until.saturating_sub(from);
            out[..have].copy_from_slice(self.data.get(from..from + have).unwrap_or(&[]));
        }
    }

    /// The bytes the file holds at an address; zeros where the file holds none.
    pub fn read(&self, address: u64, size: usize) -> Vec<u8> {
        let mut out = vec![0; size];
        self.read_into(address, &mut out);
        out
    }

    /// An address in a read-only section holding `blob`, for a literal the compiler emitted.
    pub fn find_readonly(&self, blob: &[u8]) -> Option<u64> {
        if blob.is_empty() {
            return None;
        }
        if let Some(&hit) = self
            .caches
            .readonly_hits
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .get(blob)
        {
            return hit;
        }
        let first = blob[0];
        let mut found = None;
        for section in &self.sections {
            if section.writable {
                continue;
            }
            let until = section
                .raw
                .saturating_add(section.raw_size)
                .min(self.data.len());
            let Some(area) = self.data.get(section.raw..until) else {
                continue;
            };
            if area.len() < blob.len() {
                continue;
            }
            let limit = area.len() - blob.len();
            let mut pos = 0;
            while pos <= limit {
                let Some(rel) = area[pos..=limit].iter().position(|&b| b == first) else {
                    break;
                };
                let at = pos + rel;
                if &area[at..at + blob.len()] == blob {
                    found = Some(section.start + at as u64);
                    break;
                }
                pos = at + 1;
            }
            if found.is_some() {
                break;
            }
        }
        self.caches
            .readonly_hits
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(blob.to_vec(), found);
        found
    }

    pub(crate) fn cached_leaf_preserved(&self, target: u64) -> Option<u16> {
        self.caches
            .leaf_preserved
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .get(&target)
            .copied()
    }

    pub(crate) fn cache_leaf_preserved(&self, target: u64, mask: u16) {
        self.caches
            .leaf_preserved
            .write()
            .unwrap_or_else(|error| error.into_inner())
            .insert(target, mask);
    }

    pub(crate) fn cached_orig_analysis(
        &self,
        address: u64,
        size: usize,
    ) -> Option<Arc<OrigFunctionAnalysis>> {
        self.caches
            .orig_analysis
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .get(&(address, size))
            .cloned()
    }

    pub(crate) fn cache_orig_analysis(
        &self,
        address: u64,
        size: usize,
        analysis: Arc<OrigFunctionAnalysis>,
    ) -> Arc<OrigFunctionAnalysis> {
        self.caches
            .orig_analysis
            .write()
            .unwrap_or_else(|error| error.into_inner())
            .entry((address, size))
            .or_insert(analysis)
            .clone()
    }
}

fn u16_at(data: &[u8], at: usize) -> Result<u16, Error> {
    data.get(at..at + 2)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or(Error::BadImage("the headers end before the section table"))
}

fn u32_at(data: &[u8], at: usize) -> Result<u32, Error> {
    data.get(at..at + 4)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or(Error::BadImage("the headers end before the section table"))
}

fn u64_opt(data: &[u8], at: usize) -> Option<u64> {
    data.get(at..at + 8)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u64::from_le_bytes)
}
