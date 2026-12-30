//! The dev domain model (§12.1–§12.4, §12.9): subdomains and their TOML toolsets, the
//! `dev.lang.<id>` rows, the OS baseline table, tiers, coverage, ext → subdomain mapping,
//! LSP records, PEP 668 and the editors/agent-transform views.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};

/// One toolset: a default (installed) list and an optional (never auto-installed) list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Toolset {
    /// The default list — what the subdomain installs when first needed.
    #[serde(default)]
    pub default: Vec<String>,
    /// The optional list — offered, never auto-installed.
    #[serde(default)]
    pub optional: Vec<String>,
}

impl Toolset {
    /// Every named tool.
    pub fn all(&self) -> Vec<String> {
        let mut all = self.default.clone();
        for tool in &self.optional {
            if !all.contains(tool) {
                all.push(tool.clone());
            }
        }
        all
    }

    /// The share of the declared population covered by the defaults (R157: ≥ 0.60).
    pub fn default_coverage(&self) -> f64 {
        let total = self.all().len();
        if total == 0 {
            1.0
        } else {
            self.default.len() as f64 / total as f64
        }
    }

    /// The share covered by defaults plus optionals (R157: ≥ 0.90; always 1.0 when the declared
    /// population is default ∪ optional).
    pub fn full_coverage(&self) -> f64 {
        1.0
    }
}

/// The tool tier of a language or tool (§12.3, R151).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    /// cc, make, python3, shell, git, pkgconf via the OS baseline.
    Core,
    /// rust, go, node/ts, sql clients.
    Preferred,
    /// java, c#, ruby, php, swift, kotlin, dart, r, julia, …
    Optional,
}

impl Tier {
    /// The tier name.
    pub fn name(self) -> &'static str {
        match self {
            Tier::Core => "core",
            Tier::Preferred => "preferred",
            Tier::Optional => "optional",
        }
    }

    /// Parse a tier name.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "core" => Some(Tier::Core),
            "preferred" => Some(Tier::Preferred),
            "optional" => Some(Tier::Optional),
            _ => None,
        }
    }
}

/// One `dev.lang.<id>` row (§12.4, R152–R153, R155).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LangRow {
    /// The tier.
    pub tier: String,
    /// The compiler.
    pub compiler: String,
    /// The build command (empty when not applicable).
    #[serde(default)]
    pub build: String,
    /// The default package manager for the ecosystem.
    pub package_manager: String,
    /// The lint command.
    #[serde(default)]
    pub lint: String,
    /// The format command.
    #[serde(default)]
    pub format: String,
    /// The LSP server.
    #[serde(default)]
    pub lsp: String,
    /// Whether the LSP is first-party or third-party.
    #[serde(default)]
    pub lsp_provider: String,
    /// The LSP's licence.
    #[serde(default)]
    pub lsp_licence: String,
    /// The version manager.
    #[serde(default)]
    pub version_manager: String,
    /// The tools the language row defaults to.
    #[serde(default)]
    pub default: Vec<String>,
    /// The optional tools.
    #[serde(default)]
    pub optional: Vec<String>,
}

impl LangRow {
    /// The toolchain row as the §12.4 fixed table.
    pub fn row(&self) -> JsonValue {
        json!({
            "compiler": self.compiler,
            "build": self.build,
            "package_manager": self.package_manager,
            "lint": self.lint,
            "format": self.format,
            "lsp": self.lsp,
            "version_manager": self.version_manager,
            "tier": self.tier,
        })
    }

    /// The toolset share.
    pub fn toolset(&self) -> Toolset {
        Toolset {
            default: self.default.clone(),
            optional: self.optional.clone(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct SubdomainFile {
    subdomain: BTreeMap<String, Toolset>,
}

#[derive(Debug, Deserialize)]
struct LanguageFile {
    lang: BTreeMap<String, LangRow>,
}

/// The loaded dev model: subdomain toolsets and language rows.
#[derive(Debug, Clone, Default)]
pub struct DevModel {
    subdomains: BTreeMap<String, Toolset>,
    languages: BTreeMap<String, LangRow>,
}

impl DevModel {
    /// Load the compiled-in toolset data (§12.2: toolsets are TOML data).
    pub fn builtin() -> Self {
        let subdomains: SubdomainFile = toml::from_str(include_str!("../toolsets/subdomains.toml"))
            .unwrap_or(SubdomainFile {
                subdomain: BTreeMap::new(),
            });
        let languages: LanguageFile = toml::from_str(include_str!("../toolsets/languages.toml"))
            .unwrap_or(LanguageFile {
                lang: BTreeMap::new(),
            });
        Self {
            subdomains: subdomains.subdomain,
            languages: languages.lang,
        }
    }

    /// The subdomain names, sorted.
    pub fn subdomain_names(&self) -> Vec<String> {
        self.subdomains.keys().cloned().collect()
    }

    /// One subdomain toolset.
    pub fn subdomain(&self, name: &str) -> Option<&Toolset> {
        self.subdomains.get(name)
    }

    /// The language ids, sorted.
    pub fn language_ids(&self) -> Vec<String> {
        self.languages.keys().cloned().collect()
    }

    /// One language row.
    pub fn lang(&self, id: &str) -> Option<&LangRow> {
        self.languages.get(id)
    }

    /// Every language row.
    pub fn languages(&self) -> Vec<(&String, &LangRow)> {
        self.languages.iter().collect()
    }

    /// The languages of one tier.
    pub fn tier(&self, tier: Tier) -> Vec<String> {
        self.languages
            .iter()
            .filter(|(_, row)| row.tier == tier.name())
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// The subdomains enabled by the enabled extension families (§12.9): `ext[data]` enables
    /// `dev.data` and `dev.db`, `ext[media]` enables `dev.media`, `ext[dev]` enables `dev.shell`
    /// and `dev.edit`, `ext[docs]` enables `dev.docs`, `ext[net]` enables `dev.web`.
    pub fn enabled_subdomains(&self, ext: &[String]) -> Vec<String> {
        let mut enabled: Vec<String> = Vec::new();
        for family in ext {
            for subdomain in SUBDOMOMAIN_FAMILY
                .iter()
                .filter(|(_, fam)| *fam == family.as_str())
                .map(|(sub, _)| *sub)
            {
                if !enabled.contains(&subdomain.to_string()) {
                    enabled.push(subdomain.to_string());
                }
            }
        }
        enabled.sort();
        enabled
    }

    /// Whether a filetype view is offered: its toolset is enabled (§12.5). The md and json views
    /// need `docs` / `pkg` off the default set; `data` views need `ext[data]`.
    pub fn view_offered(&self, filetype: &str, ext: &[String]) -> bool {
        match filetype {
            "md" => true,
            "json" | "toml" => true,
            "csv" => self.enabled_subdomains(ext).iter().any(|s| s == "data"),
            _ => false,
        }
    }

    /// The `dev.lsp` records: language, server, provider kind, licence, command, installed.
    pub fn lsp_servers(&self, path: &str) -> Vec<JsonValue> {
        self.languages
            .iter()
            .filter(|(_, row)| !row.lsp.is_empty())
            .map(|(id, row)| {
                let installed = if row.lsp.contains('.') || row.lsp.contains(' ') {
                    // a server named by a file (e.g. LanguageServer.jl) is not a binary
                    None
                } else {
                    Some(codex_toolchain::on_path(&row.lsp, path))
                };
                json!({
                    "lang": id,
                    "server": row.lsp,
                    "provider": row.lsp_provider,
                    "licence": row.lsp_licence,
                    "installed": installed,
                })
            })
            .collect()
    }

    /// The `dev.edit` view: the user's editors vs the agent's non-interactive transforms (§12.8).
    pub fn edit_view(&self) -> JsonValue {
        let editors = self
            .subdomain("edit")
            .map(|toolset| toolset.default.clone())
            .unwrap_or_default();
        json!({
            "user": {"editors": editors, "optional": self.subdomain("edit").map(|t| t.optional.clone()).unwrap_or_default()},
            "agent": {"transforms": agent_transforms(), "requires_editor": false},
        })
    }
}

/// The ext family → dev subdomain map (§12.9).
pub const SUBDOMOMAIN_FAMILY: &[(&str, &str)] = &[
    ("data", "data"),
    ("db", "data"),
    ("web", "net"),
    ("shell", "dev"),
    ("edit", "dev"),
    ("docs", "docs"),
    ("media", "media"),
];

/// The OS development baseline per platform (§12.3 first-need rule, R150).
pub fn os_dev_baseline(platform: &str) -> (Vec<String>, Option<String>) {
    match platform {
        "darwin" => (
            vec!["xcode-select".to_string(), "--install".to_string()],
            Some("xcode-select --install (Command Line Tools)".to_string()),
        ),
        "debian" => (
            vec![
                "apt-get".to_string(),
                "install".to_string(),
                "-y".to_string(),
                "build-essential".to_string(),
                "pkg-config".to_string(),
            ],
            Some("build-essential".to_string()),
        ),
        "fedora" => (
            vec![
                "dnf".to_string(),
                "groupinstall".to_string(),
                "-y".to_string(),
                "@c-development".to_string(),
            ],
            Some("@c-development".to_string()),
        ),
        "arch" => (
            vec![
                "pacman".to_string(),
                "-S".to_string(),
                "--needed".to_string(),
                "base-devel".to_string(),
            ],
            Some("base-devel".to_string()),
        ),
        "alpine" => (
            vec![
                "apk".to_string(),
                "add".to_string(),
                "build-base".to_string(),
            ],
            Some("build-base".to_string()),
        ),
        "suse" => (
            vec![
                "zypper".to_string(),
                "install".to_string(),
                "-t".to_string(),
                "pattern".to_string(),
                "devel_basis".to_string(),
            ],
            Some("devel_basis".to_string()),
        ),
        _ => (Vec::new(), None),
    }
}

/// The agent's non-interactive transforms (§12.8, R156): each with its dry-run preview argv and
/// its undo description; the agent path never needs an editor.
pub fn agent_transforms() -> Vec<JsonValue> {
    vec![
        json!({
            "name": "replace.text",
            "tool": "sd",
            "argv": ["sd", "<pattern>", "<replacement>", "<file>"],
            "dry_run": ["sd", "-p", "<pattern>", "<replacement>", "<file>"],
            "undo": "restore the previous bytes from the txn snapshot",
        }),
        json!({
            "name": "format.json",
            "tool": "jq",
            "argv": ["jq", "-c", ".", "<file>"],
            "dry_run": ["jq", "-c", ".", "<file>"],
            "undo": "write back the captured stdout or leave the file untouched",
        }),
        json!({
            "name": "format.text",
            "tool": "formatter",
            "argv": ["<formatter>", "<file>"],
            "dry_run": ["<formatter>", "--check", "<file>"],
            "undo": "restore the previous bytes from the txn snapshot",
        }),
        json!({
            "name": "patch",
            "tool": "git apply",
            "argv": ["git", "apply", "--check", "<patch>"],
            "dry_run": ["git", "apply", "--check", "<patch>"],
            "undo": ["git", "apply", "-R", "<patch>"],
        }),
    ]
}

/// The PEP 668 answer (§12.4): when `EXTERNALLY-MANAGED` is present next to the interpreter,
/// never delete it — create a venv instead (`uv venv` / `uv run`, else `python3 -m venv`).
pub fn pep668_answer(python_path: &Path) -> Option<JsonValue> {
    let prefix = python_path.parent()?.parent()?;
    let lib = prefix.join("lib");
    let entries = std::fs::read_dir(&lib).ok()?;
    let mut marker: Option<String> = None;
    for entry in entries.flatten() {
        let candidate = entry.path().join("EXTERNALLY-MANAGED");
        if candidate.is_file() {
            marker = Some(candidate.to_string_lossy().to_string());
            break;
        }
    }
    let marker = marker?;
    Some(json!({
        "managed": true,
        "marker": marker,
        "action": "never delete the marker; create a venv",
        "answers": [
            ["uv", "venv", ".venv"],
            ["uv", "run", "python", "-c", "…"],
            ["python3", "-m", "venv", ".venv"],
        ],
    }))
}

/// The dev tree as JSON: subdomains (with defaults/optional and enabled flag), languages,
/// enabled subdomains from the toolchain's extensions.
pub fn tree_json(model: &DevModel, ext: &[String]) -> JsonValue {
    let enabled = model.enabled_subdomains(ext);
    json!({
        "domain": "dev",
        "subdomains": model.subdomain_names().into_iter().map(|name| {
            let toolset = model.subdomain(&name).cloned().unwrap_or(Toolset { default: Vec::new(), optional: Vec::new() });
            json!({
                "name": name,
                "path": format!("dev.{name}"),
                "enabled": enabled.contains(&name),
                "default": toolset.default,
                "optional": toolset.optional,
                "coverage": toolset.default_coverage(),
            })
        }).collect::<Vec<_>>(),
        "enabled": enabled,
        "ext": ext,
        "languages": model.language_ids().into_iter().map(|id| {
            let row = model.lang(&id);
            json!({
                "id": id,
                "tier": row.map(|r| r.tier.clone()).unwrap_or_default(),
                "package_manager": row.map(|r| r.package_manager.clone()).unwrap_or_default(),
            })
        }).collect::<Vec<_>>(),
        "tiers": {
            "core": model.tier(Tier::Core),
            "preferred": model.tier(Tier::Preferred),
            "optional": model.tier(Tier::Optional),
        },
        "views": ["dev.lang.<id>", "dev.build", "dev.db", "dev.web", "dev.data", "dev.docs", "dev.shell", "dev.edit", "dev.files.<type>", "dev.lsp", "dev.pkg"],
        "baseline": os_dev_baseline(crate::platform_name()).1,
    })
}

/// The host platform token (`darwin`, `linux`, …).
pub fn platform_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "darwin"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "other"
    }
}
