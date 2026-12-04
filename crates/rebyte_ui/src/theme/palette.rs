//! Color tokens and light/dark palettes for `rebyte_ui`.
//! Verdict colors (accepted, review, failed, open) stay reserved for outcomes;
//! area hues mark who is working; the accent marks selection and the live "now".

use iced::{Color, Theme};
use rebyte_core::FunctionState;

/// Visual color and status glyph paired for one call outcome word.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OutcomeStyle {
    pub(crate) color: Color,
    pub(crate) glyph: &'static str,
}

/// Active light or dark palette tokens used across dashboard views and styles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pal {
    pub(crate) dark: bool,
    pub(crate) window: Color,
    pub(crate) side_panel: Color,
    pub(crate) card: Color,
    pub(crate) card_head: Color,
    pub(crate) hair: Color,
    pub(crate) ink: Color,
    pub(crate) sub: Color,
    pub(crate) faint: Color,
    pub(crate) track: Color,
    pub(crate) accent: Color,
    pub(crate) accent_soft: Color,
    pub(crate) hover: Color,
    /// identical
    pub(crate) ok: Color,
    /// equivalent / generated / library: accepted, not byte-identical
    pub(crate) ok2: Color,
    pub(crate) warn: Color,
    pub(crate) bad: Color,
    pub(crate) open: Color,
}

pub(crate) const fn rgb(hex: u32) -> Color {
    Color::from_rgb(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    )
}

const fn rgba(hex: u32, a: f32) -> Color {
    let c = rgb(hex);
    Color { a, ..c }
}

pub(crate) const LIGHT: Pal = Pal {
    dark: false,
    window: rgb(0xf5f5f7),
    side_panel: rgb(0xececf0),
    card: rgb(0xffffff),
    card_head: rgb(0xfafafc),
    hair: rgb(0xe0e0e5),
    ink: rgb(0x1d1d1f),
    sub: rgb(0x6e6e73),
    faint: rgb(0xa1a1a6),
    track: rgb(0xe8e8ed),
    accent: rgb(0x0071e3),
    accent_soft: rgba(0x0071e3, 0.12),
    hover: rgba(0x000000, 0.045),
    ok: rgb(0x1f9d43),
    ok2: rgb(0x7cc68f),
    warn: rgb(0xc26a00),
    bad: rgb(0xd70015),
    open: rgb(0xc7c7cc),
};

pub(crate) const DARK: Pal = Pal {
    dark: true,
    window: rgb(0x1c1c1e),
    side_panel: rgb(0x232325),
    card: rgb(0x2a2a2d),
    card_head: rgb(0x303033),
    hair: rgb(0x3a3a3d),
    ink: rgb(0xf2f2f7),
    sub: rgb(0x98989f),
    faint: rgb(0x636368),
    track: rgb(0x3a3a3d),
    accent: rgb(0x0a84ff),
    accent_soft: rgba(0x0a84ff, 0.24),
    hover: rgba(0xffffff, 0.06),
    ok: rgb(0x30d158),
    ok2: rgb(0x1e7f3a),
    warn: rgb(0xff9f0a),
    bad: rgb(0xff453a),
    open: rgb(0x55555a),
};

impl Pal {
    pub(crate) fn for_dark(dark: bool) -> Pal {
        if dark { DARK } else { LIGHT }
    }

    /// Maps a typed function verdict state to its semantic palette color.
    pub(crate) fn state(&self, state: FunctionState) -> Color {
        match state {
            FunctionState::Identical => self.ok,
            FunctionState::Equivalent | FunctionState::Generated | FunctionState::Library => {
                self.ok2
            }
            FunctionState::Review | FunctionState::Parked => self.warn,
            FunctionState::Open => self.open,
        }
    }

    /// Maps a call outcome word once to its theme color and status glyph.
    pub(crate) fn outcome_style(&self, outcome: &str) -> OutcomeStyle {
        match outcome {
            "identical" | "header-ok" => OutcomeStyle {
                color: self.ok,
                glyph: "✔",
            },
            "equivalent" => OutcomeStyle {
                color: self.ok2,
                glyph: "✔",
            },
            "review" | "not-covered" | "parked" => OutcomeStyle {
                color: self.warn,
                glyph: "◐",
            },
            "differs" | "no-build" | "call-error" | "crash" | "timeout" => OutcomeStyle {
                color: self.bad,
                glyph: "✖",
            },
            "running" | "judging" => OutcomeStyle {
                color: self.accent,
                glyph: "·",
            },
            _ => OutcomeStyle {
                color: self.sub,
                glyph: "·",
            },
        }
    }

    /// Maps a call outcome word to its theme color.
    pub(crate) fn outcome(&self, outcome: &str) -> Color {
        self.outcome_style(outcome).color
    }

    pub(crate) fn theme(&self) -> Theme {
        Theme::custom(
            if self.dark {
                "rebyte dark"
            } else {
                "rebyte light"
            },
            iced::theme::Palette {
                background: self.window,
                text: self.ink,
                primary: self.accent,
                success: self.ok,
                warning: self.warn,
                danger: self.bad,
            },
        )
    }
}

pub(crate) fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}
