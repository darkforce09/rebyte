//! The few PE32+ records the tracer reads that the shared image parser does not: the CodeView
//! (RSDS) debug record, the export names and the TLS index address.

/// Identity of the PDB a PE was linked with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugIdentity {
    /// GUID in symbol-server form (Data1, Data2, Data3 as big-endian hex, then Data4 bytes).
    pub guid: String,
    /// PDB age.
    pub age: u32,
    /// PDB path recorded by the linker.
    pub pdb_path: String,
}

impl DebugIdentity {
    /// Symbol-server key: GUID followed by the age in hex.
    pub fn key(&self) -> String {
        format!("{}{:X}", self.guid, self.age)
    }
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(data: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?))
}

struct Headers {
    image_base: u64,
    directories: usize,
    sections: Vec<(u32, u32, u32, u32)>,
}

fn headers(data: &[u8]) -> Option<Headers> {
    let pe = u32_at(data, 0x3c)? as usize;
    if data.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let count = usize::from(u16_at(data, pe + 6)?);
    let optional_size = usize::from(u16_at(data, pe + 20)?);
    let optional = pe + 24;
    if u16_at(data, optional)? != 0x20b {
        return None;
    }
    let image_base = u64_at(data, optional + 24)?;
    let mut sections = Vec::with_capacity(count);
    for index in 0..count {
        let at = optional + optional_size + 40 * index;
        let virtual_size = u32_at(data, at + 8)?;
        let rva = u32_at(data, at + 12)?;
        let raw_size = u32_at(data, at + 16)?;
        let raw = u32_at(data, at + 20)?;
        sections.push((rva, virtual_size.max(raw_size), raw, raw_size));
    }
    Some(Headers {
        image_base,
        directories: optional + 112,
        sections,
    })
}

fn offset_of(headers: &Headers, rva: u32) -> Option<usize> {
    headers
        .sections
        .iter()
        .find(|(start, size, _, raw_size)| {
            rva >= *start && rva < start + size && rva - start < *raw_size
        })
        .map(|(start, _, raw, _)| (raw + (rva - start)) as usize)
}

fn directory(data: &[u8], headers: &Headers, index: usize) -> Option<(u32, u32)> {
    let at = headers.directories + 8 * index;
    let rva = u32_at(data, at)?;
    let size = u32_at(data, at + 4)?;
    (rva != 0 && size != 0).then_some((rva, size))
}

/// Reads the CodeView RSDS record of a PE32+ image.
pub fn debug_identity(data: &[u8]) -> Option<DebugIdentity> {
    let headers = headers(data)?;
    let (rva, size) = directory(data, &headers, 6)?;
    let base = offset_of(&headers, rva)?;
    for entry in 0..(size as usize / 28) {
        let at = base + 28 * entry;
        if u32_at(data, at + 12)? != 2 {
            continue;
        }
        let raw = u32_at(data, at + 24)? as usize;
        if data.get(raw..raw + 4)? != b"RSDS" {
            continue;
        }
        let d1 = u32_at(data, raw + 4)?;
        let d2 = u16_at(data, raw + 8)?;
        let d3 = u16_at(data, raw + 10)?;
        let d4 = data.get(raw + 12..raw + 20)?;
        let age = u32_at(data, raw + 20)?;
        let path_bytes = data.get(raw + 24..)?;
        let end = path_bytes.iter().position(|b| *b == 0)?;
        let mut guid = format!("{d1:08X}{d2:04X}{d3:04X}");
        for byte in d4 {
            guid.push_str(&format!("{byte:02X}"));
        }
        return Some(DebugIdentity {
            guid,
            age,
            pdb_path: String::from_utf8_lossy(&path_bytes[..end]).into_owned(),
        });
    }
    None
}

/// Names of a PE32+ image's exports, in table order.
pub fn export_names(data: &[u8]) -> Option<Vec<String>> {
    let headers = headers(data)?;
    let (rva, _) = directory(data, &headers, 0)?;
    let at = offset_of(&headers, rva)?;
    let count = u32_at(data, at + 24)? as usize;
    let names_rva = u32_at(data, at + 32)?;
    let names = offset_of(&headers, names_rva)?;
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let name_rva = u32_at(data, names + 4 * index)?;
        let start = offset_of(&headers, name_rva)?;
        let bytes = data.get(start..)?;
        let end = bytes.iter().position(|b| *b == 0)?;
        out.push(String::from_utf8_lossy(&bytes[..end]).into_owned());
    }
    Some(out)
}

/// RVA of the image's `_tls_index` (from the TLS directory's `AddressOfIndex`).
pub fn tls_index_rva(data: &[u8]) -> Option<u32> {
    let headers = headers(data)?;
    let (rva, _) = directory(data, &headers, 9)?;
    let at = offset_of(&headers, rva)?;
    let index_va = u64_at(data, at + 16)?;
    u32::try_from(index_va.checked_sub(headers.image_base)?).ok()
}

/// Section RVA ranges `(start, size)` in header order (section numbers are 1-based indexes).
pub fn section_ranges(data: &[u8]) -> Option<Vec<(u32, u32)>> {
    let headers = headers(data)?;
    Some(
        headers
            .sections
            .iter()
            .map(|(start, size, _, _)| (*start, *size))
            .collect(),
    )
}
