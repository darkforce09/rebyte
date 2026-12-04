//! Object files as the compiler writes them: sections, symbols, relocations.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use crate::Error;
use crate::engines::binary::call_sites::ParsedCodeView;

mod coff_writer;
mod index;
#[cfg(test)]
mod tests;

pub use coff_writer::{build_orig_function_coff, write_coff};
use index::{ObjectCache, ObjectIndex};

/// Flag bit marking a section as holding code.
pub const CODE: u32 = 0x20;

/// AMD64 relocations relative to the end of the field, and the bytes following the field.
pub const fn rel32_trailing(kind: u16) -> Option<usize> {
    match kind {
        4 => Some(0),
        5 => Some(1),
        6 => Some(2),
        7 => Some(3),
        8 => Some(4),
        9 => Some(5),
        _ => None,
    }
}

/// One relocation: where in the section, which symbol, what kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reloc {
    pub offset: u32,
    pub symbol: u32,
    pub kind: u16,
}

/// One section of the object.
#[derive(Debug, Clone)]
pub struct Section {
    pub name: String,
    pub data: Vec<u8>,
    pub flags: u32,
    pub relocs: Vec<Reloc>,
}

/// One symbol of the object.
#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub value: u32,
    pub section: i16,
    pub kind: u16,
    pub storage: u8,
}

/// The parsed object: sections and symbols (with `None` for auxiliary slots).
#[derive(Debug, Clone)]
pub struct ObjectFile {
    pub sections: Vec<Section>,
    pub symbols: Vec<Option<Symbol>>,
    cache: Arc<ObjectCache>,
}

/// Strips trailing x86-64 alignment padding (`0xCC`, `0x90`, and standard multi-byte NOPs
/// that MSVC emits before inline `switch` jump tables or between functions).
pub fn trim_x64_padding(mut bytes: &[u8]) -> &[u8] {
    const MULTI_NOPS: &[&[u8]] = &[
        &[0x66, 0x66, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
        &[0x66, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
        &[0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
        &[0x0f, 0x1f, 0x80, 0x00, 0x00, 0x00, 0x00],
        &[0x66, 0x0f, 0x1f, 0x44, 0x00, 0x00],
        &[0x0f, 0x1f, 0x44, 0x00, 0x00],
        &[0x0f, 0x1f, 0x40, 0x00],
        &[0x66, 0x66, 0x66, 0x90],
        &[0x0f, 0x1f, 0x00],
        &[0x66, 0x66, 0x90],
        &[0x66, 0x90],
    ];
    loop {
        while let Some((&0xcc, rest)) = bytes.split_last() {
            bytes = rest;
        }
        let mut stripped = false;
        for nop in MULTI_NOPS {
            if let Some(rest) = bytes.strip_suffix(*nop) {
                bytes = rest;
                stripped = true;
                break;
            }
        }
        if stripped {
            continue;
        }
        if let Some((&0x90, rest)) = bytes.split_last() {
            bytes = rest;
            continue;
        }
        break;
    }
    bytes
}

/// The class a decorated MSVC function name belongs to: `ShipEPE` for
/// `?FUN_140e6ea90@ShipEPE@@UEAAHXZ`, `Inner@Outer` for a nested class, and the empty string for
/// a free function (`?FUN_14029bf40@@YAXPEAX@Z`) or a name that is not decorated.
fn class_scope(name: &str) -> &str {
    let Some(rest) = name.strip_prefix('?') else {
        return "";
    };
    let Some(at) = rest.find('@') else {
        return "";
    };
    let after = &rest[at + 1..];
    match after.find("@@") {
        Some(end) if !after.starts_with('@') => &after[..end],
        _ => "",
    }
}

/// Whether a decorated MSVC name is the compiler's adjustor thunk of a virtual method
/// (`?FUN_140e6ea90@ShipEPE@@WDA@EAAHXZ`, shown as `[thunk]: ... adjustor{48}`). The thunk is a
/// function of its own in the game, so it is no second signature of the method it forwards to.
fn is_adjustor_thunk(name: &str) -> bool {
    let scope = class_scope(name);
    if scope.is_empty() {
        return false;
    }
    name.find("@@")
        .and_then(|end| name[end + 2..].chars().next())
        .is_some_and(|access| matches!(access, 'G' | 'H' | 'O' | 'P' | 'W' | 'X'))
}

/// Extracts the primary `FUN_14...` address when `name` directly denotes a `FUN_14...` function
/// symbol (`?FUN_14xxxxxxx@...` in MSVC C++ mangling or exact `FUN_14xxxxxxx` under `extern "C"`).
/// Ignores vftables (`??_7...`), RTTI (`??_R...`), static locals (`?var@?1??FUN_...`), and
/// helper names like `FUN_14xxxxxxx_helper`.
pub fn primary_fun_address(name: &str) -> Option<u64> {
    let rest = if let Some(after) = name.strip_prefix("?FUN_") {
        after
    } else {
        let after = name.strip_prefix("FUN_")?;
        if after.len() != 9 {
            return None;
        }
        after
    };
    let bytes = rest.as_bytes();
    if bytes.len() < 9 || !bytes.starts_with(b"14") || !bytes[..9].iter().all(u8::is_ascii_hexdigit)
    {
        return None;
    }
    if bytes.len() > 9 && bytes[9] != b'@' {
        return None;
    }
    u64::from_str_radix(&rest[..9], 16).ok()
}

/// The game address a name carries (`FUN_`, `DAT_`, `PTR_` and the address), if any.
pub fn address_of_name(name: &str) -> Option<u64> {
    let bytes = name.as_bytes();
    for at in 0..bytes.len().saturating_sub(12) {
        let tag = &bytes[at..at + 4];
        if tag != b"FUN_" && tag != b"DAT_" && tag != b"PTR_" {
            continue;
        }
        let digits = &bytes[at + 4..at + 13];
        if digits.len() == 9
            && digits.starts_with(b"14")
            && digits.iter().all(u8::is_ascii_hexdigit)
        {
            return u64::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok();
        }
    }
    None
}

impl ObjectFile {
    /// Constructs an [`ObjectFile`] from explicit sections and symbol slots.
    pub fn new(sections: Vec<Section>, symbols: Vec<Option<Symbol>>) -> Self {
        Self {
            sections,
            symbols,
            cache: Arc::new(ObjectCache::default()),
        }
    }

    /// Reads and parses an object file.
    pub fn load(path: &Path) -> Result<Self, Error> {
        let data = std::fs::read(path).map_err(|source| Error::Read {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_bytes(&data)
    }

    /// Parses object bytes: sections, relocations, symbols.
    pub fn from_bytes(data: &[u8]) -> Result<Self, Error> {
        let section_count = u16_at(data, 2)? as usize;
        let symbol_table = u32_at(data, 8)? as usize;
        let symbol_count = u32_at(data, 12)? as usize;
        let strings = symbol_table + 18 * symbol_count;
        let mut sections = Vec::with_capacity(section_count);
        for index in 0..section_count {
            let base = 20 + 40 * index;
            let name = data
                .get(base..base + 8)
                .ok_or(Error::BadObject("the headers end before the sections"))?;
            let raw_size = u32_at(data, base + 16)? as usize;
            let raw = u32_at(data, base + 20)? as usize;
            let relocations = u32_at(data, base + 24)? as usize;
            let raw_reloc_count = u16_at(data, base + 32)? as usize;
            let flags = u32_at(data, base + 36)?;
            const NRELOC_OVFL: u32 = 0x0100_0000;
            let (reloc_start, relocation_count) =
                if (flags & NRELOC_OVFL) != 0 && raw_reloc_count == 0xffff && relocations > 0 {
                    (1usize, u32_at(data, relocations)? as usize)
                } else {
                    (0usize, raw_reloc_count)
                };
            let mut relocs = Vec::with_capacity(relocation_count.saturating_sub(reloc_start));
            for slot in reloc_start..relocation_count {
                let at = relocations + 10 * slot;
                relocs.push(Reloc {
                    offset: u32_at(data, at)?,
                    symbol: u32_at(data, at + 4)?,
                    kind: u16_at(data, at + 8)?,
                });
            }
            sections.push(Section {
                name: String::from_utf8_lossy(name)
                    .trim_end_matches('\0')
                    .to_string(),
                data: data.get(raw..raw + raw_size).unwrap_or(&[]).to_vec(),
                flags,
                relocs,
            });
        }
        let mut symbols = Vec::with_capacity(symbol_count);
        let mut index = 0;
        while index < symbol_count {
            let base = symbol_table + 18 * index;
            let raw_name = data
                .get(base..base + 8)
                .ok_or(Error::BadObject("the symbol table runs past the file"))?;
            let name = if raw_name.starts_with(b"\0\0\0\0") {
                let offset = strings + u32_at(raw_name, 4)? as usize;
                let end = data[offset..]
                    .iter()
                    .position(|byte| *byte == 0)
                    .map(|len| offset + len)
                    .unwrap_or(data.len());
                String::from_utf8_lossy(data.get(offset..end).unwrap_or(&[])).into_owned()
            } else {
                String::from_utf8_lossy(raw_name)
                    .trim_end_matches('\0')
                    .to_string()
            };
            let value = u32_at(data, base + 8)?;
            let section = i16_at(data, base + 12)?;
            let kind = u16_at(data, base + 14)?;
            let storage = *data
                .get(base + 16)
                .ok_or(Error::BadObject("the symbol table runs past the file"))?;
            let auxiliary = *data
                .get(base + 17)
                .ok_or(Error::BadObject("the symbol table runs past the file"))?
                as usize;
            symbols.push(Some(Symbol {
                name,
                value,
                section,
                kind,
                storage,
            }));
            symbols.extend(std::iter::repeat_n(None, auxiliary));
            index += 1 + auxiliary;
        }
        Ok(Self::new(sections, symbols))
    }

    fn index(&self) -> &ObjectIndex {
        self.cache.index.get_or_init(|| ObjectIndex::build(self))
    }

    pub(crate) fn cached_codeview(&self, init: impl FnOnce() -> ParsedCodeView) -> &ParsedCodeView {
        self.cache.codeview.get_or_init(init)
    }

    /// Every function the object defines, as (symbol, section) indexes.
    pub fn functions(&self) -> Vec<(usize, usize)> {
        self.index().functions.clone()
    }

    /// The function for a game address: by its decorated name when one is given, else by
    /// `FUN_<address>`.
    pub fn function(&self, address: u64, decorated: &str) -> Option<(usize, usize)> {
        let index = self.index();
        if !decorated.is_empty() {
            index.by_fn_name.get(decorated).copied()
        } else {
            index.by_fun_addr.get(&address).copied()
        }
    }

    /// Every external or static function defined in a code section (for library `.lib`
    /// matching, where internal runtime helpers carry `IMAGE_SYM_CLASS_STATIC` = 3).
    pub fn all_functions(&self) -> Vec<(usize, usize)> {
        self.index().all_functions.clone()
    }

    /// Detects same-TU C++ overload clashes where one `FUN_<addr>` game address is **defined** in
    /// this translation unit (`section > 0` in a code section) and also appears under at least one
    /// other distinct COFF symbol name (for example an earlier `extern void FUN_14...(void*)` and
    /// a later definition `void FUN_14...(void*, int)` compiling as separate MSVC overloads, or
    /// two conflicting definitions in the same TU).
    ///
    /// Purely external (`section == 0`-only) declarations of callees defined in other TUs — such
    /// as L0 pattern-generator `namespace l0_<addr> { extern ... FUN_...; }` blocks — are ignored
    /// because they never shadow or overload a definition inside this object file.
    ///
    /// A member that another class declares under the same name is not a clash: it is the
    /// virtual a base class declares and the defining class overrides, which the base's vtable
    /// leaves in the object as an undefined symbol (`?FUN_14...@Base@@...` beside the defined
    /// `?FUN_14...@Derived@@...`). Neither is the adjustor thunk the compiler emits for a method
    /// of a class with several bases. A free definition beside a member declaration still clashes.
    ///
    /// Returns sorted `(address, sorted_decorated_symbols)` pairs for every clashing address.
    pub fn conflicting_fun_overloads(&self) -> Vec<(u64, Vec<String>)> {
        // Per address: the names this object defines, and the names it only refers to.
        type Names = std::collections::BTreeSet<String>;
        let mut by_addr: std::collections::BTreeMap<u64, (Names, Names)> =
            std::collections::BTreeMap::new();
        for slot in &self.symbols {
            let Some(sym) = slot.as_ref() else {
                continue;
            };
            if sym.storage != 2 {
                continue;
            }
            // Only consider defined code functions (`section > 0` in a CODE section with
            // `kind == 0x20`) or undefined external function declarations (`section == 0`).
            let is_defined_fn = sym.section > 0
                && sym.kind == 0x20
                && self
                    .sections
                    .get((sym.section - 1) as usize)
                    .is_some_and(|sec| (sec.flags & CODE) != 0);
            let is_extern_decl = sym.section == 0;
            if !is_defined_fn && !is_extern_decl {
                continue;
            }
            if is_adjustor_thunk(&sym.name) {
                continue;
            }
            if let Some(addr) = primary_fun_address(&sym.name) {
                let entry = by_addr.entry(addr).or_default();
                if is_defined_fn {
                    entry.0.insert(sym.name.clone());
                } else {
                    entry.1.insert(sym.name.clone());
                }
            }
        }
        by_addr
            .into_iter()
            .filter_map(|(addr, (defined, referenced))| {
                if defined.is_empty() {
                    return None;
                }
                let defined_in: Vec<&str> = defined.iter().map(|name| class_scope(name)).collect();
                let all_members = defined_in.iter().all(|scope| !scope.is_empty());
                let mut syms = defined.clone();
                for name in referenced {
                    let scope = class_scope(&name);
                    let other_class =
                        all_members && !scope.is_empty() && !defined_in.contains(&scope);
                    if !other_class {
                        syms.insert(name);
                    }
                }
                (syms.len() >= 2).then(|| (addr, syms.into_iter().collect()))
            })
            .collect()
    }

    /// Finds an external or static function by its exact COFF symbol name.
    pub fn function_by_symbol(&self, symbol_name: &str) -> Option<(usize, usize)> {
        if symbol_name.is_empty() {
            return None;
        }
        self.index().by_all_name.get(symbol_name).copied()
    }

    /// Identifies MSVC inline `switch` jump tables placed at the tail of a code section:
    /// static (`storage == 3`) non-function (`kind == 0`) `$LN*` symbols whose bytes are a
    /// contiguous array of 4-byte `IMAGE_REL_AMD64_ADDR32NB` (`kind == 3`) relocations to
    /// labels inside the same section.
    ///
    /// Returns `sym_index -> (table_section_offset, target_section_offsets)`.
    pub fn section_jump_tables(&self, section: usize) -> HashMap<usize, (u32, Vec<u32>)> {
        if section >= self.sections.len() {
            return HashMap::new();
        }
        self.index().jump_tables_for(self, section).tables.clone()
    }

    /// A function's bytes using `all_functions()` boundaries (and stopping before any
    /// trailing inline `switch` jump table), stripping trailing x64 alignment padding.
    pub fn code_of_any(&self, symbol: usize, section: usize) -> Vec<u8> {
        let value = self.symbols[symbol]
            .as_ref()
            .expect("a function slot")
            .value;
        let data = &self.sections[section].data;
        let index = self.index();
        let mut end = data.len() as u32;
        if let Some(candidate) = index::next_after(&index.all_fn_starts_by_section[section], value)
        {
            end = end.min(candidate);
        }
        let jtabs = index.jump_tables_for(self, section);
        if let Some(jtab_off) = index::next_after(&jtabs.sorted_offsets, value) {
            end = end.min(jtab_off);
        }
        let raw = data.get(value as usize..end as usize).unwrap_or(&[]);
        trim_x64_padding(raw).to_vec()
    }

    /// A function's bytes without the padding that follows it.
    pub fn code_of(&self, symbol: usize, section: usize) -> Vec<u8> {
        let value = self.symbols[symbol]
            .as_ref()
            .expect("a function slot")
            .value;
        let data = &self.sections[section].data;
        let index = self.index();
        let mut end = data.len() as u32;
        if let Some(candidate) = index::next_after(&index.fn_starts_by_section[section], value) {
            end = end.min(candidate);
        }
        let mut raw = data.get(value as usize..end as usize).unwrap_or(&[]);
        while let Some((&0xcc, rest)) = raw.split_last() {
            raw = rest;
        }
        raw.to_vec()
    }
}

fn u16_at(data: &[u8], at: usize) -> Result<u16, Error> {
    data.get(at..at + 2)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or(Error::BadObject("the headers end before the sections"))
}

fn i16_at(data: &[u8], at: usize) -> Result<i16, Error> {
    u16_at(data, at).map(|value| value as i16)
}

fn u32_at(data: &[u8], at: usize) -> Result<u32, Error> {
    data.get(at..at + 4)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or(Error::BadObject("the headers end before the sections"))
}
