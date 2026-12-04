//! Typed project configuration, stored in the operation log as one `config.set` per field
//! (see [`super::keys`]).

use std::collections::BTreeSet;

use rebyte_storage::ClaimRecord;
use serde::{Deserialize, Serialize};

/// Standard x64 PE32+ preferred image base used when the log holds no `target.image_base`.
pub const DEFAULT_X64_IMAGE_BASE: u64 = 0x1_4000_0000;

/// Minimum `max_bytes` threshold that qualifies an explicit area claim as a full area claim
/// (distinguishing `<1 kB` / full-area ownership from narrow band-sweep slices such as `[25, 50)`).
pub(super) const FULL_AREA_CLAIM_MIN_MAX_BYTES: u64 = 1000;

/// The project configuration, one field per `config.set` key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectConfig {
    pub project: ProjectMeta,
    pub target: TargetConfig,
    pub compiler: CompilerConfig,
    pub areas: AreasConfig,
    pub size_bands: SizeBandsConfig,
    pub report: ReportConfig,
}

/// Human-facing project identity metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMeta {
    pub name: String,
    pub display_title: String,
}

fn default_project_name() -> String {
    "rebyte".to_string()
}

impl Default for ProjectMeta {
    fn default() -> Self {
        Self {
            name: default_project_name(),
            display_title: String::new(),
        }
    }
}

/// Target executable layout and discovery metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetConfig {
    pub executable: String,
    pub image_base: u64,
    pub mem_alloc_ptr: Option<u64>,
    pub export_subdir: String,
    pub sibling_hint: Option<String>,
}

impl Default for TargetConfig {
    fn default() -> Self {
        Self {
            executable: String::new(),
            image_base: DEFAULT_X64_IMAGE_BASE,
            mem_alloc_ptr: None,
            export_subdir: String::new(),
            sibling_hint: None,
        }
    }
}

/// Default pinned compiler toolset and translation-unit flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompilerConfig {
    pub toolset: String,
    pub flags: String,
}

fn default_toolset() -> String {
    "14.43.34808".to_string()
}

fn default_flags() -> String {
    "/O2 /GS- /fp:fast".to_string()
}

impl Default for CompilerConfig {
    fn default() -> Self {
        Self {
            toolset: default_toolset(),
            flags: default_flags(),
        }
    }
}

/// Ordered area layers, third-party libraries, and deferred areas.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AreasConfig {
    pub deferred: Vec<String>,
    pub layers: Vec<LayerSpec>,
    pub libraries: Vec<LibrarySpec>,
}

/// One ordered engine dependency layer and its areas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerSpec {
    pub id: String,
    pub areas: Vec<String>,
}

/// Matching strategy for a Track L third-party library area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LibraryMethod {
    #[serde(rename = "compiler objects")]
    CompilerObjects,
    #[serde(rename = "public source")]
    PublicSource,
    #[serde(rename = "no source")]
    NoSource,
}

impl LibraryMethod {
    /// Returns the canonical human/SVG label for this library matching method.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CompilerObjects => "compiler objects",
            Self::PublicSource => "public source",
            Self::NoSource => "no source",
        }
    }
}

/// One third-party library area entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibrarySpec {
    pub name: String,
    pub method: LibraryMethod,
}

/// One function-size band: id, scope (`all_engine` or explicit `areas`), `[min_bytes, max_bytes)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeBand {
    pub id: String,
    pub all_engine: bool,
    #[serde(default)]
    pub areas: Vec<String>,
    pub min_bytes: u64,
    pub max_bytes: u64,
    pub description: String,
}

impl SizeBand {
    /// Returns `true` when `area` belongs to this band given the active engine-area set.
    pub fn includes_area(
        &self,
        area: &str,
        engine_areas: &std::collections::HashSet<String>,
    ) -> bool {
        if self.all_engine {
            engine_areas.contains(area)
        } else {
            self.areas.iter().any(|candidate| candidate == area)
        }
    }

    /// Returns `true` when `area` belongs to this band given a `BTreeSet` of engine areas.
    pub fn includes_area_btree(&self, area: &str, engine_areas: &BTreeSet<String>) -> bool {
        if self.all_engine {
            engine_areas.contains(area)
        } else {
            self.areas.iter().any(|candidate| candidate == area)
        }
    }
}

/// One compound size-band group expanding to an ordered list of size-band ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeBandGroup {
    pub id: String,
    pub bands: Vec<String>,
}

/// Ordered size bands and compound sweep groups.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SizeBandsConfig {
    pub bands: Vec<SizeBand>,
    pub groups: Vec<SizeBandGroup>,
}

/// Report/SVG caption strings configured per project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportConfig {
    pub subtitle: String,
    pub libraries_footnote: String,
}

impl ProjectConfig {
    /// Returns sorted library area names in the configuration.
    pub fn library_areas(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .areas
            .libraries
            .iter()
            .map(|lib| lib.name.clone())
            .collect();
        names.sort();
        names
    }

    /// Returns deferred area names in the configuration.
    pub fn deferred_areas(&self) -> &[String] {
        &self.areas.deferred
    }

    /// Returns `true` if `area` is declared as a third-party library area.
    pub fn is_library_area(&self, area: &str) -> bool {
        self.areas.libraries.iter().any(|lib| lib.name == area)
    }

    /// Returns `true` if `area` is declared as deferred.
    pub fn is_deferred_area(&self, area: &str) -> bool {
        self.areas.deferred.iter().any(|name| name == area)
    }

    /// Returns the combined set of library and deferred areas skipped by engine sweeps.
    pub fn skip_sweep_areas(&self) -> BTreeSet<String> {
        self.areas
            .libraries
            .iter()
            .map(|lib| lib.name.clone())
            .chain(self.areas.deferred.iter().cloned())
            .collect()
    }

    /// Returns the hex string without `0x` prefix for `target.mem_alloc_ptr`, if configured.
    pub fn mem_alloc_hex_suffix(&self) -> Option<String> {
        self.target.mem_alloc_ptr.map(|ptr| format!("{ptr:x}"))
    }

    /// Looks up a configured size band by id.
    pub fn size_band(&self, id: &str) -> Option<&SizeBand> {
        self.size_bands.bands.iter().find(|band| band.id == id)
    }

    /// Expands a size-band id or compound group id into an ordered sequence of band ids.
    pub fn size_band_sequence(&self, target: &str) -> Vec<String> {
        if let Some(group) = self.size_bands.groups.iter().find(|g| g.id == target) {
            group.bands.clone()
        } else {
            vec![target.to_string()]
        }
    }
}

/// Returns the area-level claim owner (`"deferred"`, contributor name, or `None`) from `claims`.
///
/// An explicit area claim counts as area-level ownership when `row.area == area` and either
/// `status == "deferred"` or `max_bytes >= FULL_AREA_CLAIM_MIN_MAX_BYTES` (excluding wildcards
/// and narrow band-sweep slices like `[25, 50)` or `[50, 150)`).
pub fn area_claim_owner(claims: &[ClaimRecord], area: &str) -> Option<String> {
    if claims
        .iter()
        .any(|row| row.area == area && row.status.eq_ignore_ascii_case("deferred"))
    {
        return Some("deferred".to_string());
    }
    claims
        .iter()
        .find(|row| row.area == area && row.max_bytes >= FULL_AREA_CLAIM_MIN_MAX_BYTES)
        .map(|row| row.owner.clone())
}

/// Returns the display label (`"deferred"`, contributor name, or `""`) for status checklists.
pub fn area_claim_label(claims: &[ClaimRecord], area: &str) -> String {
    area_claim_owner(claims, area).unwrap_or_default()
}
