//! The pointer, keyboard first (§21.17; C36, D54): mouse reporting sequences, SGR decoding, the
//! hit list built during render, the click-on-release rule and the raise policy.

use ratatui::layout::Rect;

use crate::depth::Layer;

/// The mouse reporting enable sequence: exactly `?1000h ?1002h ?1006h` — click, button-drag and
/// SGR encoding. `?1003h` (any-motion reporting) is never enabled.
pub const MOUSE_ENABLE: &str = "\x1b[?1000h\x1b[?1002h\x1b[?1006h";

/// The matching disable sequence, written on exit and re-asserted around a hosted program.
pub const MOUSE_DISABLE: &str = "\x1b[?1000l\x1b[?1002l\x1b[?1006l";

/// The mouse setting (§21.17: `mouse = "auto"` default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseMode {
    /// Enable only on a TTY.
    #[default]
    Auto,
    /// Always on.
    On,
    /// Never.
    Off,
}

impl MouseMode {
    /// Parse a config value.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(MouseMode::Auto),
            "on" => Some(MouseMode::On),
            "off" => Some(MouseMode::Off),
            _ => None,
        }
    }

    /// Whether reporting is enabled for this mode on a TTY / non-TTY.
    pub fn enabled(self, is_tty: bool) -> bool {
        match self {
            MouseMode::Auto => is_tty,
            MouseMode::On => true,
            MouseMode::Off => false,
        }
    }
}

/// A pointer button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    Wheel,
    None,
}

/// What the pointer did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseKind {
    Down,
    Up,
    Drag,
    WheelUp,
    WheelDown,
}

/// One decoded pointer event (columns are 1-based on the wire, 0-based in the event).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseEvent {
    pub kind: MouseKind,
    pub button: MouseButton,
    pub x: u16,
    pub y: u16,
}

/// Decode an SGR-1006 mouse report (`ESC [ < cb ; x ; y M/m`). Returns `None` for anything that
/// is not a complete SGR mouse report.
pub fn parse_sgr(bytes: &[u8]) -> Option<MouseEvent> {
    let text = std::str::from_utf8(bytes).ok()?;
    let rest = text.strip_prefix("\x1b[<")?;
    let (body, last) = rest.split_at(rest.len().checked_sub(1)?);
    let final_byte = last.as_bytes().first().copied()?;
    let mut fields = body.split(';');
    let cb: u32 = fields.next()?.parse().ok()?;
    let x: u16 = fields.next()?.parse().ok()?;
    let y: u16 = fields.next()?.parse().ok()?;
    if fields.next().is_some() || x == 0 || y == 0 {
        return None;
    }
    let button_bits = cb & 0b11;
    let dragging = cb & 32 != 0;
    let wheel = cb & 64 != 0;
    let button = match (wheel, button_bits) {
        (true, _) => MouseButton::Wheel,
        (false, 0) => MouseButton::Left,
        (false, 1) => MouseButton::Middle,
        (false, 2) => MouseButton::Right,
        _ => MouseButton::None,
    };
    let kind = if wheel {
        if button_bits == 0 {
            MouseKind::WheelUp
        } else {
            MouseKind::WheelDown
        }
    } else if final_byte == b'm' {
        MouseKind::Up
    } else if dragging {
        MouseKind::Drag
    } else {
        MouseKind::Down
    };
    Some(MouseEvent {
        kind,
        button,
        x: x - 1,
        y: y - 1,
    })
}

/// A hit-list entry built during render (§21.17 "one list built during render").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub rect: Rect,
    pub layer: Layer,
    pub z: u32,
    pub id: String,
}

/// The hit list: searched from the top layer down (`bars` › `notify` › `modal` › `popup` › `dock`
/// › `grid`), the topmost match winning; within `dock` and `popup` the higher `z` wins.
#[derive(Debug, Clone, Default)]
pub struct HitList {
    hits: Vec<Hit>,
}

impl HitList {
    /// An empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Clear before a render pass.
    pub fn clear(&mut self) {
        self.hits.clear();
    }

    /// Record a region.
    pub fn push(&mut self, rect: Rect, layer: Layer, z: u32, id: impl Into<String>) {
        self.hits.push(Hit {
            rect,
            layer,
            z,
            id: id.into(),
        });
    }

    /// All entries (for tests and debugging).
    pub fn entries(&self) -> &[Hit] {
        &self.hits
    }

    /// The topmost hit at `(x, y)`: the lowest layer order first (top of screen), then the highest
    /// z; `Rect::contains` decides.
    pub fn hit_test(&self, x: u16, y: u16) -> Option<&Hit> {
        self.hits
            .iter()
            .filter(|hit| {
                x >= hit.rect.x
                    && y >= hit.rect.y
                    && x < hit.rect.x + hit.rect.width
                    && y < hit.rect.y + hit.rect.height
            })
            .min_by_key(|hit| (hit.layer as u8, std::cmp::Reverse(hit.z)))
    }
}

/// The click-on-release rule (§21.17): a click fires on release and only if press and release hit
/// the same region and the pointer did not drag (a drag starts after one cell of movement).
#[derive(Debug, Clone, Default)]
pub struct ClickTracker {
    press: Option<(u16, u16, String)>,
    dragged: bool,
}

impl ClickTracker {
    /// A fresh tracker.
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a press on a hit id at `(x, y)`.
    pub fn press(&mut self, x: u16, y: u16, hit_id: Option<String>) {
        self.press = hit_id.map(|id| (x, y, id));
        self.dragged = false;
    }

    /// Record movement; a drag starts after one cell of movement.
    pub fn drag(&mut self, x: u16, y: u16) {
        if let Some((px, py, _)) = &self.press
            && (x.abs_diff(*px) > 1 || y.abs_diff(*py) > 1 || x != *px || y != *py)
        {
            self.dragged = true;
        }
    }

    /// Record a release on `hit_id` at `(x, y)`: `Some(id)` when this is a click (same region, no
    /// drag).
    pub fn release(&mut self, hit_id: Option<String>) -> Option<String> {
        let press = self.press.take();
        let dragged = self.dragged;
        self.dragged = false;
        if dragged {
            return None;
        }
        match (press, hit_id) {
            (Some((_, _, press_id)), Some(release_id)) if press_id == release_id => {
                Some(release_id)
            }
            _ => None,
        }
    }

    /// Whether a drag is in progress.
    pub fn dragging(&self) -> bool {
        self.dragged
    }
}
