//! In-memory class and function-row types (`UnitFile`, `UnitFunction`) and DB conversion.

use std::path::{Path, PathBuf};

use rebyte_storage::{FunctionRow, FunctionState, UnitDoc};

use crate::workspace;

/// Filename stem prefix for unowned free-function units (`free_<address>`).
pub const FREE: &str = "free_";

/// One function entry inside a unit file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitFunction {
    pub address: u64,
    pub bytes: u64,
    pub state: FunctionState,
    pub source: String,
    pub symbol: String,
    pub flags: String,
    pub waiver: Vec<u64>,
}

impl Default for UnitFunction {
    fn default() -> Self {
        Self {
            address: 0,
            bytes: 0,
            state: FunctionState::Open,
            source: String::new(),
            symbol: String::new(),
            flags: String::new(),
            waiver: Vec::new(),
        }
    }
}

impl UnitFunction {
    /// Constructs a new function entry with empty source, symbol, flags, and waiver.
    pub fn new(address: u64, bytes: u64, state: FunctionState) -> Self {
        Self {
            address,
            bytes,
            state,
            ..Self::default()
        }
    }

    /// Converts this entry into a typed storage [`FunctionRow`], sorting and deduplicating waivers.
    pub fn to_storage_row(&self) -> FunctionRow {
        let mut waiver = self.waiver.clone();
        waiver.sort_unstable();
        waiver.dedup();
        FunctionRow {
            address: self.address,
            bytes: self.bytes,
            state: self.state,
            source: self.source.clone(),
            symbol: self.symbol.clone(),
            flags: self.flags.clone(),
            waiver,
            updated_at: 0,
        }
    }

    /// Converts a typed storage [`FunctionRow`] into a [`UnitFunction`].
    pub fn from_storage_row(row: FunctionRow) -> Self {
        Self {
            address: row.address,
            bytes: row.bytes,
            state: row.state,
            source: row.source,
            symbol: row.symbol,
            flags: row.flags,
            waiver: row.waiver,
        }
    }
}

/// One unit: a class of the game, or a group of neighbouring free functions. `stem` names its
/// source files, `name` is the class name.
#[derive(Debug, Clone, Default)]
pub struct UnitFile {
    pub area: String,
    pub stem: String,
    pub name: String,
    pub rows: Vec<UnitFunction>,
}

impl UnitFile {
    /// Returns `true` if this unit holds unowned functions (`free_<address>`).
    pub fn free(&self) -> bool {
        self.stem.starts_with(FREE)
    }

    /// Sorts `rows` in ascending order by function virtual address.
    pub fn sort_rows(&mut self) {
        self.rows.sort_by_key(|r| r.address);
    }

    /// Finds an immutable function entry by address via binary search over address-sorted rows.
    pub fn row(&self, address: u64) -> Option<&UnitFunction> {
        self.rows
            .binary_search_by_key(&address, |r| r.address)
            .ok()
            .map(|i| &self.rows[i])
    }

    /// Finds a mutable function entry by address via binary search over address-sorted rows.
    pub fn row_mut(&mut self, address: u64) -> Option<&mut UnitFunction> {
        self.rows
            .binary_search_by_key(&address, |r| r.address)
            .ok()
            .map(|i| &mut self.rows[i])
    }

    /// Converts this unit into a sorted storage [`UnitDoc`].
    pub fn to_unit_doc(&self) -> UnitDoc {
        let mut rows: Vec<FunctionRow> =
            self.rows.iter().map(UnitFunction::to_storage_row).collect();
        rows.sort_by_key(|r| r.address);
        UnitDoc {
            area: self.area.clone(),
            stem: self.stem.clone(),
            class_name: self.name.clone(),
            rows,
        }
    }

    /// Returns the `.cpp` source path for this unit rooted at `root`.
    pub fn source_path(&self, root: &Path) -> PathBuf {
        workspace::engine_src_dir(root)
            .join(&self.area)
            .join(format!("{}.cpp", self.stem))
    }

    /// Returns the `.h` header path for this unit rooted at `root`.
    pub fn header_path(&self, root: &Path) -> PathBuf {
        workspace::engine_include_dir(root)
            .join(&self.area)
            .join(format!("{}.h", self.stem))
    }
}

/// Converts a storage [`UnitDoc`] into an address-sorted [`UnitFile`].
pub fn from_unit_doc(doc: UnitDoc) -> UnitFile {
    let mut rows: Vec<UnitFunction> = doc
        .rows
        .into_iter()
        .map(UnitFunction::from_storage_row)
        .collect();
    rows.sort_by_key(|r| r.address);
    UnitFile {
        area: doc.area,
        stem: doc.stem,
        name: doc.class_name,
        rows,
    }
}
