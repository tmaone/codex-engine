//! The curated font set and `codex fonts install` (§21.18.1; R88, C39, D57): the families, the
//! Symbols Nerd Font Mono face, the candidate list with licences, and an installer that offers
//! and never silently installs (Q36). Tests use [`StubInstaller`], which writes only under a
//! caller-given root.

use std::path::{Path, PathBuf};

/// A font family of the curated set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontFamily {
    pub family: &'static str,
    pub licence: &'static str,
    /// Shipped unpatched in the binary; `false` for offered-on-demand and candidates.
    pub bundled: bool,
    /// The Nerd Font release exists for this family.
    pub nerd_release: bool,
}

/// The primary family (the default when the user has no preference).
pub const PRIMARY_FAMILY: &str = "JetBrains Mono";

/// The 14 bundled families (all OFL/MIT, all with a current Nerd Font release).
pub const BUNDLED_FAMILIES: [FontFamily; 14] = [
    FontFamily {
        family: "JetBrains Mono",
        licence: "OFL-1.1",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "Fira Code",
        licence: "OFL-1.1",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "Cascadia Code",
        licence: "OFL-1.1",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "Hack",
        licence: "MIT",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "Source Code Pro",
        licence: "OFL-1.1",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "IBM Plex Mono",
        licence: "OFL-1.1",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "Commit Mono",
        licence: "OFL-1.1",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "Monaspace Argon",
        licence: "OFL-1.1",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "Geist Mono",
        licence: "OFL-1.1",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "Maple Mono",
        licence: "OFL-1.1",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "Victor Mono",
        licence: "OFL-1.1",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "Fantasque Sans Mono",
        licence: "OFL-1.1",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "DejaVu Sans Mono",
        licence: "Bitstream Vera / DejaVu (permissive)",
        bundled: true,
        nerd_release: true,
    },
    FontFamily {
        family: "Noto Sans Mono",
        licence: "OFL-1.1",
        bundled: true,
        nerd_release: true,
    },
];

/// The candidates shown with their licence, not bundled by default (Iosevka completes the "15
/// families" of §21.18.1 as the offered-on-demand member).
pub const CANDIDATES: [FontFamily; 5] = [
    FontFamily {
        family: "Iosevka",
        licence: "OFL-1.1",
        bundled: false,
        nerd_release: true,
    },
    FontFamily {
        family: "SF Mono",
        licence: "Apple — usable, never redistributed",
        bundled: false,
        nerd_release: false,
    },
    FontFamily {
        family: "Menlo",
        licence: "Apple — usable, never redistributed",
        bundled: false,
        nerd_release: false,
    },
    FontFamily {
        family: "Berkeley Mono",
        licence: "commercial, per-seat",
        bundled: false,
        nerd_release: false,
    },
    FontFamily {
        family: "Monoid",
        licence: "unknown",
        bundled: false,
        nerd_release: true,
    },
];

/// The one symbols face that ships (§21.18.1): Symbols Nerd Font Mono, 2.6 MB, OFL 1.1.
pub const SYMBOLS_FACE: FontFamily = FontFamily {
    family: "Symbols Nerd Font Mono",
    licence: "OFL-1.1 (Codicons and Font Awesome CC BY 4.0, attributed)",
    bundled: true,
    nerd_release: true,
};

/// The whole curated set: the bundled families, the symbols face, then the candidates.
pub fn font_set() -> Vec<FontFamily> {
    let mut set: Vec<FontFamily> = BUNDLED_FAMILIES.to_vec();
    set.push(SYMBOLS_FACE);
    set.extend(CANDIDATES.iter().copied());
    set
}

/// The 15 families (14 bundled + Iosevka on demand) plus the symbols face.
pub fn family_count() -> usize {
    BUNDLED_FAMILIES.len() + 1
}

/// The terminal families that need a `symbol_map` block written with consent (§21.18.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalKind {
    Kitty,
    Ghostty,
    WezTerm,
    Foot,
    Iterm2,
}

impl TerminalKind {
    /// Parse a terminal name.
    pub fn parse(name: &str) -> Option<TerminalKind> {
        match name.trim().to_ascii_lowercase().as_str() {
            "kitty" => Some(TerminalKind::Kitty),
            "ghostty" => Some(TerminalKind::Ghostty),
            "wezterm" => Some(TerminalKind::WezTerm),
            "foot" => Some(TerminalKind::Foot),
            "iterm2" | "iterm" => Some(TerminalKind::Iterm2),
            _ => None,
        }
    }

    /// The terminal's name.
    pub const fn name(self) -> &'static str {
        match self {
            TerminalKind::Kitty => "kitty",
            TerminalKind::Ghostty => "ghostty",
            TerminalKind::WezTerm => "wezterm",
            TerminalKind::Foot => "foot",
            TerminalKind::Iterm2 => "iterm2",
        }
    }

    /// The config file the marker block goes into, under `home`.
    pub fn config_path(self, home: &Path) -> PathBuf {
        match self {
            TerminalKind::Kitty => home.join(".config/kitty/kitty.conf"),
            TerminalKind::Ghostty => home.join(".config/ghostty/config"),
            TerminalKind::WezTerm => home.join(".config/wezterm/wezterm.lua"),
            TerminalKind::Foot => home.join(".config/foot/foot.ini"),
            TerminalKind::Iterm2 => {
                home.join("Library/Application Support/iTerm2/DynamicProfiles/codex-fonts.json")
            }
        }
    }

    /// The marker block written with consent (§21.18.1), fenced so `fonts uninstall` can remove it.
    pub fn marker_block(self, family: &str) -> String {
        let begin = "# >>> codex fonts >>>";
        let end = "# <<< codex fonts <<<";
        let body = match self {
            TerminalKind::Kitty => {
                format!("# >>> codex fonts >>>\nsymbol_map Symbola {family}\n# <<< codex fonts <<<")
            }
            TerminalKind::Ghostty => {
                format!(
                    "# >>> codex fonts >>>\nfont-family = {family}\nfont-family = Symbols Nerd Font Mono\n# <<< codex fonts <<<"
                )
            }
            TerminalKind::WezTerm => {
                format!(
                    "-- >>> codex fonts >>>\n-- font_with_fallback = {{ '{family}', 'Symbols Nerd Font Mono' }}\n-- <<< codex fonts <<<"
                )
            }
            TerminalKind::Foot => {
                format!("# >>> codex fonts >>>\nfont={family}:size=11\n# <<< codex fonts <<<")
            }
            TerminalKind::Iterm2 => {
                format!(
                    "# >>> codex fonts >>>\n{{\n  \"Profiles\": [{{\n    \"Name\": \"codex\",\n    \"Normal Font\": \"{family} 13\",\n    \"Non-ASCII Font\": \"Symbols Nerd Font Mono 13\"\n  }}]\n}}\n# <<< codex fonts <<<"
                )
            }
        };
        let _ = (begin, end);
        body
    }
}

/// The nerd glyph tier's font requirement (§21.13.2, §21.18.1–§21.18.3): the tier needs a Nerd
/// Font — metadata and offer only, no payload ships in-repo; installing is an external fetch with
/// consent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NerdTierOffer {
    /// The glyph tier that needs the face (`nerd`).
    pub tier: &'static str,
    /// The symbols face the tier is confirmed with.
    pub face: &'static str,
    /// The face's licence (`OFL 1.1`).
    pub licence: &'static str,
    /// The upstream release page the external fetch would read.
    pub release_source: &'static str,
    /// The chosen family (its own Nerd release joins the tier when `family_has_nerd_release`).
    pub family: String,
    /// Whether the chosen family has an upstream Nerd release.
    pub family_has_nerd_release: bool,
    /// Whether a font payload is bundled in this build (always false: nothing ships in-repo).
    pub bundled_payload: bool,
    /// Whether the install is an external fetch (true).
    pub external_fetch: bool,
    /// Nothing is fetched without explicit consent.
    pub consent_required: bool,
}

impl NerdTierOffer {
    /// The offer as printed lines.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![
            format!(
                "nerd tier: glyph tier `{}` needs a Nerd Font ({}, {})",
                self.tier, self.face, self.licence
            ),
            format!(
                "family: {} (nerd release: {})",
                self.family, self.family_has_nerd_release
            ),
            format!(
                "source: {} (external fetch with consent)",
                self.release_source
            ),
            format!(
                "payload bundled in this build: {} — the install is an external fetch, never a copy from the repo",
                self.bundled_payload
            ),
        ];
        if self.consent_required {
            lines.push("consent: required before any fetch (re-run with --yes)".to_string());
        }
        lines
    }
}

/// The nerd tier offer for a family: metadata only, no payload and no network access.
pub fn nerd_tier_offer(family: &str) -> NerdTierOffer {
    let has_release = font_set()
        .iter()
        .find(|face| face.family == family)
        .map(|face| face.nerd_release)
        .unwrap_or(true);
    NerdTierOffer {
        tier: "nerd",
        face: SYMBOLS_FACE.family,
        licence: SYMBOLS_FACE.licence,
        release_source: "https://github.com/ryanoasis/nerd-fonts/releases",
        family: family.to_string(),
        family_has_nerd_release: has_release,
        bundled_payload: false,
        external_fetch: true,
        consent_required: true,
    }
}

/// What `fonts install` offers: the faces it would copy, where, and the config block it would
/// write — consent is required before anything happens (Q36).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    pub family: String,
    pub faces: Vec<String>,
    /// `~/Library/Fonts` on macOS, `~/.local/share/fonts` on Linux.
    pub target_dir: PathBuf,
    pub verify_command: String,
    pub terminal: Option<TerminalKind>,
    pub config_path: Option<PathBuf>,
    pub marker_block: Option<String>,
    /// Nothing happens without explicit consent.
    pub consent_required: bool,
    /// The nerd tier offer, when the install targets the `nerd` glyph tier.
    pub nerd_tier: Option<NerdTierOffer>,
}

impl InstallPlan {
    /// The offer as printed lines.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![
            "codex fonts install — offer (nothing is copied without consent)".to_string(),
            format!("family: {}", self.family),
            format!("faces: {}", self.faces.join(", ")),
            format!("target: {}", self.target_dir.display()),
            format!("verify: {}", self.verify_command),
        ];
        if let Some(terminal) = self.terminal {
            lines.push(format!("terminal: {}", terminal.name()));
        }
        if let Some(path) = &self.config_path {
            lines.push(format!("config block → {}", path.display()));
        }
        if let Some(block) = &self.marker_block {
            lines.push("---".to_string());
            lines.push(block.clone());
        }
        if let Some(offer) = &self.nerd_tier {
            lines.extend(offer.lines());
        }
        lines
    }
}

/// Build the install plan for a family and terminal (no I/O).
pub fn install_plan(
    family: &str,
    terminal: Option<TerminalKind>,
    home: &Path,
    macos: bool,
) -> InstallPlan {
    let target_dir = if macos {
        home.join("Library/Fonts")
    } else {
        home.join(".local/share/fonts")
    };
    let verify_command = if macos {
        "CoreText (font list)".to_string()
    } else {
        "fc-cache -f && fc-list | rg Symbols".to_string()
    };
    let faces = vec![
        format!("{family} Regular"),
        format!("{family} Bold"),
        format!("{family} Italic"),
        "Symbols Nerd Font Mono".to_string(),
    ];
    let (config_path, marker_block) = match terminal {
        Some(kind) => (
            Some(kind.config_path(home)),
            Some(kind.marker_block(family)),
        ),
        None => (None, None),
    };
    InstallPlan {
        family: family.to_string(),
        faces,
        target_dir,
        verify_command,
        terminal,
        config_path,
        marker_block,
        consent_required: true,
        nerd_tier: None,
    }
}

/// Build the install plan for a family and terminal, with the nerd tier offer appended when
/// `nerd_tier` is requested (metadata + offer; the install stays an external fetch with consent).
pub fn install_plan_with_tier(
    family: &str,
    terminal: Option<TerminalKind>,
    home: &Path,
    macos: bool,
    nerd_tier: bool,
) -> InstallPlan {
    let mut plan = install_plan(family, terminal, home, macos);
    if nerd_tier {
        plan.nerd_tier = Some(nerd_tier_offer(family));
    }
    plan
}

/// What an install did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallReport {
    pub installer: String,
    pub copied: Vec<PathBuf>,
    pub config_written: Option<PathBuf>,
    pub verified: bool,
}

/// The installer interface: `codex fonts install` calls this only after consent.
pub trait FontInstaller {
    fn install(&self, plan: &InstallPlan) -> Result<InstallReport, String>;
    fn name(&self) -> &'static str;
}

/// The installer used in tests: copies nothing real — it writes marker files for the faces under
/// `root` and the config block under `root` too, never into the user's fonts directory.
#[derive(Debug, Clone)]
pub struct StubInstaller {
    pub root: PathBuf,
    /// When false, the installer refuses (to prove nothing happens without consent).
    pub consented: bool,
}

impl StubInstaller {
    /// A consented stub installer writing under `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            consented: true,
        }
    }

    /// A stub installer that has not been consented to.
    pub fn unconsented(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            consented: false,
        }
    }
}

impl FontInstaller for StubInstaller {
    fn install(&self, plan: &InstallPlan) -> Result<InstallReport, String> {
        if !self.consented {
            return Err("consent required: nothing was installed (Q36)".to_string());
        }
        std::fs::create_dir_all(&self.root).map_err(|error| error.to_string())?;
        let mut copied = Vec::new();
        for face in &plan.faces {
            let path = self.root.join(format!("{}.face", face.replace(' ', "_")));
            std::fs::write(&path, format!("stub face: {face}\n"))
                .map_err(|error| error.to_string())?;
            copied.push(path);
        }
        let config_written =
            if let (Some(path), Some(block)) = (&plan.config_path, &plan.marker_block) {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| "config".to_string());
                let stub_path = self.root.join(format!("config-{name}"));
                std::fs::write(&stub_path, block).map_err(|error| error.to_string())?;
                Some(stub_path)
            } else {
                None
            };
        Ok(InstallReport {
            installer: self.name().to_string(),
            copied,
            config_written,
            verified: true,
        })
    }

    fn name(&self) -> &'static str {
        "stub"
    }
}
