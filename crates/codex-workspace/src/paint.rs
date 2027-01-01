//! The paint edge: the theme table lives in `codex-client` with a plain [`Color`] (no terminal
//! dependency); the workspace maps it to a ratatui colour only where it draws (§21.8).

use codex_client::theme::{Color, ColorDepth, Role, Theme};
use ratatui::style::Color as Paint;

/// The ratatui form of a plain colour (`Reset`, `Rgb`, `Indexed`).
pub fn of(color: Color) -> Paint {
    match color {
        Color::Reset => Paint::Reset,
        Color::Rgb(r, g, b) => Paint::Rgb(r, g, b),
        Color::Indexed(index) => Paint::Indexed(index),
    }
}

/// The ratatui colour of a theme role at a depth: `Theme::color` degraded per §21.8, then
/// painted.
pub fn role(theme: &Theme, role: Role, depth: ColorDepth) -> Paint {
    of(theme.color(role, depth))
}
