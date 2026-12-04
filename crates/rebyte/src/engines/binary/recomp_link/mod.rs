//! Recompiled function and reachable object sections linked near the orig image.
//!
//! Sections land at [`SCRATCH`], within rel32 reach of orig; names with no orig address get
//! stand-ins at [`FAKE`], and any use of one counts as a difference.

use std::collections::{HashMap, VecDeque};

use crate::engines::binary::object_file::{CODE, ObjectFile, address_of_name, rel32_trailing};
use crate::engines::binary::orig_image::OrigImage;

#[cfg(test)]
mod tests;

/// Our object's sections, within rel32 reach of the image.
pub const SCRATCH: u64 = 0x1_5000_0000;
/// Size in bytes of the [`SCRATCH`] mapping window (1 MiB).
pub const SCRATCH_SIZE: u64 = 0x10_0000;
/// Stand-ins for externals with no game address.
pub const FAKE: u64 = 0x1_5800_0000;
/// Size in bytes of the [`FAKE`] stand-in window (1 MiB).
pub const FAKE_SIZE: u64 = 0x10_0000;

/// One game vftable: its address and slot targets.
#[derive(Debug, Clone)]
pub struct Vftable {
    pub address: u64,
    pub slots: HashMap<u32, u64>,
}

/// Read-only lookup of game vftables by class name, injected by callers so
/// `engines::binary::recomp_link` never opens `ghidra.db` directly.
pub trait VftableLookup {
    /// Returns all game vftables recorded for `class`, or an error if loading fails.
    fn vftables_for_class(&self, class: &str) -> Result<Vec<Vftable>, crate::Error>;
}

/// Empty [`VftableLookup`] for unit tests and contexts without a Ghidra database.
pub struct NoVftables;

impl VftableLookup for NoVftables {
    fn vftables_for_class(&self, _class: &str) -> Result<Vec<Vftable>, crate::Error> {
        Ok(Vec::new())
    }
}

/// Recompiled linked function: where it starts and what to map.
#[derive(Debug, Clone)]
pub struct LinkedRecomp {
    pub entry: u64,
    pub blobs: Vec<(u64, Vec<u8>)>,
    /// The address ranges holding recomp code, for coverage of the recomp side.
    pub code: Vec<(u64, u64)>,
    /// Placed base address of each linked COFF section index (for CodeView call-site mapping).
    pub section_bases: HashMap<usize, u64>,
    pub notes: Vec<String>,
}

struct RecompLinker<'a> {
    obj: &'a ObjectFile,
    orig: &'a OrigImage,
    given: &'a HashMap<String, u64>,
    references: &'a [u64],
    vftable_lookup: &'a dyn VftableLookup,
    undecorated: &'a HashMap<String, String>,
    base: HashMap<usize, u64>,
    placed_order: Vec<usize>,
    queue: VecDeque<usize>,
    cursor: u64,
    fake: HashMap<String, u64>,
    vftables: HashMap<String, Vec<Vftable>>,
    notes: Vec<String>,
}

/// Places the target function and everything it reaches, relocating as it goes.
pub fn link(
    obj: &ObjectFile,
    orig: &OrigImage,
    target: (usize, usize),
    symbols: &HashMap<String, u64>,
    references: &[u64],
    vftables: &dyn VftableLookup,
    undecorated: &HashMap<String, String>,
) -> Result<LinkedRecomp, crate::Error> {
    let mut linker = RecompLinker {
        obj,
        orig,
        given: symbols,
        references,
        vftable_lookup: vftables,
        undecorated,
        base: HashMap::new(),
        placed_order: Vec::new(),
        queue: VecDeque::new(),
        cursor: SCRATCH,
        fake: HashMap::new(),
        vftables: HashMap::new(),
        notes: Vec::new(),
    };
    let entry = linker.place(target.1)?
        + u64::from(
            obj.symbols[target.0]
                .as_ref()
                .expect("a function slot")
                .value,
        );
    let mut blobs = Vec::new();
    while let Some(index) = linker.queue.pop_front() {
        let at = linker.base[&index];
        let blob = linker.relocated(index)?;
        blobs.push((at, blob));
    }
    let code: Vec<(u64, u64)> = linker
        .placed_order
        .iter()
        .copied()
        .filter(|&index| obj.sections[index].flags & CODE != 0)
        .map(|index| {
            let at = linker.base[&index];
            (at, at + obj.sections[index].data.len() as u64)
        })
        .collect();
    Ok(LinkedRecomp {
        entry,
        blobs,
        code,
        section_bases: linker.base,
        notes: linker.notes,
    })
}

impl RecompLinker<'_> {
    fn place(&mut self, index: usize) -> Result<u64, crate::Error> {
        if let Some(&existing) = self.base.get(&index) {
            return Ok(existing);
        }
        let len = self.obj.sections[index].data.len() as u64;
        let aligned = len
            .checked_add(31)
            .ok_or_else(|| crate::Error::Placement("SCRATCH section size overflow".to_string()))?
            & !15;
        let end = self
            .cursor
            .checked_add(aligned)
            .ok_or_else(|| crate::Error::Placement("SCRATCH address overflow".to_string()))?;
        if end > SCRATCH + SCRATCH_SIZE {
            return Err(crate::Error::Placement(format!(
                "linked sections exceed SCRATCH window ({SCRATCH_SIZE:#x} bytes): section {index} needs {aligned:#x} bytes at {:#x}",
                self.cursor
            )));
        }
        let at = self.cursor;
        self.base.insert(index, at);
        self.placed_order.push(index);
        self.queue.push_back(index);
        self.cursor = end;
        Ok(at)
    }

    fn address_of(&mut self, symbol: usize) -> Result<u64, crate::Error> {
        let obj = self.obj;
        let target = obj.symbols[symbol].as_ref().expect("a symbol slot");
        if let Some(&given) = self.given.get(&target.name) {
            return Ok(given);
        }
        if target.name == "__ImageBase" {
            return Ok(self.orig.image_base());
        }
        if let Some(address) = address_of_name(&target.name) {
            return Ok(address);
        }
        if target.name.starts_with("??_7") {
            return self.vftable(&target.name, target.section, target.value);
        }
        if target.section > 0 {
            let section = (target.section - 1) as usize;
            let plain = (!target.name.starts_with("??_C@")
                && !target.name.starts_with("__real@")
                && !target.name.starts_with("__xmm@"))
                || !obj.sections[section].relocs.is_empty();
            if !plain {
                let blob = obj.sections[section]
                    .data
                    .get(target.value as usize..)
                    .unwrap_or(&[]);
                for &candidate in self.references {
                    if self.orig.bytes_eq(candidate, blob) {
                        return Ok(candidate);
                    }
                }
                if target.name.starts_with("??_C@")
                    && let Some(found) = self.orig.find_readonly(blob)
                {
                    return Ok(found);
                }
            }
            let at = self.place(section)?;
            return Ok(at + u64::from(target.value));
        }
        if let Some(&stand_in) = self.fake.get(&target.name) {
            return Ok(stand_in);
        }
        let offset = 0x100u64
            .checked_mul(self.fake.len() as u64)
            .ok_or_else(|| crate::Error::Placement("FAKE address overflow".to_string()))?;
        let stand_in = FAKE
            .checked_add(offset)
            .ok_or_else(|| crate::Error::Placement("FAKE address overflow".to_string()))?;
        let end = stand_in
            .checked_add(0x100)
            .ok_or_else(|| crate::Error::Placement("FAKE address overflow".to_string()))?;
        if end > FAKE + FAKE_SIZE {
            return Err(crate::Error::Placement(format!(
                "stand-in symbols exceed FAKE window ({FAKE_SIZE:#x} bytes) while placing {}",
                target.name
            )));
        }
        self.notes.push(format!(
            "{} has no game address: it stands at {stand_in:#x} and any use of it will differ",
            target.name
        ));
        self.fake.insert(target.name.clone(), stand_in);
        Ok(stand_in)
    }

    fn vftable(&mut self, name: &str, section: i16, value: u32) -> Result<u64, crate::Error> {
        let declaration = self.undecorated.get(name).map(String::as_str).unwrap_or("");
        // The class name runs back from `::`vftable'` over word, scope, template and list characters.
        let class = declaration
            .find("::`vftable'")
            .map(|at| {
                declaration[..at]
                    .chars()
                    .rev()
                    .take_while(|char| {
                        char.is_ascii_alphanumeric()
                            || matches!(char, '_' | ':' | '<' | '>' | ',' | ' ')
                    })
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect::<String>()
            })
            .unwrap_or_default();
        let class = class.replace("const ", "").trim().to_string();
        let tables: &[Vftable] = if class.is_empty() {
            &[]
        } else {
            if !self.vftables.contains_key(&class) {
                let loaded = self.vftable_lookup.vftables_for_class(&class)?;
                self.vftables.insert(class.clone(), loaded);
            }
            self.vftables.get(&class).map(Vec::as_slice).unwrap_or(&[])
        };
        if tables.len() == 1 {
            return Ok(tables[0].address);
        }
        if tables.len() > 1 && section > 0 {
            let own: HashMap<u32, u64> = self.obj.sections[(section - 1) as usize]
                .relocs
                .iter()
                .filter_map(|reloc| {
                    let symbol = &self.obj.symbols[reloc.symbol as usize];
                    let address = address_of_name(symbol.as_ref()?.name.as_str())?;
                    if reloc.offset < value {
                        return None;
                    }
                    Some(((reloc.offset - value) / 8, address))
                })
                .collect();
            let mut scored: Vec<(usize, usize)> = tables
                .iter()
                .enumerate()
                .map(|(n, table)| {
                    let score = own
                        .iter()
                        .filter(|(slot, address)| table.slots.get(slot) == Some(address))
                        .count();
                    (score, n)
                })
                .collect();
            scored.sort_by(|a, b| b.cmp(a));
            if scored[0].0 > 0 && (scored.len() == 1 || scored[0].0 > scored[1].0) {
                return Ok(tables[scored[0].1].address);
            }
        }
        Err(crate::Error::Placement(format!(
            "cannot place {name} ({declaration}): {} candidate vftables; pass a symbol override",
            tables.len()
        )))
    }

    fn relocated(&mut self, index: usize) -> Result<Vec<u8>, crate::Error> {
        let obj = self.obj;
        let section = &obj.sections[index];
        let mut data = section.data.clone();
        let base = self.base[&index];
        for &reloc in &section.relocs {
            let target = self.address_of(reloc.symbol as usize)?;
            if let Some(trailing) = rel32_trailing(reloc.kind) {
                let at = reloc.offset as usize;
                let addend =
                    i32::from_le_bytes(data[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
                let value =
                    target as i64 + addend - (base + at as u64 + 4 + trailing as u64) as i64;
                if !(-(1 << 31)..(1 << 31)).contains(&value) {
                    return Err(crate::Error::Placement(format!(
                        "relocation out of reach to {target:#x}"
                    )));
                }
                data[at..at + 4].copy_from_slice(&(value as i32).to_le_bytes());
            } else if reloc.kind == 1 {
                let at = reloc.offset as usize;
                let addend = i64::from_le_bytes(data[at..at + 8].try_into().unwrap_or([0; 8]));
                let value = target.wrapping_add(addend as u64);
                data[at..at + 8].copy_from_slice(&value.to_le_bytes());
            } else if reloc.kind == 3 {
                let at = reloc.offset as usize;
                let addend =
                    i32::from_le_bytes(data[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
                let value = target.wrapping_sub(self.orig.image_base()) as i64 + addend;
                data[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
            } else if reloc.kind == 2 {
                let at = reloc.offset as usize;
                let addend =
                    i32::from_le_bytes(data[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
                let value = target.wrapping_add(addend as u64);
                data[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
            } else {
                return Err(crate::Error::Placement(format!(
                    "relocation type {} not handled",
                    reloc.kind
                )));
            }
        }
        Ok(data)
    }
}
