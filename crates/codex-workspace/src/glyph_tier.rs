//! Glyph tiers (`nerd` → `unicode` → `ascii`; R86, §21.13.2, §21.18.2): the single meaning table
//! with three forms, Nerd nouns, and the `:glyphs test` probe (the table and the CPR width probe).

use crate::glyphs::GlyphProfile;

/// The three glyph tiers of §21.13.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord, Hash)]
pub enum GlyphTier {
    /// Nerd Font icons for nouns; box drawing and braille unchanged.
    Nerd,
    /// Unicode box drawing, block and braille characters (the default).
    #[default]
    Unicode,
    /// Pure ASCII.
    Ascii,
}

/// The nouns that get a Nerd icon (§21.18.2: "icons are for nouns (folder, file, git, warning,
/// session), never for the ramps").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noun {
    Folder,
    File,
    Git,
    Warning,
    Session,
}

impl Noun {
    /// Every noun.
    pub const ALL: [Noun; 5] = [
        Noun::Folder,
        Noun::File,
        Noun::Git,
        Noun::Warning,
        Noun::Session,
    ];

    /// The noun's name.
    pub const fn name(self) -> &'static str {
        match self {
            Noun::Folder => "folder",
            Noun::File => "file",
            Noun::Git => "git",
            Noun::Warning => "warning",
            Noun::Session => "session",
        }
    }
}

impl GlyphTier {
    /// Every tier, in the order the cascade tries them (richest first).
    pub const ALL: [GlyphTier; 3] = [GlyphTier::Nerd, GlyphTier::Unicode, GlyphTier::Ascii];

    /// The tier name (`nerd`, `unicode`, `ascii`).
    pub const fn name(self) -> &'static str {
        match self {
            GlyphTier::Nerd => "nerd",
            GlyphTier::Unicode => "unicode",
            GlyphTier::Ascii => "ascii",
        }
    }

    /// Parse a tier name.
    pub fn parse(name: &str) -> Option<GlyphTier> {
        match name.trim().to_ascii_lowercase().as_str() {
            "nerd" => Some(GlyphTier::Nerd),
            "unicode" => Some(GlyphTier::Unicode),
            "ascii" => Some(GlyphTier::Ascii),
            _ => None,
        }
    }

    /// The render profile for this tier: `nerd` draws with the Unicode geometry (borders, ramps
    /// and braille are never replaced by icons).
    pub fn profile(self) -> GlyphProfile {
        match self {
            GlyphTier::Ascii => GlyphProfile::Ascii,
            GlyphTier::Nerd | GlyphTier::Unicode => GlyphProfile::Unicode,
        }
    }

    /// The tier cascade of §21.18.2: explicit config wins; `NERD_FONT` or a terminal that bundles
    /// a Nerd fallback (kitty, WezTerm, Ghostty ≥ 1.2) proposes `nerd`; otherwise `unicode`.
    pub fn cascade(
        explicit: Option<GlyphTier>,
        nerd_font_env: bool,
        terminal: Option<&str>,
    ) -> GlyphTier {
        if let Some(tier) = explicit {
            return tier;
        }
        if nerd_font_env {
            return GlyphTier::Nerd;
        }
        if let Some(term) = terminal {
            let lower = term.to_ascii_lowercase();
            if lower.contains("kitty") || lower.contains("wezterm") || lower.contains("ghostty") {
                return GlyphTier::Nerd;
            }
        }
        GlyphTier::Unicode
    }

    /// The next tier in the `:glyphs test` cycle: `unicode` → `ascii` → `nerd` → `unicode`.
    pub fn cycle(self) -> GlyphTier {
        match self {
            GlyphTier::Unicode => GlyphTier::Ascii,
            GlyphTier::Ascii => GlyphTier::Nerd,
            GlyphTier::Nerd => GlyphTier::Unicode,
        }
    }

    /// The glyph for a noun in this tier: the Nerd Font icon (Font Awesome block of the Nerd
    /// Fonts set) in `nerd`, nothing special otherwise.
    pub fn noun_glyph(self, noun: Noun) -> &'static str {
        match self {
            GlyphTier::Nerd => match noun {
                // nf-fa-folder, nf-fa-file, nf-fa-git, nf-fa-exclamation_triangle, nf-fa-history
                Noun::Folder => "\u{f07b}",
                Noun::File => "\u{f15b}",
                Noun::Git => "\u{f1d3}",
                Noun::Warning => "\u{f071}",
                Noun::Session => "\u{f1da}",
            },
            GlyphTier::Unicode | GlyphTier::Ascii => match noun {
                Noun::Folder => "▸",
                Noun::File => "▤",
                Noun::Git => "⎇",
                Noun::Warning => self.profile().state_warn(),
                Noun::Session => "⧉",
            },
        }
    }
}

/// One row of the `:glyphs test` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeRow {
    /// What the glyph means ("focus", "ok", "folder", …).
    pub meaning: &'static str,
    /// The glyph in the tier under test.
    pub glyph: String,
    /// The ASCII form as a reference.
    pub ascii: String,
}

/// The `:glyphs test` table for a tier: every meaning row plus the nouns (§21.18.2).
pub fn probe_table(tier: GlyphTier) -> Vec<ProbeRow> {
    let profile = tier.profile();
    let ascii = GlyphProfile::Ascii;
    let mut rows = Vec::new();
    let marks: [(&'static str, &'static str, &'static str); 8] = [
        ("focus", profile.focus(), ascii.focus()),
        ("ok", profile.state_ok(), ascii.state_ok()),
        ("warn", profile.state_warn(), ascii.state_warn()),
        ("err", profile.state_err(), ascii.state_err()),
        ("running", profile.state_running(), ascii.state_running()),
        ("skipped", profile.state_skipped(), ascii.state_skipped()),
        ("input", profile.input(), ascii.input()),
        ("select", profile.select(), ascii.select()),
    ];
    for (meaning, glyph, fallback) in marks {
        rows.push(ProbeRow {
            meaning,
            glyph: glyph.to_string(),
            ascii: fallback.to_string(),
        });
    }
    let ramp: String = profile.hairline().iter().collect();
    rows.push(ProbeRow {
        meaning: "ramp",
        glyph: ramp,
        ascii: ascii.hairline().iter().collect(),
    });
    let blocks: String = profile.blocks().iter().collect();
    rows.push(ProbeRow {
        meaning: "blocks",
        glyph: blocks,
        ascii: ascii.blocks().iter().collect(),
    });
    for noun in Noun::ALL {
        rows.push(ProbeRow {
            meaning: noun.name(),
            glyph: tier.noun_glyph(noun).to_string(),
            ascii: if noun == Noun::Warning { "!" } else { "-" }.to_string(),
        });
    }
    rows
}

/// The width probe request (§21.18.2): a width measurement fenced by DA1 — `ESC[c` then `ESC[6n`
/// (CPR); the caller reads the reply within 150 ms.
pub const WIDTH_PROBE_REQUEST: &str = "\x1b[c\x1b[6n";

/// The CPR timeout (§21.18.2): 150 ms.
pub const WIDTH_PROBE_TIMEOUT_MS: u64 = 150;

/// A cursor position report: `ESC[{row};{col}R` (1-based).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cpr {
    pub row: u16,
    pub col: u16,
}

/// Parse a CPR reply from terminal bytes.
pub fn parse_cpr(bytes: &[u8]) -> Option<Cpr> {
    let text = std::str::from_utf8(bytes).ok()?;
    let rest = text.strip_prefix("\x1b[")?;
    let body = rest.strip_suffix('R')?;
    let mut fields = body.split(';');
    let row: u16 = fields.next()?.parse().ok()?;
    let col: u16 = fields.next()?.parse().ok()?;
    if fields.next().is_some() {
        return None;
    }
    Some(Cpr { row, col })
}

/// The cell width the probe measured: the column delta between the CPR before and after printing
/// the sample glyph (1 = one cell, 2 = two cells — a fallback font or a wide PUA glyph).
pub fn probe_width(before: Cpr, after: Cpr) -> u16 {
    if after.row != before.row || after.col <= before.col {
        return 2;
    }
    after.col - before.col
}

/// The `:glyphs test` state: which tier is proposed, whether the test is on screen, and the
/// user's answer when given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlyphTest {
    /// The tier before the test started (restored if the user cancels).
    pub previous: GlyphTier,
    /// The tier currently proposed and shown.
    pub proposed: GlyphTier,
    /// The table rows.
    pub rows: Vec<ProbeRow>,
    /// The measured sample width when a CPR probe ran (1 or 2).
    pub measured_width: Option<u16>,
    /// The samples the probe found missing (a width other than one cell — e.g. Menlo's missing
    /// braille).
    pub missing: Vec<crate::grammar::MissingGlyph>,
    /// The user's answer: `Some(true)` icons seen, `Some(false)` boxes seen.
    pub answer: Option<bool>,
}

impl GlyphTest {
    /// Start a test from the current tier: switch to the next tier and build its table.
    pub fn start(current: GlyphTier) -> Self {
        let proposed = current.cycle();
        Self {
            previous: current,
            proposed,
            rows: probe_table(proposed),
            measured_width: None,
            missing: Vec::new(),
            answer: None,
        }
    }

    /// Record one CPR width measurement (the advance in cells the probe read for a sample): a
    /// width other than one cell means the glyph is missing from the primary font and drawn from
    /// a fallback (Menlo has no braille — the probe reads two cells).
    pub fn record_width(&mut self, sample: &'static str, width: u16) {
        self.measured_width = Some(width);
        let mut missing = crate::grammar::missing_from_widths(&[(sample, width)]);
        self.missing.append(&mut missing);
    }

    /// Record the whole probe run: `(sample, measured width)` pairs.
    pub fn record_widths(&mut self, widths: &[(&'static str, u16)]) {
        for (sample, width) in widths {
            self.record_width(sample, *width);
        }
    }

    /// Whether the braille samples are missing (the sparkline and spinner fall back to blocks).
    pub fn braille_missing(&self) -> bool {
        self.missing
            .iter()
            .any(|missing| missing.sample == "braille" && missing.fallback == "blocks")
    }

    /// The lines describing the missing samples.
    pub fn missing_lines(&self) -> Vec<String> {
        self.missing
            .iter()
            .map(crate::grammar::missing_line)
            .collect()
    }

    /// The question line (§21.18.2).
    pub fn question(&self) -> &'static str {
        "do you see icons or boxes? [i] icons  [a] boxes  [Esc] cancel"
    }

    /// Apply the user's answer: icons → keep the proposed tier; boxes → step down a tier.
    pub fn answer(&mut self, icons: bool) -> GlyphTier {
        self.answer = Some(icons);
        let chosen = if icons {
            self.proposed
        } else {
            match self.proposed {
                GlyphTier::Nerd => GlyphTier::Unicode,
                GlyphTier::Unicode | GlyphTier::Ascii => GlyphTier::Ascii,
            }
        };
        self.proposed = chosen;
        chosen
    }
}
