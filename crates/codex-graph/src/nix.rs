//! SR-13 — Nix hosts and the read-only `config."<file>.nix"` view.
//!
//! Two pieces live here:
//!
//! * **Host family** ([`NixProbe`], [`NixHost`], [`SysResolver`]): detection of NixOS
//!   (`/etc/NIXOS`, or `/nix/var/nix/profiles/system` + os-release `ID=nixos`), nix-darwin
//!   (`/run/current-system` on macOS + `darwin-rebuild`), home-manager
//!   (`~/.local/state/home-manager`, or a flake with `homeConfigurations`) and
//!   nix-as-package-manager (`nix` in PATH). Exposed as the `sys.nix.*` cells
//!   (`sys.nix.family`, `sys.nix.nixos`, `sys.nix.nix_darwin`, `sys.nix.home_manager`,
//!   `sys.nix.package_manager`, `sys.nix.evidence`, `sys.nix.profile_bins`). The probe takes a
//!   filesystem root and a PATH so the fixtures are hermetic.
//! * **Config view** ([`ConfigViewResolver`]): `config."<file>".<path>` resolved on demand through
//!   `codex-formats` (`.nix` via the read-only `NixAdapter`; `.toml`, `.json`, `.fish` likewise).
//!   Reading is the only operation: a write into a `.nix` file is refused by the reader tier
//!   (`codex-write` has no `.nix` adapter).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use codex_formats::{Adapter, Document, FishAdapter, JsonAdapter, NixAdapter, TomlAdapter};
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, Facet, FacetMap, Map, NullReason, SegmentKind,
};

use crate::host::Host;
use crate::resolver::{Resolver, child_path, not_computed_in_m0};

/// The nix profile bin directories added to the `bin` scan beside `$PATH` (§7.3: `bin` via nix
/// profiles).
pub const NIX_PROFILE_BINS: [&str; 4] = [
    "/run/current-system/sw/bin",
    "/nix/var/nix/profiles/default/bin",
    "~/.nix-profile/bin",
    "~/.local/state/nix/profile/bin",
];

/// The nix profile bin directories that exist under `root` and `home` (used by the `bin` scan
/// and by the probe).
pub fn profile_bins_for(root: &Path, home: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in NIX_PROFILE_BINS {
        let dir = if let Some(rest) = entry.strip_prefix("~/") {
            home.join(rest)
        } else {
            root.join(entry.trim_start_matches('/'))
        };
        if dir.is_dir() {
            out.push(dir);
        }
    }
    out
}

/// The nix-related facts of a host, as a snapshot (fixtures set the root and PATH).
#[derive(Debug, Clone, Default)]
pub struct NixProbe {
    /// The filesystem root the absolute system paths are checked under (`/` on the live host).
    pub root: PathBuf,
    /// The home directory (for `~/.local/state/home-manager`, profiles, flake).
    pub home: PathBuf,
    /// PATH entries (each checked for a `nix` / `darwin-rebuild` file).
    pub path_entries: Vec<PathBuf>,
    /// The contents of `<root>/etc/os-release`, when the file exists.
    pub os_release: Option<String>,
}

/// The detected nix host family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NixHost {
    /// The primary family: `nixos`, `nix-darwin`, `home-manager`, `package-manager` or `none`.
    pub family: &'static str,
    /// The host is NixOS.
    pub nixos: bool,
    /// The host is nix-darwin.
    pub nix_darwin: bool,
    /// home-manager is present.
    pub home_manager: bool,
    /// `nix` is on PATH (an imperative install or the nix package manager itself).
    pub package_manager: bool,
    /// The evidence lines for the flags above.
    pub evidence: Vec<String>,
    /// The nix profile bin directories that exist on this host.
    pub profile_bins: Vec<PathBuf>,
}

impl Default for NixHost {
    fn default() -> Self {
        Self {
            family: "none",
            nixos: false,
            nix_darwin: false,
            home_manager: false,
            package_manager: false,
            evidence: Vec::new(),
            profile_bins: Vec::new(),
        }
    }
}

impl NixProbe {
    /// The snapshot of the live process host (root `/`, `HOME`, `PATH`).
    pub fn from_process() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let path_entries: Vec<PathBuf> = std::env::var("PATH")
            .unwrap_or_default()
            .split(':')
            .filter(|entry| !entry.is_empty())
            .map(PathBuf::from)
            .collect();
        let os_release = std::fs::read_to_string("/etc/os-release").ok();
        Self {
            root: PathBuf::from("/"),
            home,
            path_entries,
            os_release,
        }
    }

    /// The snapshot from a [`Host`].
    pub fn from_host(host: &Host) -> Self {
        let path_entries: Vec<PathBuf> = host
            .var("PATH")
            .unwrap_or_default()
            .split(':')
            .filter(|entry| !entry.is_empty())
            .map(PathBuf::from)
            .collect();
        let root = PathBuf::from("/");
        let os_release = std::fs::read_to_string(root.join("etc/os-release"))
            .ok()
            .or_else(|| std::fs::read_to_string(root.join("etc/nixos/os-release")).ok());
        Self {
            root,
            home: host.home.clone(),
            path_entries,
            os_release,
        }
    }

    /// An empty probe with nothing installed (`root` and `home` are temp dirs in fixtures).
    pub fn empty(root: impl Into<PathBuf>, home: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            home: home.into(),
            path_entries: Vec::new(),
            os_release: None,
        }
    }

    /// The probe with PATH entries.
    pub fn with_path(mut self, entries: Vec<PathBuf>) -> Self {
        self.path_entries = entries;
        self
    }

    /// Detect the nix host family.
    pub fn detect(&self) -> NixHost {
        let mut host = NixHost::default();
        let root = &self.root;
        let etc_nixos = root.join("etc/NIXOS").exists();
        let system_profile = root.join("nix/var/nix/profiles/system").exists();
        let current_system = root.join("run/current-system").exists();
        let os_rel = self.os_release.clone().unwrap_or_default();
        let os_id_nixos = os_rel
            .lines()
            .any(|line| line.trim() == "ID=nixos" || line.trim() == "ID=\"nixos\"");

        if etc_nixos {
            host.evidence.push("etc/NIXOS exists".to_string());
        }
        if system_profile {
            host.evidence
                .push("nix/var/nix/profiles/system exists".to_string());
        }
        if os_id_nixos {
            host.evidence.push("os-release ID=nixos".to_string());
        }
        host.nixos = (etc_nixos || system_profile) && os_id_nixos || etc_nixos && system_profile;

        let darwin_rebuild = self
            .path_entries
            .iter()
            .any(|dir| dir.join("darwin-rebuild").is_file())
            || root
                .join("run/current-system/sw/bin/darwin-rebuild")
                .is_file()
            || self.home.join(".nix-profile/bin/darwin-rebuild").is_file();
        let nixos_running = system_profile && !current_system;
        if current_system {
            host.evidence.push("run/current-system exists".to_string());
        }
        if darwin_rebuild {
            host.evidence.push("darwin-rebuild present".to_string());
        }
        host.nix_darwin = current_system && !nixos_running && darwin_rebuild && !host.nixos;

        let hm_state = self.home.join(".local/state/home-manager").exists();
        let hm_profile = self
            .home
            .join(".local/state/nix/profiles/home-manager")
            .exists();
        let flake_hm = [
            self.home.join(".config/home-manager/flake.nix"),
            self.home.join("flake.nix"),
        ]
        .iter()
        .any(|path| {
            std::fs::read_to_string(path)
                .map(|text| text.contains("homeConfigurations"))
                .unwrap_or(false)
        }) || root.join("etc/nixos/flake.nix").exists()
            && flake_mentions_home(root, self);
        if hm_state {
            host.evidence
                .push("~/.local/state/home-manager exists".to_string());
        }
        if hm_profile {
            host.evidence
                .push("~/.local/state/nix/profiles/home-manager exists".to_string());
        }
        if flake_hm {
            host.evidence
                .push("flake.nix declares homeConfigurations".to_string());
        }
        host.home_manager = hm_state || hm_profile || flake_hm;

        let nix_bin = self
            .path_entries
            .iter()
            .any(|dir| dir.join("nix").is_file())
            || self.home.join(".nix-profile/bin/nix").is_file()
            || root.join("nix/var/nix/profiles/default/bin/nix").is_file();
        if nix_bin {
            host.evidence.push("nix binary present".to_string());
        }
        host.package_manager = nix_bin;

        host.profile_bins = profile_bins_for(root, &self.home);

        host.family = if host.nixos {
            "nixos"
        } else if host.nix_darwin {
            "nix-darwin"
        } else if host.home_manager {
            "home-manager"
        } else if host.package_manager {
            "package-manager"
        } else {
            "none"
        };
        host
    }

    /// The nix host of the live process.
    pub fn current() -> NixHost {
        Self::from_process().detect()
    }
}

/// A flake under `<root>/etc/nixos/flake.nix` that declares `homeConfigurations`.
fn flake_mentions_home(root: &Path, _probe: &NixProbe) -> bool {
    std::fs::read_to_string(root.join("etc/nixos/flake.nix"))
        .map(|text| text.contains("homeConfigurations"))
        .unwrap_or(false)
}

/// The `sys` domain resolver: the host facts that are not a domain of their own (SR-13: the nix
/// host family). Children: `nix` only.
#[derive(Debug, Clone)]
pub struct SysResolver {
    host: NixHost,
}

impl SysResolver {
    /// Mount the resolver over a detected host.
    pub fn new(host: NixHost) -> Self {
        Self { host }
    }

    /// Detect the family of a probe and mount the resolver over it.
    pub fn from_probe(probe: &NixProbe) -> Self {
        Self::new(probe.detect())
    }

    fn root_cell(&self, path: &CellPath) -> Cell {
        let mut value = Map::new();
        value.insert("nix", self.nix_value());
        let value = DataValue::Map(value);
        let mut cell = Cell::new(path.clone(), CellKind::Configuration, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        cell.set_facet(Facet::Desc, DataValue::Str("host facts (sys)".to_string()));
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell
    }

    fn nix_value(&self) -> DataValue {
        let mut map = Map::new();
        map.insert("family", DataValue::Str(self.host.family.to_string()));
        map.insert("nixos", DataValue::Bool(self.host.nixos));
        map.insert("nix_darwin", DataValue::Bool(self.host.nix_darwin));
        map.insert("home_manager", DataValue::Bool(self.host.home_manager));
        map.insert(
            "package_manager",
            DataValue::Bool(self.host.package_manager),
        );
        map.insert(
            "evidence",
            DataValue::List(
                self.host
                    .evidence
                    .iter()
                    .map(|line| DataValue::Str(line.clone()))
                    .collect(),
            ),
        );
        map.insert(
            "profile_bins",
            DataValue::List(
                self.host
                    .profile_bins
                    .iter()
                    .map(|dir| DataValue::Str(dir.to_string_lossy().to_string()))
                    .collect(),
            ),
        );
        DataValue::Map(map)
    }

    fn nix_cell(&self, path: &CellPath) -> Cell {
        let value = self.nix_value();
        let mut cell = Cell::new(path.clone(), CellKind::Configuration, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!("nix host family `{}`", self.host.family)),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell
    }

    fn leaf_cell(&self, path: &CellPath, value: DataValue) -> Cell {
        let mut cell = Cell::new(path.clone(), CellKind::Configuration, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell
    }

    fn nix_child(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let key = segment_name(&path.segments[1]).unwrap_or_default();
        let map = match self.nix_value() {
            DataValue::Map(map) => map,
            _ => Map::new(),
        };
        match map.get(key) {
            Some(value) => Ok(self.leaf_cell(path, value.clone())),
            None => Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: map.iter().map(|(name, _)| name.to_string()).collect(),
            }),
        }
    }
}

fn segment_name(segment: &codex_proto::Segment) -> Option<&str> {
    match &segment.kind {
        SegmentKind::Key(name) => Some(name.as_str()),
        _ => None,
    }
}

impl Resolver for SysResolver {
    fn domain(&self) -> &'static str {
        "sys"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        if path.is_root() {
            return Ok(self.root_cell(path));
        }
        let name = segment_name(&path.segments[0]).unwrap_or_default();
        if name != "nix" {
            // every other `sys.*` node keeps the R1 absent-node contract that held while the
            // domain was registered absent (golden tests pin `sys.devices` as an absent node)
            return Ok(crate::mount::Mount::absent_cell(path));
        }
        if path.segments.len() == 1 {
            return Ok(self.nix_cell(path));
        }
        if path.segments.len() == 2 {
            return self.nix_child(path);
        }
        Err(CodexError::NotFound {
            path: path.to_string(),
            candidates: Vec::new(),
        })
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        if path.is_root() {
            let child = child_path(path, "nix");
            return Ok(vec![self.nix_cell(&child)]);
        }
        let name = segment_name(&path.segments[0]).unwrap_or_default();
        if name != "nix" || path.segments.len() > 1 {
            return Ok(Vec::new());
        }
        let DataValue::Map(map) = self.nix_value() else {
            return Ok(Vec::new());
        };
        let mut cells: Vec<Cell> = map
            .iter()
            .map(|(key, value)| {
                let child = child_path(path, key);
                self.leaf_cell(&child, value.clone())
            })
            .collect();
        cells.sort_by_key(|cell| cell.path.to_string());
        Ok(cells)
    }

    fn facets(&self, path: &CellPath, wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let mut cell = self.resolve(path)?;
        for &facet in wanted {
            if cell.facet_value(facet).is_some() || cell.facets.is_null(facet) {
                continue;
            }
            let reason = match facet {
                Facet::Size | Facet::Mtime | Facet::Ext => {
                    NullReason::not_applicable_to_facet(facet, CellKind::Configuration)
                }
                other => not_computed_in_m0(other, "sys"),
            };
            cell.set_null_facet(facet, reason);
        }
        Ok(cell.facets)
    }
}

// ───────────────────────────── the config view ─────────────────────────────

/// The `config` domain resolver: `config."<file>".<path>` resolved on demand by parsing the file
/// through the matching `codex-formats` adapter (`.nix` through the read-only `NixAdapter`, SR-13).
/// Reading only — a write goes through `codex-write`, which refuses `.nix`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ConfigViewResolver;

impl ConfigViewResolver {
    /// A new resolver.
    pub fn new() -> Self {
        Self
    }

    /// Parse a file through the adapter chosen by extension.
    fn load(file: &str) -> Result<(Arc<Document>, &'static str), CodexError> {
        let path = Path::new(file);
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_ascii_lowercase());
        let bytes = std::fs::read(path).map_err(|error| CodexError::NotFound {
            path: file.to_string(),
            candidates: vec![format!("cannot read the file: {error}")],
        })?;
        let (parsed, adapter_id) = match extension.as_deref() {
            Some("nix") => (NixAdapter::new().parse(&bytes), "nix"),
            Some("toml") => (TomlAdapter::new().parse(&bytes), "toml"),
            Some("json") => (JsonAdapter::new().parse(&bytes), "json"),
            Some("fish") => (FishAdapter::new().parse(&bytes), "fish"),
            _ => {
                return Err(CodexError::Coded(codex_proto::ErrorPayload::new(
                    codex_proto::ErrorCode::Unsupported,
                    format!("no config reader for `{file}`: unknown extension"),
                )));
            }
        };
        let document = parsed.map(Arc::new)?;
        Ok((document, adapter_id))
    }

    fn lookup(document: &Document, segments: &[String]) -> Option<DataValue> {
        let mut current = document.value();
        for segment in segments {
            match current {
                DataValue::Map(map) => current = map.get(segment)?,
                DataValue::List(items) => {
                    let index: usize = segment.parse().ok()?;
                    current = items.get(index)?;
                }
                _ => return None,
            }
        }
        Some(current.clone())
    }

    fn cell(&self, path: &CellPath, file: &str, value: DataValue, adapter_id: &str) -> Cell {
        let mut cell = Cell::new(path.clone(), CellKind::Configuration, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!("{adapter_id} config view of {file}")),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("file".to_string()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell
    }

    fn split(path: &CellPath) -> Result<(String, Vec<&str>), CodexError> {
        let Some(first) = path.segments.first() else {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            });
        };
        let file = segment_name(first)
            .ok_or_else(|| CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            })?
            .to_string();
        let rest = path
            .segments
            .iter()
            .skip(1)
            .filter_map(segment_name)
            .collect();
        Ok((file, rest))
    }
}

impl Resolver for ConfigViewResolver {
    fn domain(&self) -> &'static str {
        "config"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let (file, rest) = Self::split(path)?;
        if rest.is_empty() {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: vec![format!("config.\"{file}\".<path>")],
            });
        }
        let (document, adapter_id) = Self::load(&file)?;
        let segments: Vec<String> = rest.iter().map(|s| (*s).to_string()).collect();
        match Self::lookup(&document, &segments) {
            Some(value) => Ok(self.cell(path, &file, value, adapter_id)),
            None => {
                // candidates: the keys of the deepest existing map on the way
                let mut current = document.value();
                for segment in &segments[..segments.len() - 1] {
                    match current {
                        DataValue::Map(map) => match map.get(segment) {
                            Some(next) => current = next,
                            None => break,
                        },
                        _ => break,
                    }
                }
                let candidates = match current {
                    DataValue::Map(map) => map.iter().map(|(k, _)| k.to_string()).collect(),
                    _ => Vec::new(),
                };
                Err(CodexError::NotFound {
                    path: path.to_string(),
                    candidates,
                })
            }
        }
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let (file, rest) = Self::split(path)?;
        let (document, adapter_id) = Self::load(&file)?;
        let segments: Vec<String> = rest.iter().map(|s| (*s).to_string()).collect();
        let Some(value) = Self::lookup(&document, &segments) else {
            return Ok(Vec::new());
        };
        let mut cells = Vec::new();
        match value {
            DataValue::Map(map) => {
                for (key, child_value) in map.iter() {
                    let child = child_path(path, key);
                    cells.push(self.cell(&child, &file, child_value.clone(), adapter_id));
                }
            }
            DataValue::List(items) => {
                for (index, item) in items.iter().enumerate() {
                    let child = child_path(path, &index.to_string());
                    cells.push(self.cell(&child, &file, item.clone(), adapter_id));
                }
            }
            _ => {}
        }
        cells.sort_by_key(|cell| cell.path.to_string());
        Ok(cells)
    }

    fn facets(&self, path: &CellPath, wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let mut cell = self.resolve(path)?;
        for &facet in wanted {
            if cell.facet_value(facet).is_some() || cell.facets.is_null(facet) {
                continue;
            }
            let reason = match facet {
                Facet::Size | Facet::Mtime | Facet::Ext => {
                    NullReason::not_applicable_to_facet(facet, CellKind::Configuration)
                }
                other => not_computed_in_m0(other, "config"),
            };
            cell.set_null_facet(facet, reason);
        }
        Ok(cell.facets)
    }
}
