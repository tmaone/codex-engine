//! The normalised catalogue record and package-manager names (§13.5; M8.0-DoR D5).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// The five package managers ingested in M8.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Manager {
    /// Homebrew (formulae and casks).
    Brew,
    /// Nix (`nixpkgs` meta).
    Nix,
    /// Debian (`Packages`).
    Debian,
    /// Arch Linux (sync-db `desc` records).
    Arch,
    /// Alpine Linux (`APKINDEX`).
    Alpine,
}

impl Manager {
    /// Every manager, in the fixed M8.0 order.
    pub const ALL: [Manager; 5] = [
        Manager::Brew,
        Manager::Nix,
        Manager::Debian,
        Manager::Arch,
        Manager::Alpine,
    ];

    /// The canonical lowercase manager name used in cells and store paths.
    pub const fn as_str(self) -> &'static str {
        match self {
            Manager::Brew => "brew",
            Manager::Nix => "nix",
            Manager::Debian => "debian",
            Manager::Arch => "arch",
            Manager::Alpine => "alpine",
        }
    }

    /// Parse a manager name case-insensitively.
    pub fn parse(text: &str) -> Option<Self> {
        let normalized = text.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|manager| manager.as_str() == normalized)
    }
}

impl fmt::Display for Manager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Manager {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Manager::parse(text).ok_or_else(|| {
            format!(
                "unknown package manager `{text}`; expected one of brew, nix, debian, arch, alpine"
            )
        })
    }
}

/// The popularity signal carried with a catalogue record (§13.5–§13.6; T149 fills it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Popularity {
    /// Metric name (`install_30d`, `popcon_inst`, `aur_votes`, …).
    pub metric: String,
    /// Metric value, as published by the source.
    pub value: f64,
    /// Window the metric covers (`30d`, `all`, …).
    pub window: String,
    /// Source of the metric (`brew-analytics`, `debian-popcon`, …).
    pub source: String,
    /// Date the metric was read (ISO date).
    pub date: String,
}

/// The normalised catalogue record (`pkg.<mgr>.catalog.<name>`), §13.5.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogueRecord {
    /// Package name as the manager reports it.
    pub name: String,
    /// Package version as the manager reports it (empty when the index has none).
    pub version: String,
    /// One-line summary (empty when the index has none).
    pub summary: String,
    /// Long description when the index carries one.
    #[serde(default)]
    pub description: Option<String>,
    /// Homepage URL when the index carries one.
    #[serde(default)]
    pub homepage: Option<String>,
    /// Licence expressions or names; empty when the index carries none (Debian, casks).
    #[serde(default)]
    pub licence: Vec<String>,
    /// Direct dependency names, version constraints stripped; alternatives keep the first
    /// branch where the manager gives one (Debian `|`).
    #[serde(default)]
    pub deps: Vec<String>,
    /// Main program the package installs, when the manager states one (Nix `mainProgram`).
    #[serde(default)]
    pub main_program: Option<String>,
    /// Whether the manager marks the package deprecated/broken.
    #[serde(default)]
    pub deprecated: bool,
    /// Popularity, when the manager's own index carries a signal (normally T149 attaches it).
    #[serde(default)]
    pub popularity: Option<Popularity>,
    /// Categories (reserved; T149 classification may populate).
    #[serde(default)]
    pub categories: Vec<String>,
    /// Tags kept as data (Debian Section, Nix platforms, Arch groups, Homebrew aliases, …).
    #[serde(default)]
    pub tags: Vec<String>,
}

impl CatalogueRecord {
    /// Build a minimal record with the required fields; optional fields default empty/None.
    pub fn new(
        name: impl Into<String>,
        version: impl Into<String>,
        summary: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
            summary: summary.into(),
            description: None,
            homepage: None,
            licence: Vec::new(),
            deps: Vec::new(),
            main_program: None,
            deprecated: false,
            popularity: None,
            categories: Vec::new(),
            tags: Vec::new(),
        }
    }

    /// The case-folded lookup key for a package name (`normalised(name)`).
    pub fn normalised_name(&self) -> String {
        normalised(&self.name)
    }
}

/// Case-folded catalogue lookup key (§13.5): trim, Unicode lowercase.
pub fn normalised(name: &str) -> String {
    name.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalised_name_is_trimmed_and_case_folded() {
        assert_eq!(normalised("  Show-Fu  "), "show-fu");
        let record = CatalogueRecord::new("Ripgrep", "14.1.0", "search");
        assert_eq!(record.normalised_name(), "ripgrep");
    }

    #[test]
    fn manager_parse_and_display_use_canonical_names() {
        assert_eq!(Manager::parse("BREW"), Some(Manager::Brew));
        assert_eq!(Manager::parse("apt"), None);
        assert_eq!(Manager::Alpine.to_string(), "alpine");
        assert_eq!("arch".parse::<Manager>().ok(), Some(Manager::Arch));
    }
}
