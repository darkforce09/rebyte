//! Iced widget style builders parameterized by the active color palette.

use super::{Pal, rgb, with_alpha};
use iced::widget::{button, container, scrollable, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

fn radius(r: f32) -> Border {
    Border {
        radius: r.into(),
        ..Border::default()
    }
}

// ---- containers ----

pub(crate) fn window(p: Pal) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.window.into()),
        text_color: Some(p.ink),
        ..Default::default()
    }
}

pub(crate) fn side_panel(p: Pal) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.side_panel.into()),
        border: Border {
            color: p.hair,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub(crate) fn bar_strip(p: Pal) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.card_head.into()),
        ..Default::default()
    }
}

pub(crate) fn card(p: Pal) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.card.into()),
        border: Border {
            color: p.hair,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: if p.dark {
            Shadow::default()
        } else {
            Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.05),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 3.0,
            }
        },
        ..Default::default()
    }
}

/// A card that is "now": tinted with the agent's area hue.
pub(crate) fn now_card(p: Pal, hue: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(with_alpha(hue, if p.dark { 0.14 } else { 0.07 }).into()),
        border: Border {
            color: with_alpha(hue, 0.45),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub(crate) fn tint_card(p: Pal, color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(with_alpha(color, if p.dark { 0.14 } else { 0.08 }).into()),
        border: radius(10.0),
        ..Default::default()
    }
}

pub(crate) fn card_head(p: Pal) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.card_head.into()),
        border: Border {
            radius: iced::border::Radius {
                top_left: 10.0,
                top_right: 10.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
            ..Border::default()
        },
        ..Default::default()
    }
}

pub(crate) fn fill(color: Color, r: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        border: radius(r),
        ..Default::default()
    }
}

pub(crate) fn ring(color: Color, r: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: None,
        border: Border {
            color,
            width: 1.5,
            radius: r.into(),
        },
        ..Default::default()
    }
}

pub(crate) fn hairline(p: Pal) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.hair.into()),
        ..Default::default()
    }
}

// ---- buttons ----

/// A list row: transparent, hover tint, accent tint when selected.
pub(crate) fn row_button(
    p: Pal,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let background = if selected {
            Some(p.accent_soft)
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => Some(p.hover),
                _ => None,
            }
        };
        button::Style {
            background: background.map(Background::Color),
            text_color: p.ink,
            border: radius(6.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// One segment of a macOS segmented control.
pub(crate) fn segment(p: Pal, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: if active {
            Some(Background::Color(if p.dark {
                rgb(0x5a5a5f)
            } else {
                p.card
            }))
        } else {
            match status {
                button::Status::Hovered => Some(Background::Color(p.hover)),
                _ => None,
            }
        },
        text_color: if active { p.ink } else { p.sub },
        border: radius(6.0),
        shadow: if active && !p.dark {
            Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.12),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 2.0,
            }
        } else {
            Shadow::default()
        },
        snap: true,
    }
}

pub(crate) fn segment_track(p: Pal) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.track.into()),
        border: radius(8.0),
        ..Default::default()
    }
}

pub(crate) fn link(p: Pal) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: None,
        text_color: match status {
            button::Status::Hovered | button::Status::Pressed => p.ink,
            _ => p.accent,
        },
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    }
}

// ---- inputs ----

pub(crate) fn search(p: Pal) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| text_input::Style {
        background: Background::Color(if p.dark { rgb(0x2f2f32) } else { p.card }),
        border: Border {
            color: match status {
                text_input::Status::Focused { .. } => with_alpha(p.accent, 0.7),
                _ => p.hair,
            },
            width: match status {
                text_input::Status::Focused { .. } => 2.0,
                _ => 1.0,
            },
            radius: 7.0.into(),
        },
        icon: p.sub,
        placeholder: p.faint,
        value: p.ink,
        selection: p.accent_soft,
    }
}

pub(crate) fn scroll(p: Pal) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |_, status| {
        let active = !matches!(status, scrollable::Status::Active { .. });
        let scroller = scrollable::Scroller {
            background: Background::Color(with_alpha(p.sub, if active { 0.55 } else { 0.28 })),
            border: radius(4.0),
        };
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller,
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
            auto_scroll: scrollable::AutoScroll {
                background: Background::Color(p.card),
                border: radius(8.0),
                shadow: Shadow::default(),
                icon: p.ink,
            },
        }
    }
}
