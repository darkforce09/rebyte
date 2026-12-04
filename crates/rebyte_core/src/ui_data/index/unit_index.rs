//! Independently versioned in-memory unit and function index (`UnitIndex`) built from
//! `rebyte_storage::UiUnitIndex` with `O(1)` area, header, and address lookups.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::Path;

use rebyte_storage::{ClaimRecord, UiFunctionRow, UiUnitIndex, UiUnitMeta};

use crate::{FunctionState, units};

/// One function row stored compactly in sweep order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexedRow {
    pub address: u64,
    pub bytes: u32,
    pub state: FunctionState,
    pub skipped: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileMeta {
    area: String,
    stem: String,
    name: String,
    area_id: u32,
    has_header: bool,
    /// Slice of [`UnitIndex::rows`] in sorted address order.
    range: Range<usize>,
    total: i64,
    done: i64,
    review: i64,
}

/// Immutable projection of all units and functions in sweep order, independent of call history.
#[derive(Clone, Debug, Default)]
pub struct UnitIndex {
    /// Files ordered by `(area, stem)`.
    files: Vec<FileMeta>,
    /// Every function row in sweep order (file order, then address order within each file).
    rows: Vec<IndexedRow>,
    /// Per-area aggregates in sorted area order.
    areas: Vec<AreaOverview>,
    /// Slice of `files` belonging to each area for `O(1)` area lookup.
    area_file_ranges: HashMap<String, Range<usize>>,
    /// Maps `address -> (file_idx, row_idx)` for `O(1)` address, state, and area lookups.
    addr_to_loc: HashMap<u64, (u32, u32)>,
    /// Branch-scoped contributor claims loaded from `rebyte.db`.
    claims: Vec<ClaimRecord>,
}

impl UnitIndex {
    /// Builds a [`UnitIndex`] from a single-pass `rebyte_storage::UiUnitIndex` projection and
    /// scans existing `.h` headers once per distinct area under `include_root`.
    pub fn from_storage(ui: &UiUnitIndex, include_root: &Path) -> Self {
        Self::from_storage_with_claims(ui, include_root, Vec::new())
    }

    /// Builds a [`UnitIndex`] from `ui`, scanning `.h` headers under `include_root`, and stores
    /// the worktree's `claims` rows from `rebyte.db`.
    pub fn from_storage_with_claims(
        ui: &UiUnitIndex,
        include_root: &Path,
        claims: Vec<ClaimRecord>,
    ) -> Self {
        if ui.units.is_empty() {
            return Self {
                claims,
                ..Self::default()
            };
        }
        let units_sorted = ui.units.windows(2).all(|w| {
            (w[0].area.as_str(), w[0].stem.as_str()) <= (w[1].area.as_str(), w[1].stem.as_str())
        });
        let rows_sorted = ui
            .rows
            .windows(2)
            .all(|w| (w[0].unit_idx, w[0].address) <= (w[1].unit_idx, w[1].address));
        if !units_sorted || !rows_sorted {
            let normalized = normalize_ui_index(ui);
            return Self::from_sorted_storage(&normalized, include_root, claims);
        }
        Self::from_sorted_storage(ui, include_root, claims)
    }

    fn from_sorted_storage(
        ui: &UiUnitIndex,
        include_root: &Path,
        claims: Vec<ClaimRecord>,
    ) -> Self {
        let mut files: Vec<FileMeta> = Vec::with_capacity(ui.units.len());
        let mut rows: Vec<IndexedRow> = Vec::with_capacity(ui.rows.len());
        let mut areas: Vec<AreaOverview> = Vec::new();
        let mut area_file_ranges: HashMap<String, Range<usize>> = HashMap::new();
        let mut addr_to_loc: HashMap<u64, (u32, u32)> = HashMap::with_capacity(ui.rows.len());

        let mut current_area: Option<(String, usize, u32)> = None;
        let mut current_headers: HashSet<String> = HashSet::new();
        let mut row_cursor = 0usize;

        for (unit_idx, unit) in ui.units.iter().enumerate() {
            let area_id = match &current_area {
                Some((area_name, _, id)) if area_name == &unit.area => *id,
                _ => {
                    if let Some((prev_area, start_file, _)) = current_area.take() {
                        area_file_ranges.insert(prev_area, start_file..files.len());
                    }
                    let id = areas.len() as u32;
                    areas.push(AreaOverview {
                        area: unit.area.clone(),
                        total: 0,
                        done: 0,
                        review: 0,
                    });
                    current_headers = scan_area_headers(include_root, &unit.area);
                    current_area = Some((unit.area.clone(), files.len(), id));
                    id
                }
            };

            while row_cursor < ui.rows.len() && ui.rows[row_cursor].unit_idx < unit_idx {
                row_cursor += 1;
            }
            let file_idx = files.len() as u32;
            let row_start = rows.len();
            let mut done = 0i64;
            let mut review = 0i64;

            while row_cursor < ui.rows.len() && ui.rows[row_cursor].unit_idx == unit_idx {
                let src = &ui.rows[row_cursor];
                if src.state.is_done() {
                    done += 1;
                } else if src.state == FunctionState::Review {
                    review += 1;
                }
                let row_idx = rows.len() as u32;
                rows.push(IndexedRow {
                    address: src.address,
                    bytes: src.bytes.min(u64::from(u32::MAX)) as u32,
                    state: src.state,
                    skipped: src.skipped,
                });
                addr_to_loc
                    .entry(src.address)
                    .or_insert((file_idx, row_idx));
                row_cursor += 1;
            }

            let row_end = rows.len();
            let total = (row_end - row_start) as i64;
            let area_entry = &mut areas[area_id as usize];
            area_entry.total += total;
            area_entry.done += done;
            area_entry.review += review;

            files.push(FileMeta {
                area: unit.area.clone(),
                stem: unit.stem.clone(),
                name: unit.class_name.clone(),
                area_id,
                has_header: current_headers.contains(&unit.stem),
                range: row_start..row_end,
                total,
                done,
                review,
            });
        }

        if let Some((prev_area, start_file, _)) = current_area {
            area_file_ranges.insert(prev_area, start_file..files.len());
        }

        Self {
            files,
            rows,
            areas,
            area_file_ranges,
            addr_to_loc,
            claims,
        }
    }

    /// Borrows branch-scoped contributor claims loaded alongside this index.
    pub fn claims(&self) -> &[ClaimRecord] {
        &self.claims
    }

    fn find_file(&self, area: &str, stem: &str) -> Option<&FileMeta> {
        let range = self.area_file_ranges.get(area)?;
        let slice = &self.files[range.clone()];
        let idx = slice
            .binary_search_by(|file| file.stem.as_str().cmp(stem))
            .ok()?;
        Some(&slice[idx])
    }

    /// Returns the internal area index for `addr` in `O(1)`.
    pub(super) fn area_id_of(&self, addr: u64) -> Option<u32> {
        let &(file_idx, _) = self.addr_to_loc.get(&addr)?;
        Some(self.files[file_idx as usize].area_id)
    }

    /// Returns `(area, stem, state)` for `addr` in `O(1)`.
    pub(super) fn loc_of(&self, addr: u64) -> Option<(&str, &str, FunctionState)> {
        let &(file_idx, row_idx) = self.addr_to_loc.get(&addr)?;
        let file = &self.files[file_idx as usize];
        Some((
            file.area.as_str(),
            file.stem.as_str(),
            self.rows[row_idx as usize].state,
        ))
    }

    /// Counts unit files added, removed, or modified compared to `prev` in a sorted merge pass.
    pub(crate) fn diff_file_count(&self, prev: &UnitIndex) -> usize {
        let mut changed = 0usize;
        let mut i = 0usize;
        let mut j = 0usize;
        while i < self.files.len() && j < prev.files.len() {
            let a = &self.files[i];
            let b = &prev.files[j];
            match (a.area.as_str(), a.stem.as_str()).cmp(&(b.area.as_str(), b.stem.as_str())) {
                Ordering::Less => {
                    changed += 1;
                    i += 1;
                }
                Ordering::Greater => {
                    changed += 1;
                    j += 1;
                }
                Ordering::Equal => {
                    if a.name != b.name
                        || a.has_header != b.has_header
                        || self.rows[a.range.clone()] != prev.rows[b.range.clone()]
                    {
                        changed += 1;
                    }
                    i += 1;
                    j += 1;
                }
            }
        }
        changed + (self.files.len() - i) + (prev.files.len() - j)
    }

    /// Every recipe row in sweep order (area, file, address order), borrowed.
    pub fn unit_rows(&self) -> impl Iterator<Item = UnitRowRef<'_>> + '_ {
        let rows = &self.rows;
        self.files.iter().flat_map(move |file| {
            rows[file.range.clone()].iter().map(move |row| UnitRowRef {
                area: &file.area,
                stem: &file.stem,
                name: &file.name,
                address: row.address,
                bytes: row.bytes,
                state: row.state,
                skipped: row.skipped,
                has_header: file.has_header,
            })
        })
    }

    /// Returns the number of indexed unit files.
    pub fn unit_file_count(&self) -> i64 {
        self.files.len() as i64
    }

    /// Returns a cloned list of per-area progress totals in sweep order.
    pub fn areas_overview(&self) -> Vec<AreaOverview> {
        self.areas.clone()
    }

    /// Borrows per-area progress totals in sweep order.
    pub fn areas(&self) -> &[AreaOverview] {
        &self.areas
    }

    /// Returns class progress summaries for all unit files in `area` (`O(files in area)`).
    pub fn classes_in_area(&self, area: &str) -> Vec<ClassInfo> {
        let Some(range) = self.area_file_ranges.get(area) else {
            return Vec::new();
        };
        self.files[range.clone()]
            .iter()
            .map(|file| ClassInfo {
                stem: file.stem.clone(),
                name: file.name.clone(),
                total: file.total,
                done: file.done,
                review: file.review,
            })
            .collect()
    }

    /// Returns address-sorted function summaries belonging to `(area, stem)` (`O(log F + rows)`).
    pub fn functions_in_class(&self, area: &str, stem: &str) -> Vec<FunctionInfo> {
        let Some(file) = self.find_file(area, stem) else {
            return Vec::new();
        };
        self.rows[file.range.clone()]
            .iter()
            .map(|row| FunctionInfo {
                address: row.address,
                bytes: row.bytes,
                state: row.state,
            })
            .collect()
    }

    /// Returns the recipe state of one function in `(area, stem)` in `O(1)`, or `None`.
    pub fn state_of(&self, area: &str, stem: &str, addr: u64) -> Option<FunctionState> {
        let &(file_idx, row_idx) = self.addr_to_loc.get(&addr)?;
        let file = &self.files[file_idx as usize];
        if file.area == area && file.stem == stem {
            Some(self.rows[row_idx as usize].state)
        } else {
            None
        }
    }

    /// Resolves `(area, stem)` for `addr` in `O(1)`.
    pub fn find_address(&self, addr: u64) -> Option<(&str, &str)> {
        let &(file_idx, _) = self.addr_to_loc.get(&addr)?;
        let file = &self.files[file_idx as usize];
        Some((file.area.as_str(), file.stem.as_str()))
    }

    /// Resolves the owning area name for `addr` in `O(1)`.
    pub fn area_of(&self, addr: u64) -> Option<&str> {
        let &(file_idx, _) = self.addr_to_loc.get(&addr)?;
        Some(self.files[file_idx as usize].area.as_str())
    }

    /// Returns the display class name for `(area, stem)` in `O(log F)`.
    pub fn class_name_of(&self, area: &str, stem: &str) -> Option<&str> {
        self.find_file(area, stem).map(|file| file.name.as_str())
    }

    /// Counts non-free units in `area` whose `.h` header exists on disk (`O(files in area)`).
    pub fn header_count_in_area(&self, area: &str) -> usize {
        let Some(range) = self.area_file_ranges.get(area) else {
            return 0;
        };
        self.files[range.clone()]
            .iter()
            .filter(|file| file.has_header && !file.stem.starts_with(units::FREE))
            .count()
    }

    /// Completed/review headline functions of `area` inside `[lo, hi)` (excluding skipped and
    /// `Parked` functions), plus band totals `(headlines, total_in_band, open_in_band)`.
    pub fn band_functions(
        &self,
        area: &str,
        lo: i64,
        hi: i64,
        limit: usize,
    ) -> (Vec<FunctionInfo>, i64, i64) {
        let Some(range) = self.area_file_ranges.get(area) else {
            return (Vec::new(), 0, 0);
        };
        let mut headlines = Vec::new();
        let mut total = 0i64;
        let mut open = 0i64;
        for file in &self.files[range.clone()] {
            for row in &self.rows[file.range.clone()] {
                let bytes = i64::from(row.bytes);
                if bytes < lo || bytes >= hi || row.skipped || row.state == FunctionState::Parked {
                    continue;
                }
                total += 1;
                if row.state == FunctionState::Open {
                    open += 1;
                } else if row.state.is_done() || row.state == FunctionState::Review {
                    headlines.push(FunctionInfo {
                        address: row.address,
                        bytes: row.bytes,
                        state: row.state,
                    });
                }
            }
        }
        headlines.sort_by_key(|fun| fun.address);
        headlines.truncate(limit);
        (headlines, total, open)
    }
}

fn scan_area_headers(include_root: &Path, area: &str) -> HashSet<String> {
    let mut stems = HashSet::new();
    let Ok(entries) = std::fs::read_dir(include_root.join(area)) else {
        return stems;
    };
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|ft| ft.is_dir()) {
            continue;
        }
        let name = entry.file_name();
        if let Some(stem) = name.to_str().and_then(|s| s.strip_suffix(".h")) {
            stems.insert(stem.to_string());
        }
    }
    stems
}

fn normalize_ui_index(ui: &UiUnitIndex) -> UiUnitIndex {
    let mut order: Vec<usize> = (0..ui.units.len()).collect();
    order.sort_by(|&a, &b| {
        (ui.units[a].area.as_str(), ui.units[a].stem.as_str())
            .cmp(&(ui.units[b].area.as_str(), ui.units[b].stem.as_str()))
    });
    let mut remap = vec![0usize; ui.units.len()];
    let mut units: Vec<UiUnitMeta> = Vec::with_capacity(ui.units.len());
    for (new_idx, &old_idx) in order.iter().enumerate() {
        remap[old_idx] = new_idx;
        units.push(ui.units[old_idx].clone());
    }
    let mut rows: Vec<UiFunctionRow> = ui
        .rows
        .iter()
        .filter(|row| row.unit_idx < remap.len())
        .map(|row| UiFunctionRow {
            unit_idx: remap[row.unit_idx],
            ..*row
        })
        .collect();
    rows.sort_by_key(|row| (row.unit_idx, row.address));
    UiUnitIndex { units, rows }
}

/// Returns `true` if the lowercase hex encoding of `addr` contains `needle_lower_hex`.
pub fn hex_contains(addr: u64, needle_lower_hex: &str) -> bool {
    let needle = needle_lower_hex.as_bytes();
    if needle.is_empty() {
        return true;
    }
    if needle.len() > 16 {
        return false;
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let (mut buf, mut value, mut pos) = ([0u8; 16], addr, 16usize);
    loop {
        pos -= 1;
        buf[pos] = HEX[(value & 0xf) as usize];
        value >>= 4;
        if value == 0 {
            break;
        }
    }
    let hay = &buf[pos..];
    needle.len() <= hay.len() && hay.windows(needle.len()).any(|window| window == needle)
}

/// One recipe row in sweep order, borrowed from [`UnitIndex`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitRowRef<'a> {
    pub area: &'a str,
    pub stem: &'a str,
    pub name: &'a str,
    pub address: u64,
    pub bytes: u32,
    pub state: FunctionState,
    pub skipped: bool,
    pub has_header: bool,
}

/// Per-area function count totals in the UI tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AreaOverview {
    pub area: String,
    pub total: i64,
    pub done: i64,
    pub review: i64,
}

/// Per-class function count totals in the UI tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassInfo {
    pub stem: String,
    pub name: String,
    pub total: i64,
    pub done: i64,
    pub review: i64,
}

/// Function summary entry displayed inside class and size-band views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FunctionInfo {
    pub address: u64,
    pub bytes: u32,
    pub state: FunctionState,
}
