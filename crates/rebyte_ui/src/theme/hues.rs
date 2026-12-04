//! Per-state sticky area hue assignment ensuring concurrent live areas stay
//! visually distinct without sharing global mutable state.

use std::collections::HashMap;

use iced::Color;

use super::palette::rgb;

/// Light-mode area hues: none near verdict green, amber, or red, and none near the accent.
pub(crate) const HUES_LIGHT: [u32; 8] = [
    0x5856d6, 0x9b4dca, 0xd9469a, 0x0b8a99, 0x6f7a12, 0x8a5a44, 0x34499e, 0x9a8455,
];

/// Dark-mode area hues: none near verdict green, amber, or red, and none near the accent.
pub(crate) const HUES_DARK: [u32; 8] = [
    0x8a88ff, 0xc58af9, 0xff7ac6, 0x3cc7d6, 0xc2c95a, 0xc99a80, 0x9aa9f0, 0xd8c08e,
];

/// Stable FNV-1a hash slot for `area` in `0..HUES_LIGHT.len()`.
pub(crate) fn hue_index(area: &str) -> usize {
    // FNV-1a: stable across runs and platforms.
    let mut h: u32 = 0x811c9dc5;
    for b in area.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x01000193);
    }
    (h % HUES_LIGHT.len() as u32) as usize
}

/// Per-dashboard sticky hue table so concurrent live areas never share a hue while slots remain.
#[derive(Clone, Debug, Default)]
pub(crate) struct AreaHues {
    slots: HashMap<String, usize>,
}

impl AreaHues {
    /// Gives every live area a slot: its existing sticky slot when free among live
    /// areas, else its hashed slot or the first free slot. Areas keep their slot once assigned.
    pub(crate) fn assign(&mut self, live: &[&str]) {
        let mut taken: Vec<(&str, usize)> = Vec::with_capacity(live.len());
        for &area in live {
            if let Some(&slot) = self.slots.get(area)
                && !taken.iter().any(|(_, s)| *s == slot)
            {
                taken.push((area, slot));
            }
        }
        for &area in live {
            if taken.iter().any(|(a, _)| *a == area) {
                continue;
            }
            let preferred = hue_index(area);
            let slot = if !taken.iter().any(|(_, s)| *s == preferred) {
                preferred
            } else {
                (0..HUES_LIGHT.len())
                    .find(|s| !taken.iter().any(|(_, t)| t == s))
                    .unwrap_or(preferred)
            };
            self.slots.insert(area.to_string(), slot);
            taken.push((area, slot));
        }
    }

    /// Returns the assigned sticky slot for `area`, falling back to its deterministic hash slot.
    pub(crate) fn slot_of(&self, area: &str) -> usize {
        self.slots
            .get(area)
            .copied()
            .unwrap_or_else(|| hue_index(area))
    }

    /// Resolves the palette color for `area` in light or dark mode.
    pub(crate) fn color(&self, dark: bool, area: &str) -> Color {
        let i = self.slot_of(area);
        rgb(if dark { HUES_DARK[i] } else { HUES_LIGHT[i] })
    }
}
