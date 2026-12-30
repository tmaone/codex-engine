//! The compiled catalogue seed sample: compact raw snapshots embedded from repo-root
//! `seed/pkg/sources/`, parsed with the same manager ingests as the live refresh (§13.1,
//! §13.5; M8.0-DoR D1/D2; ORD-143).

use std::collections::BTreeMap;
use std::sync::LazyLock;

use codex_proto::CodexError;

use crate::ingest;
use crate::record::{CatalogueRecord, Manager};

/// Committed compact Homebrew sample (200 formulae + 50 casks), raw v2 JSON.
pub const EMBEDDED_BREW_JSON: &str = include_str!("../../../seed/pkg/sources/brew.json");
/// Committed compact Nix meta sample (100 attrs), sweep-shaped JSON.
pub const EMBEDDED_NIX_JSON: &str = include_str!("../../../seed/pkg/sources/nix.json");
/// Committed compact Debian Packages sample (100 stanzas).
pub const EMBEDDED_DEBIAN_PACKAGES: &str =
    include_str!("../../../seed/pkg/sources/debian/Packages");
/// Committed compact Arch desc sample (100 records).
pub const EMBEDDED_ARCH_DESC: &str = include_str!("../../../seed/pkg/sources/arch/desc");
/// Committed compact Alpine APKINDEX sample (100 stanzas).
pub const EMBEDDED_ALPINE_APKINDEX: &str =
    include_str!("../../../seed/pkg/sources/alpine/APKINDEX");
/// Committed provenance document for the seed samples.
pub const EMBEDDED_PROVENANCE_JSON: &str = include_str!("../../../seed/pkg/provenance.json");

/// The parsed embedded catalogue seed, one record list per manager.
#[derive(Debug)]
pub struct Seed {
    managers: BTreeMap<Manager, SeedManager>,
}

#[derive(Debug, Clone)]
struct SeedManager {
    records: Vec<CatalogueRecord>,
    source: String,
}

impl Seed {
    /// Parse the embedded seed samples with the manager ingests.
    pub fn parse_embedded() -> Result<Self, CodexError> {
        let mut managers = BTreeMap::new();
        managers.insert(
            Manager::Brew,
            SeedManager {
                records: sort_records(ingest::brew::parse(EMBEDDED_BREW_JSON)?),
                source: "seed/pkg/sources/brew.json".to_string(),
            },
        );
        managers.insert(
            Manager::Nix,
            SeedManager {
                records: sort_records(ingest::nix::parse(EMBEDDED_NIX_JSON)?),
                source: "seed/pkg/sources/nix.json".to_string(),
            },
        );
        managers.insert(
            Manager::Debian,
            SeedManager {
                records: sort_records(ingest::debian::parse(EMBEDDED_DEBIAN_PACKAGES)?),
                source: "seed/pkg/sources/debian/Packages".to_string(),
            },
        );
        managers.insert(
            Manager::Arch,
            SeedManager {
                records: sort_records(ingest::arch::parse(EMBEDDED_ARCH_DESC)?),
                source: "seed/pkg/sources/arch/desc".to_string(),
            },
        );
        managers.insert(
            Manager::Alpine,
            SeedManager {
                records: sort_records(ingest::alpine::parse(EMBEDDED_ALPINE_APKINDEX)?),
                source: "seed/pkg/sources/alpine/APKINDEX".to_string(),
            },
        );
        Ok(Self { managers })
    }

    /// The embedded seed (empty on an invalid compiled seed, never a panic).
    pub fn embedded() -> &'static Seed {
        static EMBEDDED: LazyLock<Seed> = LazyLock::new(|| {
            Seed::parse_embedded().unwrap_or_else(|_| Seed {
                managers: BTreeMap::new(),
            })
        });
        &EMBEDDED
    }

    /// Seed records for one manager (empty if the seed failed to parse).
    pub fn records(&self, manager: Manager) -> &[CatalogueRecord] {
        self.managers
            .get(&manager)
            .map(|entry| entry.records.as_slice())
            .unwrap_or(&[])
    }

    /// Source label for one manager's seed sample.
    pub fn source(&self, manager: Manager) -> &str {
        self.managers
            .get(&manager)
            .map(|entry| entry.source.as_str())
            .unwrap_or("seed/pkg")
    }

    /// Number of seed records across all managers.
    pub fn count(&self) -> usize {
        self.managers
            .values()
            .map(|entry| entry.records.len())
            .sum()
    }
}

fn sort_records(mut records: Vec<CatalogueRecord>) -> Vec<CatalogueRecord> {
    records.sort_by(|left, right| {
        left.normalised_name()
            .cmp(&right.normalised_name())
            .then_with(|| left.name.cmp(&right.name))
    });
    records
}
