//! Glyph and border tokens (§21.13; C30, C31, C37, C38, C41; D48, D55): three glyph tiers
//! (`nerd` generated-free subset not shipped here, `unicode`, `ascii`), the border families and
//! the token → family table, braille spinners and the hairline ramps.

use ratatui::symbols::border;

/// The glyph tier of a screen (§21.13.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlyphProfile {
    /// Box, block and braille characters — the default.
    Unicode,
    /// The last resort: every glyph and every border family maps to ASCII.
    Ascii,
}

impl GlyphProfile {
    /// From the theme's ASCII flag.
    pub fn from_ascii(ascii: bool) -> Self {
        if ascii {
            GlyphProfile::Ascii
        } else {
            GlyphProfile::Unicode
        }
    }

    /// The profile name.
    pub fn name(self) -> &'static str {
        match self {
            GlyphProfile::Unicode => "unicode",
            GlyphProfile::Ascii => "ascii",
        }
    }

    /// The pane focus marker (`●` / `*`).
    pub fn focus(self) -> &'static str {
        match self {
            GlyphProfile::Unicode => "●",
            GlyphProfile::Ascii => "*",
        }
    }

    /// The row cursor (`▸` / `>`).
    pub fn select(self) -> &'static str {
        match self {
            GlyphProfile::Unicode => "▸",
            GlyphProfile::Ascii => ">",
        }
    }

    /// The prompt input marker (`›` / `>`).
    pub fn input(self) -> &'static str {
        match self {
            GlyphProfile::Unicode => "›",
            GlyphProfile::Ascii => ">",
        }
    }

    /// The state glyphs: ok, warn, err, running, evaluating, skipped, attention.
    pub fn state_ok(self) -> &'static str {
        match self {
            GlyphProfile::Unicode => "✓",
            GlyphProfile::Ascii => "+",
        }
    }

    pub fn state_warn(self) -> &'static str {
        match self {
            GlyphProfile::Unicode => "!",
            GlyphProfile::Ascii => "!",
        }
    }

    pub fn state_err(self) -> &'static str {
        match self {
            GlyphProfile::Unicode => "✕",
            GlyphProfile::Ascii => "x",
        }
    }

    pub fn state_running(self) -> &'static str {
        match self {
            GlyphProfile::Unicode => "●",
            GlyphProfile::Ascii => ">",
        }
    }

    pub fn state_skipped(self) -> &'static str {
        match self {
            GlyphProfile::Unicode => "◇",
            GlyphProfile::Ascii => "o",
        }
    }

    /// The evaluating mark (§21.13.2: `evaluating ⠿` / blocks `◌` / ascii `@`).
    pub fn state_evaluating(self) -> &'static str {
        match self {
            GlyphProfile::Unicode => "⠿",
            GlyphProfile::Ascii => "@",
        }
    }

    /// The braille spinner frames (§21.13: `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`); ASCII is a 4-frame `|/-\`.
    pub fn spinner(self, tick: usize) -> &'static str {
        match self {
            GlyphProfile::Unicode => {
                const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
                FRAMES[tick % FRAMES.len()]
            }
            GlyphProfile::Ascii => {
                const FRAMES: [&str; 4] = ["|", "/", "-", "\\"];
                FRAMES[tick % FRAMES.len()]
            }
        }
    }

    /// The horizontal rule glyph (`─` / `-`).
    pub fn rule(self) -> &'static str {
        match self {
            GlyphProfile::Unicode => "─",
            GlyphProfile::Ascii => "-",
        }
    }

    /// The provisional rule (`┄` / `~`).
    pub fn provisional(self) -> &'static str {
        match self {
            GlyphProfile::Unicode => "┄",
            GlyphProfile::Ascii => "~",
        }
    }

    /// The hairline progress fill ramp `▏▎▍▌▋▊▉█` and the track `░`; ASCII `_.-` track `-`.
    pub fn hairline(self) -> &'static [char] {
        match self {
            GlyphProfile::Unicode => &['▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'],
            GlyphProfile::Ascii => &['_', ':', '-', '=', '+', '*', '#', '#'],
        }
    }

    /// The block ramp `▁▂▃▄▅▆▇█` used by the `blocks` sparkline profile; ASCII uses digits.
    pub fn blocks(self) -> &'static [char] {
        match self {
            GlyphProfile::Unicode => &['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'],
            GlyphProfile::Ascii => &['_', '.', ':', '-', '=', '+', '*', '#'],
        }
    }

    /// The gauge track glyph.
    pub fn track(self) -> char {
        match self {
            GlyphProfile::Unicode => '░',
            GlyphProfile::Ascii => '-',
        }
    }
}

/// The border families (§21.13.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderFamily {
    /// `╭ ╮ ╰ ╯` with `─ │` — widgets, popups, the find input.
    Rounded,
    /// `╭ ╮ ╰ ╯` with heavy edges — the focused pane's frame.
    RoundHeavy,
    /// `╔ ╗ ╚ ╝` with `═ ║` — modals, confirmations.
    Double,
    /// `┌ ┐ └ ┘` with `─ │`.
    Plain,
    /// `┏ ┓ ┗ ┛` with `━ ┃`.
    Heavy,
    /// Quadrant blocks — notifications, the job badge.
    Block,
    /// `┌ ┐ └ ┘` with `╌` edges — previews and drop targets.
    Dashed,
    /// `+ + + +` with `- |` — the ASCII profile (every family maps to it).
    Ascii,
}

impl BorderFamily {
    /// The ratatui border set for this family (the ASCII family replaces every glyph).
    pub fn set(self) -> border::Set<'static> {
        match self {
            BorderFamily::Rounded => border::Set {
                top_left: "╭",
                top_right: "╮",
                bottom_left: "╰",
                bottom_right: "╯",
                vertical_left: "│",
                vertical_right: "│",
                horizontal_top: "─",
                horizontal_bottom: "─",
            },
            BorderFamily::RoundHeavy => border::Set {
                top_left: "╭",
                top_right: "╮",
                bottom_left: "╰",
                bottom_right: "╯",
                vertical_left: "┃",
                vertical_right: "┃",
                horizontal_top: "━",
                horizontal_bottom: "━",
            },
            BorderFamily::Double => border::Set {
                top_left: "╔",
                top_right: "╗",
                bottom_left: "╚",
                bottom_right: "╝",
                vertical_left: "║",
                vertical_right: "║",
                horizontal_top: "═",
                horizontal_bottom: "═",
            },
            BorderFamily::Plain => border::Set {
                top_left: "┌",
                top_right: "┐",
                bottom_left: "└",
                bottom_right: "┘",
                vertical_left: "│",
                vertical_right: "│",
                horizontal_top: "─",
                horizontal_bottom: "─",
            },
            BorderFamily::Heavy => border::Set {
                top_left: "┏",
                top_right: "┓",
                bottom_left: "┗",
                bottom_right: "┛",
                vertical_left: "┃",
                vertical_right: "┃",
                horizontal_top: "━",
                horizontal_bottom: "━",
            },
            BorderFamily::Block => border::Set {
                top_left: "▗",
                top_right: "▖",
                bottom_left: "▝",
                bottom_right: "▘",
                vertical_left: "▐",
                vertical_right: "▌",
                horizontal_top: "▄",
                horizontal_bottom: "▀",
            },
            BorderFamily::Dashed => border::Set {
                top_left: "┌",
                top_right: "┐",
                bottom_left: "└",
                bottom_right: "┘",
                vertical_left: "╌",
                vertical_right: "╌",
                horizontal_top: "╌",
                horizontal_bottom: "╌",
            },
            BorderFamily::Ascii => border::Set {
                top_left: "+",
                top_right: "+",
                bottom_left: "+",
                bottom_right: "+",
                vertical_left: "|",
                vertical_right: "|",
                horizontal_top: "-",
                horizontal_bottom: "-",
            },
        }
    }

    /// The family for a profile: ASCII replaces every family (§21.13.1).
    pub fn for_profile(self, profile: GlyphProfile) -> BorderFamily {
        match profile {
            GlyphProfile::Ascii => BorderFamily::Ascii,
            GlyphProfile::Unicode => self,
        }
    }
}

/// The border tokens (§21.13.1) and their default families.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderToken {
    Widget,
    Focus,
    Modal,
    Popup,
    Notify,
    Rule,
    Dashed,
}

impl BorderToken {
    /// The token name as written in a theme (`border.focus`).
    pub fn name(self) -> &'static str {
        match self {
            BorderToken::Widget => "border.widget",
            BorderToken::Focus => "border.focus",
            BorderToken::Modal => "border.modal",
            BorderToken::Popup => "border.popup",
            BorderToken::Notify => "border.notify",
            BorderToken::Rule => "border.rule",
            BorderToken::Dashed => "border.dashed",
        }
    }

    /// The default family of the token (§21.13.1 table).
    pub fn default_family(self) -> BorderFamily {
        match self {
            BorderToken::Widget | BorderToken::Popup | BorderToken::Notify => BorderFamily::Rounded,
            BorderToken::Focus => BorderFamily::RoundHeavy,
            BorderToken::Modal => BorderFamily::Double,
            BorderToken::Rule => BorderFamily::Plain,
            BorderToken::Dashed => BorderFamily::Dashed,
        }
    }

    /// The border set a screen draws for this token in a profile.
    pub fn set(self, profile: GlyphProfile) -> border::Set<'static> {
        self.default_family().for_profile(profile).set()
    }
}

/// Fold the UI's non-ASCII punctuation into ASCII for the ASCII tier (`·` → `|`, `—` → `-`,
/// `…` → `.`, `▸` → `>`); any remaining non-ASCII character becomes `?`. Data text that is
/// genuinely Unicode (a user's words) is only folded where the tier promises ASCII chrome.
pub fn fold_ascii(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '·' => '|',
            '—' => '-',
            '…' => '.',
            '▸' => '>',
            '●' => '*',
            '░' => '-',
            ch if ch.is_ascii() => ch,
            _ => '?',
        })
        .collect()
}
