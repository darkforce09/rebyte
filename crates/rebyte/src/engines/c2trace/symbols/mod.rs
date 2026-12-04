//! `c2.dll` image and symbols: PE records, the public `c2.pdb`, and name to address resolution.

pub mod fetch;
pub mod pdb_index;
pub mod pe;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::Path;

use crate::engines::binary::disasm::{PdataEntry, pdata_entries};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::c2trace::hooks::FunctionCode;

/// What a public symbol names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymbolKind {
    /// A function.
    Function,
    /// Code that is not a function start (a label or cold block).
    Code,
    /// Data.
    Data,
}

impl SymbolKind {
    /// Short stable name (`func`, `code`, `data`).
    pub fn as_str(self) -> &'static str {
        match self {
            SymbolKind::Function => "func",
            SymbolKind::Code => "code",
            SymbolKind::Data => "data",
        }
    }

    /// Parses [`SymbolKind::as_str`] output.
    pub fn parse(text: &str) -> Option<SymbolKind> {
        match text {
            "func" => Some(SymbolKind::Function),
            "code" => Some(SymbolKind::Code),
            "data" => Some(SymbolKind::Data),
            _ => None,
        }
    }
}

/// One public symbol of `c2.dll`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// RVA in `c2.dll`.
    pub rva: u32,
    /// Size from the section contribution starting at the symbol (0 when none starts there).
    pub size: u32,
    /// Function, code or data.
    pub kind: SymbolKind,
    /// Object module that contributed the symbol (file name only).
    pub module: String,
    /// Decorated name.
    pub mangled: String,
}

/// `Scope::Name` of a plainly decorated MSVC name (`?Name@Scope@@…`), or `None` for special names
/// (constructors, operators, templates) and undecorated names.
pub fn qualified_name(mangled: &str) -> Option<String> {
    let body = mangled.strip_prefix('?')?;
    if body.starts_with('?') || body.starts_with('$') {
        return None;
    }
    let (path, _) = body.split_once("@@")?;
    let mut parts: Vec<&str> = path.split('@').collect();
    if parts
        .iter()
        .any(|part| part.is_empty() || part.starts_with('?'))
    {
        return None;
    }
    parts.reverse();
    Some(parts.join("::"))
}

/// Symbols with lookups by RVA, decorated name and plain qualified name.
#[derive(Debug, Clone, Default)]
pub struct SymbolIndex {
    symbols: Vec<Symbol>,
    by_rva: HashMap<u32, usize>,
    by_mangled: HashMap<String, usize>,
}

impl SymbolIndex {
    /// Builds the lookups over `symbols` (sorted by RVA).
    pub fn new(mut symbols: Vec<Symbol>) -> SymbolIndex {
        symbols.sort_by(|a, b| a.rva.cmp(&b.rva).then_with(|| a.mangled.cmp(&b.mangled)));
        let mut by_rva = HashMap::new();
        let mut by_mangled = HashMap::new();
        for (index, symbol) in symbols.iter().enumerate() {
            by_rva.entry(symbol.rva).or_insert(index);
            by_mangled.entry(symbol.mangled.clone()).or_insert(index);
        }
        SymbolIndex {
            symbols,
            by_rva,
            by_mangled,
        }
    }

    /// All symbols, by RVA.
    pub fn symbols(&self) -> &[Symbol] {
        &self.symbols
    }

    /// Whether the index holds no symbols.
    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }

    /// The first symbol starting exactly at `rva`.
    pub fn at(&self, rva: u32) -> Option<&Symbol> {
        self.by_rva.get(&rva).map(|&index| &self.symbols[index])
    }

    /// The nearest symbol at or below `rva`.
    pub fn containing(&self, rva: u32) -> Option<&Symbol> {
        let index = self.symbols.partition_point(|symbol| symbol.rva <= rva);
        index.checked_sub(1).map(|i| &self.symbols[i])
    }

    /// Resolves a hex RVA (`2a158`, `0x2a158` or a full `0x18002a158` address), an exact decorated
    /// name, an exact `Scope::Name`, or a unique substring of a decorated function name.
    pub fn resolve(&self, name: &str, image_base: u64) -> Result<(u32, Option<&Symbol>), String> {
        let trimmed = name.trim();
        let hex = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
            .unwrap_or(trimmed);
        if !hex.is_empty()
            && hex.chars().all(|c| c.is_ascii_hexdigit())
            && let Ok(value) = u64::from_str_radix(hex, 16)
        {
            let rva = if value >= image_base {
                value - image_base
            } else {
                value
            };
            let rva = u32::try_from(rva).map_err(|_| format!("`{name}` is outside c2.dll"))?;
            return Ok((rva, self.at(rva)));
        }
        if let Some(&index) = self.by_mangled.get(trimmed) {
            let symbol = &self.symbols[index];
            return Ok((symbol.rva, Some(symbol)));
        }
        let functions = || {
            self.symbols
                .iter()
                .filter(|symbol| symbol.kind == SymbolKind::Function)
        };
        let exact: Vec<&Symbol> = functions()
            .filter(|symbol| {
                qualified_name(&symbol.mangled).is_some_and(|q| {
                    q == trimmed
                        || (!trimmed.contains("::") && q.rsplit("::").next() == Some(trimmed))
                })
            })
            .collect();
        let hits = if exact.is_empty() {
            functions()
                .filter(|symbol| symbol.mangled.contains(trimmed))
                .collect()
        } else {
            exact
        };
        match hits.as_slice() {
            [] => Err(format!("symbol not found: `{name}`")),
            [only] => Ok((only.rva, Some(only))),
            many => {
                let sample: Vec<String> = many
                    .iter()
                    .take(5)
                    .map(|symbol| format!("{:x}:{}", symbol.rva, symbol.mangled))
                    .collect();
                Err(format!(
                    "`{name}` is ambiguous ({} matches: {})",
                    many.len(),
                    sample.join(", ")
                ))
            }
        }
    }
}

/// The real `c2.dll` image with its function table and symbols.
#[derive(Debug, Clone)]
pub struct C2Image {
    image: OrigImage,
    pdata: Vec<PdataEntry>,
    /// Public symbols from `c2.pdb`.
    pub symbols: SymbolIndex,
}

impl C2Image {
    /// Loads `c2_real.dll` from `path` and attaches `symbols`.
    pub fn load(path: &Path, symbols: SymbolIndex) -> Result<C2Image, crate::Error> {
        let data = std::fs::read(path).map_err(|source| crate::Error::Read {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_bytes(data, symbols)
    }

    /// Wraps image bytes and `symbols`.
    pub fn from_bytes(data: Vec<u8>, symbols: SymbolIndex) -> Result<C2Image, crate::Error> {
        let image = OrigImage::from_bytes(data)?;
        let pdata = pdata_entries(&image).as_ref().clone();
        Ok(C2Image {
            image,
            pdata,
            symbols,
        })
    }

    /// Preferred image base.
    pub fn image_base(&self) -> u64 {
        self.image.image_base()
    }

    /// `len` bytes at `rva` (zero-filled past the raw data).
    pub fn bytes(&self, rva: u32, len: usize) -> Vec<u8> {
        self.image.read(self.image_base() + u64::from(rva), len)
    }

    /// `(start, end, label)` of the function holding `rva`: its `.pdata` range, else the nearest
    /// symbol with a known size, else a 64-byte window.
    pub fn containing_function(&self, rva: u32) -> (u32, u32, String) {
        let va = self.image_base() + u64::from(rva);
        let index = self.pdata.partition_point(|entry| entry.begin_va <= va);
        if let Some(entry) = index.checked_sub(1).map(|i| self.pdata[i])
            && va < entry.end_va
        {
            let start = (entry.begin_va - self.image_base()) as u32;
            let end = (entry.end_va - self.image_base()) as u32;
            return (start, end, self.label(start));
        }
        if let Some(symbol) = self.symbols.containing(rva)
            && symbol.size > 0
            && rva < symbol.rva + symbol.size
        {
            return (symbol.rva, symbol.rva + symbol.size, symbol.mangled.clone());
        }
        (rva, rva + 64, format!("{rva:x}"))
    }

    /// Decorated name of the symbol at `rva`, or the RVA in hex.
    pub fn label(&self, rva: u32) -> String {
        self.symbols
            .at(rva)
            .map_or_else(|| format!("{rva:x}"), |symbol| symbol.mangled.clone())
    }

    /// Code of the function holding `rva`, for hook planning.
    pub fn function_code(&self, rva: u32) -> (Vec<u8>, u32, String) {
        let (start, end, label) = self.containing_function(rva);
        (self.bytes(start, (end - start) as usize), start, label)
    }

    /// Plans the displaced bytes of a hook at `rva`.
    pub fn plan_steal(
        &self,
        rva: u32,
    ) -> Result<crate::engines::c2trace::hooks::StealPlan, String> {
        let (bytes, start, _) = self.function_code(rva);
        crate::engines::c2trace::hooks::plan_steal(
            FunctionCode {
                image_base: self.image_base(),
                start_rva: start,
                bytes: &bytes,
            },
            rva,
        )
    }
}
