//! Provider and effort identifiers with their stable string forms.

use std::fmt;

use super::model::Model;
use super::tuning::Tuning;
use crate::engines::llm::providers;

/// A backend that serves model calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ProviderId {
    Claude,
    Agy,
    Muse,
    MuseApi,
    GeminiApi,
}

impl ProviderId {
    /// Every provider, in display order.
    pub const ALL: [Self; 5] = [
        Self::Claude,
        Self::Agy,
        Self::Muse,
        Self::MuseApi,
        Self::GeminiApi,
    ];

    /// Stable string id (`claude`, `agy`, `muse`, `muse-api`, `gemini-api`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Agy => "agy",
            Self::Muse => "muse",
            Self::MuseApi => "muse-api",
            Self::GeminiApi => "gemini-api",
        }
    }

    /// Parses a stable string id.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.as_str() == text)
    }

    /// The provider's own overrides of the global defaults.
    pub fn defaults(self) -> Tuning {
        providers::provider(self).defaults()
    }

    /// The provider's compiled model table.
    pub fn models(self) -> &'static [Model] {
        providers::provider(self).models()
    }

    /// Looks up a model of this provider by catalog name.
    pub fn model(self, name: &str) -> Option<&'static Model> {
        self.models().iter().find(|model| model.name == name)
    }
}

impl fmt::Display for ProviderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Reasoning level of one call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Effort {
    Low,
    Medium,
    High,
    XHigh,
    Max,
}

impl Effort {
    /// Every effort level, lowest first.
    pub const ALL: [Self; 5] = [Self::Low, Self::Medium, Self::High, Self::XHigh, Self::Max];

    /// Stable string form (`low`, `medium`, `high`, `xhigh`, `max`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::XHigh => "xhigh",
            Self::Max => "max",
        }
    }

    /// Parses a stable string form.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|effort| effort.as_str() == text)
    }
}

impl fmt::Display for Effort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
