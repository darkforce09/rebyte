//! Row types and state enum for the `units` and `functions` tables.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Allowed function states matching `functions.state CHECK (...)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FunctionState {
    Open,
    Identical,
    Equivalent,
    Generated,
    Library,
    Review,
    Parked,
}

impl FunctionState {
    /// All seven valid [`FunctionState`] variants in canonical display order.
    pub const ALL: [Self; 7] = [
        Self::Open,
        Self::Identical,
        Self::Equivalent,
        Self::Generated,
        Self::Library,
        Self::Review,
        Self::Parked,
    ];

    /// Returns the canonical lowercase string stored in `functions.state`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Identical => "identical",
            Self::Equivalent => "equivalent",
            Self::Generated => "generated",
            Self::Library => "library",
            Self::Review => "review",
            Self::Parked => "parked",
        }
    }

    /// Parses a stored `functions.state` string into a [`FunctionState`].
    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "open" => Ok(Self::Open),
            "identical" => Ok(Self::Identical),
            "equivalent" => Ok(Self::Equivalent),
            "generated" => Ok(Self::Generated),
            "library" => Ok(Self::Library),
            "review" => Ok(Self::Review),
            "parked" => Ok(Self::Parked),
            other => Err(Error::InvalidArgument(format!(
                "unknown function state `{other}`"
            ))),
        }
    }

    /// Returns `true` when the function is in an accepted terminal state.
    pub fn is_done(self) -> bool {
        matches!(
            self,
            Self::Identical | Self::Equivalent | Self::Generated | Self::Library
        )
    }
}

/// Metadata row from `units`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitRecord {
    pub worktree: String,
    pub area: String,
    pub stem: String,
    pub class_name: String,
    pub dirty_export: bool,
    pub updated_at: i64,
}

/// One function row inside a unit (stored in `functions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionRow {
    pub address: u64,
    pub bytes: u64,
    pub state: FunctionState,
    pub source: String,
    pub symbol: String,
    pub flags: String,
    /// Sorted, deduplicated instruction addresses ruled unreachable.
    pub waiver: Vec<u64>,
    pub updated_at: i64,
}

/// Complete in-memory unit document: one class and its functions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitDoc {
    pub area: String,
    pub stem: String,
    pub class_name: String,
    pub rows: Vec<FunctionRow>,
}

/// Aggregated function counts and total bytes per state (`rebyte inspect stats`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateSummaryRow {
    pub state: String,
    pub functions: u64,
    pub bytes: u64,
}

/// Lightweight unit header metadata for UI index synchronization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiUnitMeta {
    /// Engine or library area name.
    pub area: String,
    /// Unit filename stem.
    pub stem: String,
    /// C++ class name or free-unit stem.
    pub class_name: String,
}

/// Lightweight function row projected for UI index synchronization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiFunctionRow {
    /// Index into [`UiUnitIndex::units`].
    pub unit_idx: usize,
    /// Function start virtual address.
    pub address: u64,
    /// Function byte length.
    pub bytes: u64,
    /// Stored reconstruction state.
    pub state: FunctionState,
    /// Whether `address` is present in `skipped_addrs`.
    pub skipped: bool,
}

/// Compact single-pass projection of all units and functions for `rebyte_core::ui_data`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UiUnitIndex {
    /// Units ordered by `(area ASC, stem ASC)`.
    pub units: Vec<UiUnitMeta>,
    /// Functions ordered by `(area ASC, stem ASC, address ASC)`.
    pub rows: Vec<UiFunctionRow>,
}
