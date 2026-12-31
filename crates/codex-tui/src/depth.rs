//! Depth: layers, the scrim, floats, gradients and the hit list (§21.16–§21.17; C33, C34, C36,
//! D51–D54).
//!
//! Every drawable surface belongs to exactly one [`Layer`]. Layers are ordered top first; a layer
//! with a scrim blends everything below it toward the theme's base background (`c' = round(c +
//! (bg − c)·α)`, glyph unchanged). The bars are never covered and never scrimmed (C34).

use ratatui::layout::Rect;
use ratatui::style::Color;

use crate::palette::{blend_hex, delta_e};
use crate::theme::{ColorDepth, Theme};

/// The six layers of §21.16.1, top first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    Bars,
    Notify,
    Modal,
    Popup,
    Dock,
    Grid,
}

impl Layer {
    /// Every layer, top first.
    pub const ALL: [Layer; 6] = [
        Layer::Bars,
        Layer::Notify,
        Layer::Modal,
        Layer::Popup,
        Layer::Dock,
        Layer::Grid,
    ];

    /// The layer name.
    pub const fn name(self) -> &'static str {
        match self {
            Layer::Bars => "bars",
            Layer::Notify => "notify",
            Layer::Modal => "modal",
            Layer::Popup => "popup",
            Layer::Dock => "dock",
            Layer::Grid => "grid",
        }
    }

    /// The scrim alpha this layer puts over everything below it (§21.16.1): `modal` 0.55,
    /// `popup` 0.35, `dock` 0.35, none for `bars`, `notify` and `grid`.
    pub const fn scrim_alpha(self) -> Option<f32> {
        match self {
            Layer::Modal => Some(0.55),
            Layer::Popup | Layer::Dock => Some(0.35),
            Layer::Bars | Layer::Notify | Layer::Grid => None,
        }
    }

    /// Whether `self` sits below `other` (and is therefore scrimmed by it).
    pub const fn is_below(self, other: Layer) -> bool {
        (self as u8) > (other as u8)
    }
}

/// The foreground-job scrim alpha default (§21.16.3): `depth.job_alpha` 0.35.
pub const JOB_ALPHA: f32 = 0.35;

/// The wait after which a foreground job's scrim appears (§21.16.3): 100 ms.
pub const JOB_SCRIM_DELAY_MS: u64 = 100;

/// A floating region in the `dock` or `popup` layer (§21.16.1 "within `dock` and `popup`, front
/// is z-order"): a floating job pane, a session float, a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Float {
    pub id: String,
    pub title: String,
    pub layer: Layer,
    /// z-order within the layer; a click moves the float to the top (highest z).
    pub z: u32,
    pub body: Vec<String>,
    /// The screen rectangle assigned by the last render (for the hit list).
    pub rect: Rect,
}

/// The depth state: the floats and their z-order.
#[derive(Debug, Clone, Default)]
pub struct Depth {
    pub floats: Vec<Float>,
    next_z: u32,
}

impl Depth {
    /// No floats.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a float at the top of its layer.
    pub fn add_float(
        &mut self,
        id: impl Into<String>,
        title: impl Into<String>,
        layer: Layer,
        body: Vec<String>,
    ) -> &mut Float {
        let z = self.next_z;
        self.next_z += 1;
        self.floats.push(Float {
            id: id.into(),
            title: title.into(),
            layer,
            z,
            body,
            rect: Rect::new(0, 0, 0, 0),
        });
        self.floats.last_mut().expect("just pushed")
    }

    /// Raise a float to the top of its own layer (a click, §21.17 "Raising"). Returns true when
    /// the float was found and was not already on top.
    pub fn raise(&mut self, id: &str) -> bool {
        let Some(rs) = self.floats.iter().position(|float| float.id == id) else {
            return false;
        };
        let layer = self.floats[rs].layer;
        let current_top = self.top_of(layer).map(|top| top.z).unwrap_or(0);
        if self.floats[rs].z == current_top {
            return false;
        }
        self.next_z += 1;
        let z = self.next_z;
        self.floats[rs].z = z;
        true
    }

    /// Lower a float to the bottom of its own layer.
    pub fn lower(&mut self, id: &str) -> bool {
        let Some(rs) = self.floats.iter().position(|float| float.id == id) else {
            return false;
        };
        let layer = self.floats[rs].layer;
        let current_bottom = self
            .floats
            .iter()
            .filter(|float| float.layer == layer)
            .map(|float| float.z)
            .min()
            .unwrap_or(0);
        if self.floats[rs].z == current_bottom {
            return false;
        }
        let bottom = current_bottom.saturating_sub(1);
        self.floats[rs].z = bottom;
        true
    }

    /// The float currently on top of `layer`.
    pub fn top_of(&self, layer: Layer) -> Option<&Float> {
        self.floats
            .iter()
            .filter(|float| float.layer == layer)
            .max_by_key(|float| float.z)
    }

    /// The floats of `layer` in draw order (lowest z first).
    pub fn ordered(&self, layer: Layer) -> Vec<&Float> {
        let mut floats: Vec<&Float> = self
            .floats
            .iter()
            .filter(|float| float.layer == layer)
            .collect();
        floats.sort_by_key(|float| float.z);
        floats
    }

    /// Remove a float by id.
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.floats.len();
        self.floats.retain(|float| float.id != id);
        self.floats.len() != before
    }

    /// Lay the floats of `layer` out inside `grid` and return them in draw order (lowest z
    /// first). Each float is `width` wide (clamped to the grid), `body.len() + 2` tall, and its
    /// position comes from its creation order (cascaded down-right by 3 columns and 2 rows) —
    /// raising a float changes its z, never where it sits.
    pub fn layout_layer(&mut self, layer: Layer, grid: Rect) -> Vec<(String, Rect)> {
        let mut positioned: Vec<(String, u32)> = Vec::new();
        for (index, float) in self
            .floats
            .iter_mut()
            .filter(|float| float.layer == layer)
            .enumerate()
        {
            let index = index as u16;
            let width = (grid.width * 2 / 5).clamp(24, 48).min(grid.width);
            let height = (float.body.len() as u16 + 3).clamp(4, 20).min(grid.height);
            let x = grid.x + (3 * index).min(grid.width.saturating_sub(width));
            let y = grid.y + (2 * index).min(grid.height.saturating_sub(height));
            float.rect = Rect::new(x, y, width, height);
            positioned.push((float.id.clone(), float.z));
        }
        positioned.sort_by_key(|(_, z)| *z);
        positioned
            .into_iter()
            .map(|(id, _)| {
                let rect = self
                    .floats
                    .iter()
                    .find(|float| float.id == id)
                    .map(|float| float.rect)
                    .unwrap_or_default();
                (id, rect)
            })
            .collect()
    }

    /// The float rects recorded by the last layout (for the hit list).
    pub fn rects(&self) -> Vec<(String, Layer, u32, Rect)> {
        self.floats
            .iter()
            .map(|float| (float.id.clone(), float.layer, float.z, float.rect))
            .collect()
    }
}

/// A gradient stop pair and direction (§21.16.4): a chrome row only — the top bar, a modal's
/// header row, the focused pane's title tab. Never content, never a foreground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientDir {
    Horizontal,
    Vertical,
}

/// A surface gradient token (`{ from, to, dir, max }`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gradient {
    pub from: String,
    pub to: String,
    pub dir: GradientDir,
    pub max: u16,
}

/// The ΔE threshold below which a stop pair renders flat (§21.16.4).
pub const GRADIENT_MIN_DELTA_E: f64 = 8.0;

/// The focused-tab ramp cap (§21.16.4 `focus.ring` `max = 30`).
const GRADIENT_FOCUS_MAX_CELLS: u16 = 30;

/// The maximum ramp length (cells) a gradient may span (§21.16.4 `max = 40`).
pub const GRADIENT_MAX_CELLS: u16 = 40;

impl Gradient {
    /// A gradient between two hex stops.
    pub fn new(from: &str, to: &str, dir: GradientDir, max: u16) -> Self {
        Self {
            from: from.to_string(),
            to: to.to_string(),
            dir,
            max: max.min(GRADIENT_MAX_CELLS),
        }
    }

    /// The three chrome gradients of §21.16.4 for a theme: the top bar, a modal header and the
    /// focus ring.
    pub fn bar(theme: &Theme) -> Self {
        let from = theme.hex(crate::theme::Role::Panel).unwrap_or("#000000");
        let to = theme.hex(crate::theme::Role::Bg).unwrap_or("#000000");
        Self::new(from, to, GradientDir::Horizontal, GRADIENT_MAX_CELLS)
    }

    /// The modal header row's gradient (§21.16.4): `surface.panel` → `bg`.
    pub fn modal_header(theme: &Theme) -> Self {
        let from = theme.hex(crate::theme::Role::Panel).unwrap_or("#000000");
        let to = theme.hex(crate::theme::Role::Bg).unwrap_or("#000000");
        Self::new(from, to, GradientDir::Horizontal, GRADIENT_MAX_CELLS)
    }

    /// The focused pane's title tab gradient (§21.16.4 `focus.ring`): `accent` →
    /// `accent` blended 15 % toward `bg`, at most 30 cells.
    pub fn focus_tab(theme: &Theme) -> Self {
        use crate::theme::Role;
        let accent = theme.hex(Role::Accent).unwrap_or("#b3a6ff").to_string();
        let bg = theme.hex(Role::Bg).unwrap_or("#000000").to_string();
        let to = blend_hex(&accent, &bg, 0.15).unwrap_or_else(|| accent.clone());
        Self::new(
            &accent,
            &to,
            GradientDir::Horizontal,
            GRADIENT_FOCUS_MAX_CELLS,
        )
    }

    /// Whether the ramp is invisible and therefore renders flat (ΔE < 8, by rule).
    pub fn is_flat(&self) -> bool {
        delta_e(&self.from, &self.to)
            .map(|delta| delta < GRADIENT_MIN_DELTA_E)
            .unwrap_or(true)
    }

    /// Whether this gradient is computed at all at `depth`: never in 16 colours or monochrome
    /// (the surface is its `from` token).
    pub fn computed_at(&self, depth: ColorDepth) -> bool {
        matches!(depth, ColorDepth::TrueColor | ColorDepth::Ansi256) && !self.is_flat()
    }

    /// The colour of cell `index` out of `count`, or `None` meaning "flat `from`".
    ///
    /// * truecolor: linear interpolation in RGB across at most `max` cells;
    /// * 256 colours: quantised to the nearest palette index;
    /// * 16 colours / mono: no gradient — `None`.
    pub fn cell(&self, index: usize, count: usize, depth: ColorDepth) -> Option<Color> {
        if !self.computed_at(depth) || count == 0 {
            return None;
        }
        let span = usize::from(self.max).max(1).min(count);
        let index = index.min(span - 1);
        let t = if span <= 1 {
            0.0
        } else {
            index as f32 / (span - 1) as f32
        };
        let hex = blend_hex(&self.from, &self.to, t)?;
        match depth {
            ColorDepth::TrueColor => {
                let (r, g, b) = crate::theme::hex_to_rgb(&hex)?;
                Some(Color::Rgb(r, g, b))
            }
            ColorDepth::Ansi256 => crate::palette::quantise_256(&hex).map(Color::Indexed),
            ColorDepth::Ansi16 | ColorDepth::Mono => None,
        }
    }

    /// The ramp for a row (or column) of `count` cells.
    pub fn ramp(&self, count: usize, depth: ColorDepth) -> Vec<Option<Color>> {
        (0..count)
            .map(|index| self.cell(index, count, depth))
            .collect()
    }
}

/// An approximate RGB for a `Color` (RGB directly; an `Indexed` value through the xterm cube and
/// grey ramp).
pub fn color_to_rgb(color: Color) -> Option<(u8, u8, u8)> {
    match color {
        Color::Rgb(r, g, b) => Some((r, g, b)),
        Color::Indexed(index) => Some(index_to_rgb(index)),
        _ => None,
    }
}

/// The RGB of an xterm-256 index (base 16 from the conventional xterm palette, 16–231 the cube,
/// 232–255 the grey ramp).
pub fn index_to_rgb(index: u8) -> (u8, u8, u8) {
    const BASE: [(u8, u8, u8); 16] = [
        (0, 0, 0),
        (128, 0, 0),
        (0, 128, 0),
        (128, 128, 0),
        (0, 0, 128),
        (128, 0, 128),
        (0, 128, 128),
        (192, 192, 192),
        (128, 128, 128),
        (255, 0, 0),
        (0, 255, 0),
        (255, 255, 0),
        (0, 0, 255),
        (255, 0, 255),
        (0, 255, 255),
        (255, 255, 255),
    ];
    if index < 16 {
        return BASE[usize::from(index)];
    }
    if index < 232 {
        let value = index - 16;
        let r = value / 36;
        let g = (value % 36) / 6;
        let b = value % 6;
        let level = |n: u8| if n == 0 { 0 } else { 55 + 40 * n };
        return (level(r), level(g), level(b));
    }
    let grey = 8 + 10 * (index - 232);
    (grey, grey, grey)
}

/// What a scrim does to a cell's colours: returns the new `(fg, bg)` at a depth.
///
/// * truecolor: both blended toward `bg` by `alpha`;
/// * 256 colours: the same arithmetic, then quantised to palette indices;
/// * 16 colours / mono: no arithmetic on the user's palette slots — the caller applies the
///   theme-declared dim set (`dim_role`: `text` → `muted`, borders → `bg`).
pub fn scrim_colors(
    fg: Color,
    bg: Color,
    theme_bg: &str,
    alpha: f32,
    depth: ColorDepth,
) -> (Color, Color) {
    match depth {
        ColorDepth::TrueColor => {
            let blend = |color: Color| -> Color {
                match color_to_rgb(color)
                    .and_then(|(r, g, b)| {
                        blend_hex(&format!("#{r:02x}{g:02x}{b:02x}"), theme_bg, alpha)
                    })
                    .and_then(|hex| crate::theme::hex_to_rgb(&hex))
                {
                    Some((r, g, b)) => Color::Rgb(r, g, b),
                    None => color,
                }
            };
            (blend(fg), blend(bg))
        }
        ColorDepth::Ansi256 => {
            let blend = |color: Color| -> Color {
                match color_to_rgb(color)
                    .and_then(|(r, g, b)| {
                        blend_hex(&format!("#{r:02x}{g:02x}{b:02x}"), theme_bg, alpha)
                    })
                    .and_then(|hex| crate::palette::quantise_256(&hex))
                {
                    Some(index) => Color::Indexed(index),
                    None => color,
                }
            };
            (blend(fg), blend(bg))
        }
        ColorDepth::Ansi16 | ColorDepth::Mono => (fg, bg),
    }
}

/// The theme-declared dim set for the 16-colour / mono scrim (§21.16.2): the roles map down one
/// step — `text` → `muted`, borders → `bg`.
pub fn dim_role(role: crate::theme::Role) -> crate::theme::Role {
    use crate::theme::Role;
    match role {
        Role::Text => Role::Muted,
        Role::Border | Role::BorderFocus => Role::Bg,
        other => other,
    }
}
