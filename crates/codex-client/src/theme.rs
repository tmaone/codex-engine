//! Theme tokens, colour depth degradation and the theme linter (§21.8, §21.13; D38).

use std::collections::BTreeMap;

/// A colour after the depth degrade (§21.8): the terminal's own (`Reset`), a truecolour triplet
/// or an ANSI-256 index. The plain form keeps the theme table free of a terminal dependency —
/// the workspace maps it to `ratatui::style::Color` at the drawing edge (`paint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    /// The terminal's own colour (`Color::Reset`).
    Reset,
    /// Truecolor `(r, g, b)`.
    Rgb(u8, u8, u8),
    /// An ANSI-256 index.
    Indexed(u8),
}

/// A semantic colour role (§21.8 `[ui]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    Bg,
    Panel,
    Border,
    BorderFocus,
    Text,
    Muted,
    Accent,
    Ok,
    Warn,
    Err,
    Info,
    Selection,
    Cursor,
}

impl Role {
    /// All roles, in the order of the theme file.
    pub const ALL: [Role; 13] = [
        Role::Bg,
        Role::Panel,
        Role::Border,
        Role::BorderFocus,
        Role::Text,
        Role::Muted,
        Role::Accent,
        Role::Ok,
        Role::Warn,
        Role::Err,
        Role::Info,
        Role::Selection,
        Role::Cursor,
    ];

    /// The token name in a theme file.
    pub const fn name(self) -> &'static str {
        match self {
            Role::Bg => "bg",
            Role::Panel => "panel",
            Role::Border => "border",
            Role::BorderFocus => "border_focus",
            Role::Text => "text",
            Role::Muted => "muted",
            Role::Accent => "accent",
            Role::Ok => "ok",
            Role::Warn => "warn",
            Role::Err => "err",
            Role::Info => "info",
            Role::Selection => "selection",
            Role::Cursor => "cursor",
        }
    }
}

/// The glyph tokens (§21.13.2; ASCII-safe defaults in `ascii`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glyphs {
    /// Focus marker in a pane header (never colour alone, W6).
    pub focus: &'static str,
    pub ok: &'static str,
    pub warn: &'static str,
    pub err: &'static str,
    pub stale: &'static str,
    /// State glyphs of the bottom bar (§21.7).
    pub idle: &'static str,
    pub running: &'static str,
    pub evaluating: &'static str,
    pub attention: &'static str,
}

impl Glyphs {
    /// The Unicode tier (default).
    pub const UNICODE: Glyphs = Glyphs {
        focus: "●",
        ok: "✔",
        warn: "⚠",
        err: "✖",
        stale: "◌",
        idle: "●",
        running: "⠋",
        evaluating: "⌛",
        attention: "⚠",
    };

    /// The ASCII fallback tier (`*`, `v`, `!`, `x`, `o` …).
    pub const ASCII: Glyphs = Glyphs {
        focus: "*",
        ok: "v",
        warn: "!",
        err: "x",
        stale: "o",
        idle: ".",
        running: "|",
        evaluating: "~",
        attention: "!",
    };
}

/// How many colours the terminal can show (§21.8 detect).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorDepth {
    TrueColor,
    Ansi256,
    Ansi16,
    Mono,
}

impl ColorDepth {
    /// Detect from the environment: `NO_COLOR` (non-empty) → mono; `COLORTERM`
    /// `truecolor`/`24bit` → truecolor; `TERM` containing `256color` → 256; else 16.
    pub fn detect(colorterm: Option<&str>, term: Option<&str>, no_color: bool) -> Self {
        if no_color {
            return ColorDepth::Mono;
        }
        if matches!(colorterm, Some("truecolor") | Some("24bit")) {
            return ColorDepth::TrueColor;
        }
        if term.is_some_and(|term| term.contains("256color")) {
            return ColorDepth::Ansi256;
        }
        ColorDepth::Ansi16
    }

    /// The name used in records and tests.
    pub const fn name(self) -> &'static str {
        match self {
            ColorDepth::TrueColor => "truecolor",
            ColorDepth::Ansi256 => "ansi256",
            ColorDepth::Ansi16 => "ansi16",
            ColorDepth::Mono => "mono",
        }
    }
}

/// A theme: semantic tokens (hex strings in the file) plus glyphs and the 16-colour role map
/// (ANSI slots are the user's palette, so the map is part of the theme).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    /// The theme's name (`catppuccin-mocha`, `gruvbox-dark`, `terminal`, `mono`).
    pub name: String,
    /// The attribution line (a ported palette keeps its licence and author).
    pub attribution: String,
    /// The hex colours per role; `None` means the terminal's own colour (`Color::Reset`).
    pub colors: BTreeMap<Role, Option<String>>,
    /// The 16-colour role map (role → ANSI slot 0–15).
    pub role16: BTreeMap<Role, u8>,
    /// Glyph tier.
    pub glyphs: Glyphs,
    /// Whether the glyphs are the ASCII fallback tier.
    pub ascii_glyphs: bool,
}

impl Theme {
    /// A theme from a name → colour table (hex strings) and the 16-colour map.
    pub fn new(
        name: &str,
        attribution: &str,
        colors: &[(Role, &str)],
        role16: &[(Role, u8)],
    ) -> Self {
        let mut map = BTreeMap::new();
        for role in Role::ALL {
            map.insert(role, None);
        }
        for (role, hex) in colors {
            map.insert(*role, Some((*hex).to_string()));
        }
        let mut r16 = BTreeMap::new();
        for (role, slot) in role16 {
            r16.insert(*role, *slot);
        }
        Self {
            name: name.to_string(),
            attribution: attribution.to_string(),
            colors: map,
            role16: r16,
            glyphs: Glyphs::UNICODE,
            ascii_glyphs: false,
        }
    }

    /// Switch the glyph tier to ASCII (`--ascii` / no UTF-8 locale).
    pub fn with_ascii_glyphs(mut self) -> Self {
        self.glyphs = Glyphs::ASCII;
        self.ascii_glyphs = true;
        self
    }

    /// A built-in theme by name: the 25 curated built-ins (`vesper`, `kanagawa-wave`, `nord`,
    /// `tokyo-night-night`, `tron-legacy`, … — each a port with attribution),
    /// `terminal` (the terminal's own colours when no palette was read) and `mono` (`NO_COLOR`).
    pub fn builtin(name: &str) -> Option<Self> {
        match name {
            "catppuccin-mocha" => Some(Themes::catppuccin_mocha()),
            "gruvbox-dark" => Some(Themes::gruvbox_dark()),
            "terminal" => Some(Themes::terminal()),
            "mono" => Some(Themes::mono()),
            other => Themes::curated(other),
        }
    }

    /// Whether the theme passes every role to the terminal untouched (`terminal` without a read
    /// palette, and `mono`).
    pub fn is_passthrough(&self) -> bool {
        self.name == "mono"
            || (self.name == "terminal" && self.colors.values().all(|value| value.is_none()))
    }

    /// The hex colour of a role, when the theme sets a real colour.
    pub fn hex(&self, role: Role) -> Option<&str> {
        self.colors.get(&role).and_then(|value| value.as_deref())
    }

    /// The ratatui colour for a role at a depth (§21.8 degrade).
    pub fn color(&self, role: Role, depth: ColorDepth) -> Color {
        if depth == ColorDepth::Mono || self.is_passthrough() {
            return Color::Reset;
        }
        match depth {
            ColorDepth::TrueColor => self
                .hex(role)
                .and_then(hex_to_rgb)
                .map(|(r, g, b)| Color::Rgb(r, g, b))
                .unwrap_or(Color::Reset),
            ColorDepth::Ansi256 => self
                .hex(role)
                .and_then(hex_to_rgb)
                .map(|(r, g, b)| Color::Indexed(rgb_to_ansi256(r, g, b)))
                .unwrap_or(Color::Reset),
            ColorDepth::Ansi16 => self
                .role16
                .get(&role)
                .map(|slot| Color::Indexed(*slot))
                .unwrap_or(Color::Reset),
            ColorDepth::Mono => Color::Reset,
        }
    }

    /// WCAG contrast of a role against a background role (2.1: 4.5 body, 3.0 large/borders).
    pub fn contrast(&self, fg: Role, bg: Role) -> Option<f64> {
        let (r1, g1, b1) = hex_to_rgb(self.hex(fg)?)?;
        let (r2, g2, b2) = hex_to_rgb(self.hex(bg)?)?;
        Some(contrast_ratio((r1, g1, b1), (r2, g2, b2)))
    }

    /// The theme linter (§21.8): every body role against `bg` and `panel` at WCAG AA (4.5),
    /// borders at 3.0. Returns the findings (empty = pass).
    pub fn lint(&self) -> Vec<String> {
        if self.is_passthrough() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for role in [
            Role::Text,
            Role::Muted,
            Role::Accent,
            Role::Ok,
            Role::Warn,
            Role::Err,
            Role::Info,
        ] {
            for bg in [Role::Bg, Role::Panel] {
                if let Some(ratio) = self.contrast(role, bg)
                    && ratio < 4.5
                {
                    out.push(format!(
                        "{} on {} is {ratio:.2}:1 (AA body needs 4.5:1)",
                        role.name(),
                        bg.name()
                    ));
                }
            }
        }
        for role in [Role::Border, Role::BorderFocus] {
            if let Some(ratio) = self.contrast(role, Role::Bg)
                && ratio < 3.0
            {
                out.push(format!(
                    "{} on bg is {ratio:.2}:1 (UI borders need 3.0:1)",
                    role.name()
                ));
            }
        }
        out
    }
}

/// The built-in themes.
#[derive(Debug, Clone, Copy)]
pub struct Themes;

impl Themes {
    /// Catppuccin Mocha (port; palette by catppuccin/catppuccin, MIT).
    pub fn catppuccin_mocha() -> Theme {
        Theme::new(
            "catppuccin-mocha",
            "port of catppuccin/catppuccin (MIT)",
            &[
                (Role::Bg, "#1e1e2e"),
                (Role::Panel, "#181825"),
                (Role::Border, "#6c7086"),
                (Role::BorderFocus, "#89b4fa"),
                (Role::Text, "#cdd6f4"),
                (Role::Muted, "#9399b2"),
                (Role::Accent, "#89b4fa"),
                (Role::Ok, "#a6e3a1"),
                (Role::Warn, "#f9e2af"),
                (Role::Err, "#f7a6ba"),
                (Role::Info, "#89dceb"),
                (Role::Selection, "#313244"),
                (Role::Cursor, "#f5e0dc"),
            ],
            &[
                (Role::Bg, 0),
                (Role::Panel, 0),
                (Role::Border, 8),
                (Role::BorderFocus, 12),
                (Role::Text, 15),
                (Role::Muted, 8),
                (Role::Accent, 12),
                (Role::Ok, 10),
                (Role::Warn, 11),
                (Role::Err, 9),
                (Role::Info, 14),
                (Role::Selection, 8),
                (Role::Cursor, 15),
            ],
        )
    }

    /// Gruvbox Dark (port; palette by morhetz/gruvbox, MIT).
    pub fn gruvbox_dark() -> Theme {
        Theme::new(
            "gruvbox-dark",
            "port of morhetz/gruvbox (MIT)",
            &[
                (Role::Bg, "#282828"),
                (Role::Panel, "#32302f"),
                (Role::Border, "#7c6f64"),
                (Role::BorderFocus, "#fabd2f"),
                (Role::Text, "#ebdbb2"),
                (Role::Muted, "#a89984"),
                (Role::Accent, "#83a598"),
                (Role::Ok, "#b8bb26"),
                (Role::Warn, "#fabd2f"),
                (Role::Err, "#ff7a66"),
                (Role::Info, "#8ec07c"),
                (Role::Selection, "#504945"),
                (Role::Cursor, "#ebdbb2"),
            ],
            &[
                (Role::Bg, 0),
                (Role::Panel, 0),
                (Role::Border, 8),
                (Role::BorderFocus, 11),
                (Role::Text, 15),
                (Role::Muted, 8),
                (Role::Accent, 14),
                (Role::Ok, 10),
                (Role::Warn, 11),
                (Role::Err, 9),
                (Role::Info, 14),
                (Role::Selection, 8),
                (Role::Cursor, 15),
            ],
        )
    }

    /// The bench-derived curated palettes (the 25-theme set minus the two hand-tuned themes),
    /// role-derived and WCAG-clamped by `theme_from_palette`.
    fn curated(id: &str) -> Option<Theme> {
        let data = crate::themes_data::CURATED
            .iter()
            .find(|entry| entry.id == id)?;
        Some(crate::palette::theme_from_palette(
            data.id,
            data.attribution,
            data.bg,
            data.fg,
            &data.ansi,
        ))
    }

    /// The 25 curated built-in ids (§21.18.3; R91, D59), in the order the table lists them.
    pub const CURATED_IDS: [&'static str; 25] = [
        "vesper",
        "kanagawa-wave",
        "flexoki-light",
        "flexoki-dark",
        "synthwave-84",
        "rose-pine",
        "everforest-dark",
        "catppuccin-mocha",
        "synthwave-everything",
        "gruvbox-dark",
        "rose-pine-moon",
        "rose-pine-dawn",
        "oxocarbon",
        "tron-legacy",
        "gruvbox-light",
        "catppuccin-latte",
        "cyberpunk",
        "nord",
        "kanagawa-lotus",
        "neon",
        "tokyo-night-night",
        "tokyo-night-day",
        "everforest-light",
        "solarized-dark",
        "one-dark",
    ];

    /// Every built-in theme: the 25 curated palettes, then `terminal` and `mono`.
    pub fn all() -> Vec<Theme> {
        let mut themes: Vec<Theme> = Self::CURATED_IDS
            .iter()
            .filter_map(|id| Theme::builtin(id))
            .collect();
        themes.push(Self::terminal());
        themes.push(Self::mono());
        themes
    }

    /// `terminal`: the terminal's own palette (every role resets).
    pub fn terminal() -> Theme {
        Theme::new("terminal", "the terminal's own palette", &[], &[])
    }

    /// `mono`: the monochrome theme for `NO_COLOR` — meaning survives by glyph and weight.
    pub fn mono() -> Theme {
        Theme::new("mono", "monochrome (NO_COLOR)", &[], &[])
    }
}

/// Parse `#rrggbb` into RGB.
pub fn hex_to_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let text = hex.strip_prefix('#').unwrap_or(hex);
    if text.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&text[0..2], 16).ok()?;
    let g = u8::from_str_radix(&text[2..4], 16).ok()?;
    let b = u8::from_str_radix(&text[4..6], 16).ok()?;
    Some((r, g, b))
}

/// Nearest xterm-256 index for an RGB colour (the 6×6×6 cube or the grey ramp).
pub fn rgb_to_ansi256(r: u8, g: u8, b: u8) -> u8 {
    let to_cube = |value: u8| -> u8 {
        if value < 48 {
            0
        } else if value < 115 {
            1
        } else {
            ((u16::from(value) - 35) / 40).min(5) as u8
        }
    };
    let (cr, cg, cb) = (to_cube(r), to_cube(g), to_cube(b));
    let cube_index = 16 + 36 * cr + 6 * cg + cb;
    let cube = |slot: u8| -> u8 {
        match slot {
            0 => 0,
            n => 55 + 40 * n,
        }
    };
    let cube_dist = |r: u8, g: u8, b: u8| -> i32 {
        let dr = i32::from(r) - i32::from(cube(cr));
        let dg = i32::from(g) - i32::from(cube(cg));
        let db = i32::from(b) - i32::from(cube(cb));
        dr * dr + dg * dg + db * db
    };
    // grey ramp: 232..255, 8 + 10*i
    let average = ((i32::from(r) + i32::from(g) + i32::from(b)) / 3) as u8;
    if average < 8 {
        16
    } else {
        let step = ((i32::from(average) - 8) / 10).min(23) as u8;
        let grey_value = 8 + 10 * step;
        let dr = i32::from(r) - i32::from(grey_value);
        let dg = i32::from(g) - i32::from(grey_value);
        let db = i32::from(b) - i32::from(grey_value);
        let grey_dist = dr * dr + dg * dg + db * db;
        if grey_dist < cube_dist(r, g, b) {
            232 + step
        } else {
            cube_index
        }
    }
}

/// WCAG 2.1 relative luminance of an RGB colour.
pub fn luminance(rgb: (u8, u8, u8)) -> f64 {
    let channel = |value: u8| -> f64 {
        let c = f64::from(value) / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(rgb.0) + 0.7152 * channel(rgb.1) + 0.0722 * channel(rgb.2)
}

/// WCAG contrast ratio between two RGB colours.
pub fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let la = luminance(a);
    let lb = luminance(b);
    let (light, dark) = if la >= lb { (la, lb) } else { (lb, la) };
    (light + 0.05) / (dark + 0.05)
}
