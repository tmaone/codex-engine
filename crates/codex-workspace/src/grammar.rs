//! The glyph grammar and its safety bans (§21.13.1–§21.13.3; R92, R93).
//!
//! One meaning table governs every surface: a datum with a kind or state is drawn with the one
//! glyph the table gives it (`GRAMMAR`), and the three profiles differ only in the glyph a row
//! names (`unicode`, `blocks`, `ascii`). The safety bans are a denylist of codepoints that break
//! a terminal grid — emoji presentation ranges, ZWJ sequences, variation selectors, enclosed
//! alphanumerics, private-use icons — and every grammar glyph must be a single codepoint outside
//! them (`audit()`).

use crate::glyph_tier::GlyphTier;

/// One row of the single meaning table (§21.13.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrammarRow {
    /// The meaning (a datum kind or state).
    pub meaning: &'static str,
    /// The default (`unicode`) glyph(s).
    pub unicode: &'static str,
    /// The `blocks` glyph(s) — braille replaced by block elements.
    pub blocks: &'static str,
    /// The ASCII fallback.
    pub ascii: &'static str,
}

/// The single meaning table (§21.13.2): a glyph for every datum with a kind or state (R92).
pub const GRAMMAR: &[GrammarRow] = &[
    GrammarRow {
        meaning: "collapsed",
        unicode: "›",
        blocks: "›",
        ascii: ">",
    },
    GrammarRow {
        meaning: "expanded",
        unicode: "v",
        blocks: "v",
        ascii: "v",
    },
    GrammarRow {
        meaning: "directory",
        unicode: "●",
        blocks: "●",
        ascii: "d",
    },
    GrammarRow {
        meaning: "file",
        unicode: "○",
        blocks: "○",
        ascii: "f",
    },
    GrammarRow {
        meaning: "graph location",
        unicode: "▦",
        blocks: "▦",
        ascii: "g",
    },
    GrammarRow {
        meaning: "fs location",
        unicode: "▸",
        blocks: "▸",
        ascii: "f",
    },
    GrammarRow {
        meaning: "symlink",
        unicode: "→",
        blocks: "→",
        ascii: "->",
    },
    GrammarRow {
        meaning: "clean",
        unicode: "✓",
        blocks: "✓",
        ascii: "+",
    },
    GrammarRow {
        meaning: "modified",
        unicode: "●",
        blocks: "●",
        ascii: "!",
    },
    GrammarRow {
        meaning: "untracked",
        unicode: "?",
        blocks: "?",
        ascii: "?",
    },
    GrammarRow {
        meaning: "ahead",
        unicode: "↑",
        blocks: "↑",
        ascii: "+",
    },
    GrammarRow {
        meaning: "behind",
        unicode: "↓",
        blocks: "↓",
        ascii: "-",
    },
    GrammarRow {
        meaning: "stash",
        unicode: "*",
        blocks: "*",
        ascii: "*",
    },
    GrammarRow {
        meaning: "idle",
        unicode: "·",
        blocks: "·",
        ascii: ".",
    },
    GrammarRow {
        meaning: "running",
        unicode: "●",
        blocks: "●",
        ascii: ">",
    },
    GrammarRow {
        meaning: "evaluating",
        unicode: "⠿",
        blocks: "◌",
        ascii: "@",
    },
    GrammarRow {
        meaning: "ok",
        unicode: "✓",
        blocks: "✓",
        ascii: "+",
    },
    GrammarRow {
        meaning: "warn",
        unicode: "!",
        blocks: "!",
        ascii: "!",
    },
    GrammarRow {
        meaning: "error",
        unicode: "✕",
        blocks: "✕",
        ascii: "x",
    },
    GrammarRow {
        meaning: "stale",
        unicode: "◌",
        blocks: "◌",
        ascii: "o",
    },
    GrammarRow {
        meaning: "partial",
        unicode: "…",
        blocks: "…",
        ascii: ".",
    },
    GrammarRow {
        meaning: "unmanaged",
        unicode: "◇",
        blocks: "◇",
        ascii: "o",
    },
    GrammarRow {
        meaning: "pinned",
        unicode: "◆",
        blocks: "◆",
        ascii: "!",
    },
    GrammarRow {
        meaning: "scroll up",
        unicode: "▲",
        blocks: "▲",
        ascii: "^",
    },
    GrammarRow {
        meaning: "scroll down",
        unicode: "▼",
        blocks: "▼",
        ascii: "v",
    },
    GrammarRow {
        meaning: "scroll thumb",
        unicode: "▐",
        blocks: "▐",
        ascii: "#",
    },
    GrammarRow {
        meaning: "spinner",
        unicode: "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏",
        blocks: "▘▀▝▐▗▄▖▌",
        ascii: "|/-\\",
    },
    GrammarRow {
        meaning: "sparkline",
        unicode: "⣀⣤⣶⣿",
        blocks: "▁▃▅▇",
        ascii: "_.-=+*#@",
    },
    GrammarRow {
        meaning: "progress fill",
        unicode: "▏▎▍▌▋▊▉█",
        blocks: "▏▎▍▌▋▊▉█",
        ascii: "#",
    },
    GrammarRow {
        meaning: "progress track",
        unicode: "░",
        blocks: "░",
        ascii: ".",
    },
    GrammarRow {
        meaning: "tree branch",
        unicode: "├─└─│",
        blocks: "├─└─│",
        ascii: "|-`-|",
    },
    GrammarRow {
        meaning: "session",
        unicode: "≡",
        blocks: "≡",
        ascii: "=",
    },
    GrammarRow {
        meaning: "job root",
        unicode: "◆",
        blocks: "◆",
        ascii: "*",
    },
    GrammarRow {
        meaning: "prompt chevron",
        unicode: "❯",
        blocks: "❯",
        ascii: ">",
    },
    GrammarRow {
        meaning: "provisional",
        unicode: "┄",
        blocks: "┄",
        ascii: "~",
    },
    GrammarRow {
        meaning: "drop",
        unicode: "╌",
        blocks: "╌",
        ascii: "~",
    },
    GrammarRow {
        meaning: "separator",
        unicode: "·—…",
        blocks: "·—…",
        ascii: "-",
    },
    GrammarRow {
        meaning: "key hints (Mac)",
        unicode: "⌘⌥⌫⏎",
        blocks: "⌘⌥⌫⏎",
        ascii: "Cmd Opt BS Ret",
    },
];

/// The table row for `meaning`.
pub fn grammar_row(meaning: &str) -> Option<&'static GrammarRow> {
    GRAMMAR.iter().find(|row| row.meaning == meaning)
}

/// The glyph(s) for `meaning` at a tier: `ascii` for the ASCII tier, `blocks` for blocks-only,
/// otherwise `unicode`.
pub fn glyph_for(meaning: &str, tier: GlyphTier) -> Option<&'static str> {
    let row = grammar_row(meaning)?;
    Some(match tier {
        GlyphTier::Nerd | GlyphTier::Unicode => row.unicode,
        GlyphTier::Ascii => row.ascii,
    })
}

/// One safety ban: a codepoint range and why it is banned (§21.13.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ban {
    /// The banned range, inclusive `(start, end)`.
    pub range: (u32, u32),
    /// Why it is banned.
    pub reason: &'static str,
}

/// The safety bans (§21.13.1): no emoji presentation, no joining sequences, no ambiguous-width
/// enclosed alphanumerics, no private-use icons.
pub const BANS: &[Ban] = &[
    Ban {
        range: (0x200D, 0x200D),
        reason: "zero-width joiner (a ZWJ sequence is several codepoints)",
    },
    Ban {
        range: (0xFE0F, 0xFE0F),
        reason: "variation selector-16 (emoji presentation of a text character)",
    },
    Ban {
        range: (0xFE0E, 0xFE0E),
        reason: "variation selector-15 (text presentation of an emoji)",
    },
    Ban {
        range: (0x20E3, 0x20E3),
        reason: "combining keycap (a keycap is a sequence)",
    },
    Ban {
        range: (0xE000, 0xF8FF),
        reason: "private use area (powerline, Nerd Font PUA — width is font-dependent)",
    },
    Ban {
        range: (0xF0000, 0xFFFFD),
        reason: "private use area, plane 15",
    },
    Ban {
        range: (0x1F1E6, 0x1F1FF),
        reason: "regional indicator (a flag is a pair of codepoints)",
    },
    Ban {
        range: (0x1F3FB, 0x1F3FF),
        reason: "skin-tone modifier",
    },
    Ban {
        range: (0x1F300, 0x1FAFF),
        reason: "emoji presentation range (standalone emoji)",
    },
    Ban {
        range: (0x231A, 0x231B),
        reason: "emoji presentation by default (⌚⌛)",
    },
    Ban {
        range: (0x23E9, 0x23F3),
        reason: "emoji presentation by default (⏩…⏳, ⏰)",
    },
    Ban {
        range: (0x23F8, 0x23FA),
        reason: "emoji presentation by default (⏸⏹⏺)",
    },
    Ban {
        range: (0x25AA, 0x25AB),
        reason: "text-default-to-emoji (▪▫ rendered as emoji by some terminals)",
    },
    Ban {
        range: (0x25FD, 0x25FE),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2614, 0x2615),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2648, 0x2653),
        reason: "emoji presentation by default (zodiac)",
    },
    Ban {
        range: (0x267F, 0x267F),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2693, 0x2693),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2699, 0x2699),
        reason: "emoji-adjacent (⚙ avoided; often drawn wide)",
    },
    Ban {
        range: (0x269B, 0x269C),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x26A0, 0x26A1),
        reason: "emoji-adjacent (⚠ ⚡ avoided; ⚠ is drawn as emoji on macOS)",
    },
    Ban {
        range: (0x26AA, 0x26AB),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x26BD, 0x26BE),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x26C4, 0x26C5),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x26CE, 0x26CE),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x26D4, 0x26D4),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x26EA, 0x26EA),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x26F2, 0x26F3),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x26F5, 0x26F5),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x26FA, 0x26FA),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x26FD, 0x26FD),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2705, 0x2705),
        reason: "emoji presentation by default (✅)",
    },
    Ban {
        range: (0x270A, 0x270B),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2728, 0x2728),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x274C, 0x274C),
        reason: "emoji presentation by default (❌)",
    },
    Ban {
        range: (0x274E, 0x274E),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2753, 0x2755),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2757, 0x2757),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2795, 0x2797),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x27B0, 0x27B0),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x27BF, 0x27BF),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2B1B, 0x2B1C),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2B50, 0x2B50),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2B55, 0x2B55),
        reason: "emoji presentation by default",
    },
    Ban {
        range: (0x2460, 0x2473),
        reason: "enclosed alphanumerics (ambiguous width ①…⑳)",
    },
    Ban {
        range: (0x2160, 0x217F),
        reason: "roman numerals (ambiguous width Ⅰ…ⅿ)",
    },
    Ban {
        range: (0x2194, 0x2195),
        reason: "text-default-to-emoji arrows (↔↕)",
    },
    Ban {
        range: (0x2196, 0x2199),
        reason: "text-default-to-emoji arrows (↖↗↘↙)",
    },
    Ban {
        range: (0x21A9, 0x21AA),
        reason: "text-default-to-emoji arrows (↩↪)",
    },
];

/// The reason `c` is banned, if it is.
pub fn ban_reason(c: char) -> Option<&'static str> {
    let code = c as u32;
    BANS.iter()
        .find(|ban| code >= ban.range.0 && code <= ban.range.1)
        .map(|ban| ban.reason)
}

/// Whether `c` is on the safety denylist.
pub fn is_banned(c: char) -> bool {
    ban_reason(c).is_some()
}

/// Every banned character in `text`, with its reason.
pub fn violations(text: &str) -> Vec<(char, &'static str)> {
    text.chars()
        .filter_map(|c| ban_reason(c).map(|reason| (c, reason)))
        .collect()
}

/// Whether `text` is drawn as exactly one codepoint (the single-codepoint glyph rule — no
/// sequences, no combining marks, no variation selectors).
pub fn one_codepoint(text: &str) -> bool {
    let mut chars = text.chars();
    matches!((chars.next(), chars.next()), (Some(_), None))
}

/// The audit result of a tier's grammar: the violations found in every glyph of that tier, and
/// any glyph that is not exactly one codepoint.
pub fn audit(tier: GlyphTier) -> Vec<String> {
    let mut findings = Vec::new();
    for row in GRAMMAR {
        let glyph = match tier {
            GlyphTier::Nerd | GlyphTier::Unicode => row.unicode,
            GlyphTier::Ascii => row.ascii,
        };
        if tier != GlyphTier::Ascii {
            for (c, reason) in violations(glyph) {
                findings.push(format!("{} `{c}` ({:x}): {reason}", row.meaning, c as u32));
            }
        }
        if !row.ascii.is_ascii() {
            findings.push(format!("{}: ascii column is not ASCII", row.meaning));
        }
        // every unicode/blocks glyph in the table is documented as a ramp or a key-hint word,
        // where several codepoints are intentional; everything else is one codepoint
        let multi_ok = matches!(
            row.meaning,
            "spinner"
                | "sparkline"
                | "progress fill"
                | "tree branch"
                | "key hints (Mac)"
                | "separator"
        );
        if tier != GlyphTier::Ascii && !multi_ok && !one_codepoint(glyph) {
            findings.push(format!(
                "{}: `{glyph}` is more than one codepoint",
                row.meaning
            ));
        }
    }
    findings
}

/// The grammar block's lines: the meaning table with all three columns (`unicode`, `blocks`,
/// `ascii`), the tier's own column first when `tier` is `ascii`.
pub fn table_lines(tier: GlyphTier) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(format!("glyph grammar · {}", tier.name()));
    for row in GRAMMAR {
        lines.push(format!(
            "  {:<18} {}  {}  {}",
            row.meaning, row.unicode, row.blocks, row.ascii
        ));
    }
    lines
}

/// A missing-glyph finding of the `:glyphs test` probe (§21.13: `:glyphs test` catches missing
/// glyphs — e.g. Menlo's missing braille, measured by the CPR width probe).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingGlyph {
    /// What the probe printed (`braille`, `evaluating`, `spinner`).
    pub sample: &'static str,
    /// The measured advance in cells (a present glyph advances one cell; a substitution is two).
    pub width: u16,
    /// What the tier falls back to.
    pub fallback: &'static str,
}

/// The probe samples and what a missing sample step the tier down to.
pub const PROBE_SAMPLES: &[(&str, &str)] =
    &[("braille", "⣿"), ("evaluating", "⠿"), ("spinner", "⠋")];

/// Interpret the CPR probe results: each sample's measured width; `width != 1` marks the sample
/// missing (a fallback font draws it wider than the primary font) and names the fallback:
/// braille → `blocks` (blocks replace braille in the sparkline and the spinner), the PUA icons →
/// `unicode`.
pub fn missing_from_widths(widths: &[(&'static str, u16)]) -> Vec<MissingGlyph> {
    let mut missing = Vec::new();
    for (sample, width) in widths {
        if *width == 1 {
            continue;
        }
        let fallback = match *sample {
            "braille" | "evaluating" | "spinner" => "blocks",
            _ => "unicode",
        };
        missing.push(MissingGlyph {
            sample,
            width: *width,
            fallback,
        });
    }
    missing
}

/// One line describing a missing-glyph finding.
pub fn missing_line(missing: &MissingGlyph) -> String {
    format!(
        "{}: missing (width {} cells) → {} fallback",
        missing.sample, missing.width, missing.fallback
    )
}
