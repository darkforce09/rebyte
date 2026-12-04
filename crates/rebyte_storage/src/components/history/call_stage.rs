//! Harness stage recorded in `calls.level`, with its stored string forms and display labels.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;

/// Harness stage recorded in `calls.level` (stored string values never change).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CallStage {
    /// Class-header writing stage (`"H"`).
    Header,
    /// Ordered model-loop escalation step (`1` -> `"L1"`, `2` -> `"L2"`, `3` -> `"L2h"`,
    /// `4` -> `"L2p"`, `5` -> `"L2x"` / `"L2s5"`, `6` -> `"L2f"` / `"L2s6"`, `n` -> `"L2s<n>"`).
    ModelStep(u32),
    /// Multi-turn tool-using agent session (`"L3"`).
    Agent,
    /// Unrecognized stored stage label preserved verbatim.
    Other(String),
}

impl CallStage {
    /// Stored `calls.level` string for class-header writing.
    pub const HEADER: &'static str = "H";
    /// Stored `calls.level` string for escalation step 1.
    pub const STEP_1: &'static str = "L1";
    /// Stored `calls.level` string for escalation step 2.
    pub const STEP_2: &'static str = "L2";
    /// Stored `calls.level` string for escalation step 3.
    pub const STEP_3: &'static str = "L2h";
    /// Stored `calls.level` string for escalation step 4.
    pub const STEP_4: &'static str = "L2p";
    /// Stored `calls.level` string for escalation step 5 in the built-in Claude preset.
    pub const STEP_5: &'static str = "L2x";
    /// Stored `calls.level` string for escalation step 6 in the built-in Claude preset.
    pub const STEP_6: &'static str = "L2f";
    /// Stored `calls.level` string for multi-turn agent sessions.
    pub const AGENT: &'static str = "L3";

    /// Parses a stored `calls.level` string into a typed [`CallStage`].
    pub fn parse(stored: &str) -> Self {
        match stored {
            Self::HEADER => Self::Header,
            Self::STEP_1 => Self::ModelStep(1),
            Self::STEP_2 => Self::ModelStep(2),
            Self::STEP_3 => Self::ModelStep(3),
            Self::STEP_4 => Self::ModelStep(4),
            Self::STEP_5 => Self::ModelStep(5),
            Self::STEP_6 => Self::ModelStep(6),
            Self::AGENT => Self::Agent,
            other => {
                if let Some(rest) = other.strip_prefix("L2s")
                    && let Ok(step) = rest.parse::<u32>()
                    && step >= 1
                {
                    Self::ModelStep(step)
                } else {
                    Self::Other(other.to_string())
                }
            }
        }
    }

    /// Returns the stored `calls.level` string for a 1-based custom escalation step.
    pub fn custom_step_stored(step: usize) -> String {
        match step {
            1 => Self::STEP_1.to_string(),
            2 => Self::STEP_2.to_string(),
            3 => Self::STEP_3.to_string(),
            4 => Self::STEP_4.to_string(),
            n => format!("L2s{n}"),
        }
    }

    /// Returns the canonical stored string form written to `calls.level`.
    pub fn as_stored(&self) -> Cow<'_, str> {
        match self {
            Self::Header => Cow::Borrowed(Self::HEADER),
            Self::ModelStep(1) => Cow::Borrowed(Self::STEP_1),
            Self::ModelStep(2) => Cow::Borrowed(Self::STEP_2),
            Self::ModelStep(3) => Cow::Borrowed(Self::STEP_3),
            Self::ModelStep(4) => Cow::Borrowed(Self::STEP_4),
            Self::ModelStep(5) => Cow::Borrowed(Self::STEP_5),
            Self::ModelStep(6) => Cow::Borrowed(Self::STEP_6),
            Self::ModelStep(n) => Cow::Owned(format!("L2s{n}")),
            Self::Agent => Cow::Borrowed(Self::AGENT),
            Self::Other(raw) => Cow::Borrowed(raw.as_str()),
        }
    }

    /// Returns the display label shown in the UI.
    pub fn display_name(&self) -> Cow<'_, str> {
        match self {
            Self::Header => Cow::Borrowed("header writing"),
            Self::ModelStep(n) => Cow::Owned(format!("model step {n}")),
            Self::Agent => Cow::Borrowed("agent session"),
            Self::Other(raw) => Cow::Borrowed(raw.as_str()),
        }
    }

    fn order_key(&self) -> (u8, u32, &str) {
        match self {
            Self::Header => (0, 0, ""),
            Self::ModelStep(n) => (1, *n, ""),
            Self::Agent => (2, 0, ""),
            Self::Other(raw) => (3, 0, raw.as_str()),
        }
    }
}

impl Ord for CallStage {
    fn cmp(&self, other: &Self) -> Ordering {
        self.order_key().cmp(&other.order_key())
    }
}

impl PartialOrd for CallStage {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for CallStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_name())
    }
}
