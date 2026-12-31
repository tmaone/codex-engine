//! Per-binary env discovery cards (§10.5; R101, R102): `bin.<cmd>.env.<VAR>` resolves with its
//! tier.
//!
//! A card documents the environment variables one binary reads. Every entry carries a **tier** —
//! `documented` (a curated seed or the man page's ENVIRONMENT section) › `verified` (checked on
//! this host) › `observed` (seen at runtime) › `inferred` (guessed from a shared prefix like
//! `XDG_*`) — and the **source** on every entry. Merging keeps the best doc and the highest tier.

use std::collections::BTreeMap;
use std::path::Path;

use codex_proto::{Cell, CellKind, DataValue, Facet, NullReason};
use serde::{Deserialize, Serialize};

/// Where an entry's definition came from (§10.5): `documented` › `verified` › `observed` ›
/// `inferred`. Declared in ascending order so the derived `Ord` puts the more trustworthy tier
/// higher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    /// Guessed from a shared prefix or a sibling binary (`XDG_*`).
    Inferred,
    /// Seen in a runtime observation (the process's environment).
    Observed,
    /// Checked on this host (`man`/`--help` run, value verified).
    Verified,
    /// Curated seed or the man page's ENVIRONMENT section.
    Documented,
}

impl Tier {
    /// The word the view prints (`documented`, `verified`, `observed`, `inferred`).
    pub fn name(self) -> &'static str {
        match self {
            Tier::Documented => "documented",
            Tier::Verified => "verified",
            Tier::Observed => "observed",
            Tier::Inferred => "inferred",
        }
    }

    /// Parse a tier name.
    pub fn from_name(name: &str) -> Option<Tier> {
        Some(match name {
            "documented" => Tier::Documented,
            "verified" => Tier::Verified,
            "observed" => Tier::Observed,
            "inferred" => Tier::Inferred,
            _ => return None,
        })
    }

    /// The `@tier` integer a card cell carries: 0 for documented/verified, 1 for observed, 2 for
    /// inferred.
    pub fn cell_tier(self) -> i64 {
        match self {
            Tier::Documented | Tier::Verified => 0,
            Tier::Observed => 1,
            Tier::Inferred => 2,
        }
    }
}

fn default_ty() -> String {
    "Str".to_string()
}

/// One documented environment variable of a binary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvVarDoc {
    /// The variable name.
    pub name: String,
    /// The doc line: what the variable does.
    pub doc: String,
    /// The default when unset, when the doc gives one.
    #[serde(default)]
    pub default: Option<String>,
    /// The declared type label (`Str`, `Path`, `PathList`, `Bool`, …).
    #[serde(default = "default_ty")]
    pub ty: String,
    /// Known values, when the doc enumerates them.
    #[serde(default)]
    pub values: Vec<String>,
    /// Whether the value is a credential (masked everywhere, R103).
    #[serde(default)]
    pub secret: bool,
    /// The definition tier (§10.5).
    pub tier: Tier,
    /// The sources on every entry (`man rg ENVIRONMENT`, `curated`, `verified on host`, …).
    #[serde(default)]
    pub sources: Vec<String>,
}

/// The discovery card of one binary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvCard {
    /// The binary's name (`rg`, `git`, `ssh`, …).
    pub binary: String,
    /// The resolved path of the binary, when known.
    #[serde(default)]
    pub path: Option<String>,
    /// The variables the card documents.
    pub vars: Vec<EnvVarDoc>,
}

impl EnvCard {
    /// A card for `binary` with no entries yet.
    pub fn new(binary: &str) -> Self {
        Self {
            binary: binary.to_string(),
            path: None,
            vars: Vec::new(),
        }
    }

    /// The entry for `name`, if the card documents it.
    pub fn get(&self, name: &str) -> Option<&EnvVarDoc> {
        self.vars.iter().find(|var| var.name == name)
    }

    /// The highest tier any entry of the card carries.
    pub fn tier(&self) -> Option<Tier> {
        self.vars.iter().map(|var| var.tier).max()
    }

    /// Add or merge an entry: an existing name keeps the higher-tier doc, unions the sources and
    /// takes the highest tier.
    pub fn add(&mut self, var: EnvVarDoc) {
        if let Some(existing) = self.vars.iter_mut().find(|entry| entry.name == var.name) {
            let higher = var.tier > existing.tier;
            existing.tier = existing.tier.max(var.tier);
            if higher {
                existing.doc = var.doc;
            }
            for source in var.sources {
                if !existing.sources.contains(&source) {
                    existing.sources.push(source);
                }
            }
            if existing.default.is_none() {
                existing.default = var.default;
            }
            if var.secret {
                existing.secret = true;
            }
            if existing.values.is_empty() {
                existing.values = var.values;
            }
        } else {
            self.vars.push(var);
        }
        self.vars.sort_by(|a, b| a.name.cmp(&b.name));
    }
}

/// The store of discovery cards, keyed by binary name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardStore {
    /// The cards, sorted by binary name.
    pub cards: BTreeMap<String, EnvCard>,
}

impl CardStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert a card (replacing an existing one for the same binary).
    pub fn insert(&mut self, card: EnvCard) {
        self.cards.insert(card.binary.clone(), card);
    }

    /// The card for `binary`.
    pub fn get(&self, binary: &str) -> Option<&EnvCard> {
        self.cards.get(binary)
    }

    /// Load `*.json` discovery cards from `root` (each a JSON [`EnvCard`]) into the store; returns
    /// the number loaded.
    pub fn load_dir(&mut self, root: &Path) -> Result<usize, String> {
        let mut loaded = 0;
        let entries =
            std::fs::read_dir(root).map_err(|error| format!("{}: {error}", root.display()))?;
        for entry in entries {
            let entry = entry.map_err(|error| error.to_string())?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let card: EnvCard = serde_json::from_str(&text)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            self.insert(card);
            loaded += 1;
        }
        Ok(loaded)
    }

    /// The curated seed dictionary: a handful of common binaries (documented tier unless noted).
    pub fn seed() -> Self {
        let mut store = CardStore::new();
        let doc =
            |name: &str, doc: &str, ty: &str, default: Option<&str>, tier: Tier, source: &str| {
                EnvVarDoc {
                    name: name.to_string(),
                    doc: doc.to_string(),
                    default: default.map(str::to_string),
                    ty: ty.to_string(),
                    values: Vec::new(),
                    secret: false,
                    tier,
                    sources: vec![source.to_string()],
                }
            };
        let mut rg = EnvCard::new("rg");
        rg.add(doc(
            "RIPGREP_CONFIG_PATH",
            "A config file with one flag per line, read before any other arguments.",
            "Path",
            None,
            Tier::Documented,
            "man rg ENVIRONMENT",
        ));
        rg.add(doc(
            "RG_PREFIX",
            "Ignored outside the shell integration; kept for compatibility.",
            "Str",
            None,
            Tier::Inferred,
            "inferred from the rg changelog",
        ));
        store.insert(rg);

        let mut git = EnvCard::new("git");
        git.add(doc(
            "GIT_DIR",
            "Use this directory as the repository instead of discovering one.",
            "Path",
            None,
            Tier::Documented,
            "man git",
        ));
        git.add(doc(
            "GIT_PAGER",
            "The pager used for git output; overrides the `core.pager` config.",
            "Str",
            Some("less"),
            Tier::Documented,
            "man git",
        ));
        git.add(doc(
            "GIT_SSH_COMMAND",
            "The command git runs for ssh transport (`ssh -o BatchMode=yes` style).",
            "Str",
            Some("ssh"),
            Tier::Documented,
            "man git",
        ));
        store.insert(git);

        let mut ssh = EnvCard::new("ssh");
        ssh.add(doc(
            "SSH_AUTH_SOCK",
            "Path of the agent socket ssh uses for public-key authentication.",
            "Path",
            None,
            Tier::Documented,
            "man ssh",
        ));
        store.insert(ssh);

        let mut cargo = EnvCard::new("cargo");
        cargo.add(doc(
            "CARGO_HOME",
            "Where cargo keeps its registry, git checkouts and installed bins.",
            "Path",
            Some("~/.cargo"),
            Tier::Documented,
            "man cargo",
        ));
        cargo.add(doc(
            "RUSTUP_HOME",
            "The rustup toolchain directory that proxies consult.",
            "Path",
            Some("~/.rustup"),
            Tier::Documented,
            "rustup docs",
        ));
        cargo.add(doc(
            "CARGO_TARGET_DIR",
            "The shared build directory (default `<workspace>/target`).",
            "Path",
            None,
            Tier::Documented,
            "man cargo",
        ));
        store.insert(cargo);

        let mut brew = EnvCard::new("brew");
        brew.add(doc(
            "HOMEBREW_PREFIX",
            "The installation prefix Homebrew was installed under.",
            "Path",
            Some("/opt/homebrew"),
            Tier::Verified,
            "verified on host",
        ));
        brew.add(doc(
            "HOMEBREW_CACHE",
            "Where downloaded bottles and source tarballs are cached.",
            "Path",
            Some("~/Library/Caches/Homebrew"),
            Tier::Documented,
            "man brew",
        ));
        brew.add(doc(
            "HOMEBREW_NO_AUTO_UPDATE",
            "When set (non-empty), brew skips the automatic update before a formula step.",
            "Bool",
            None,
            Tier::Documented,
            "man brew",
        ));
        store.insert(brew);

        let mut fish = EnvCard::new("fish");
        fish.add(doc(
            "XDG_CONFIG_HOME",
            "The base directory for fish's config (`$XDG_CONFIG_HOME/fish/config.fish`).",
            "Path",
            Some("~/.config"),
            Tier::Documented,
            "fish docs",
        ));
        fish.add(doc(
            "XDG_DATA_HOME",
            "The base directory for fish's data, history and functions.",
            "Path",
            Some("~/.local/share"),
            Tier::Documented,
            "fish docs",
        ));
        store.insert(fish);

        let mut less = EnvCard::new("less");
        less.add(doc(
            "LESS",
            "Options prepended to every less command.",
            "Str",
            None,
            Tier::Documented,
            "man less",
        ));
        store.insert(less);

        let mut tmux = EnvCard::new("tmux");
        tmux.add(doc(
            "TMUX_TMPDIR",
            "Directory holding the tmux socket (default `/tmp`).",
            "Path",
            Some("/tmp"),
            Tier::Documented,
            "man tmux",
        ));
        tmux.add(doc(
            "TMUX",
            "Set by tmux itself inside a session (`socket,pid,index`).",
            "Str",
            None,
            Tier::Observed,
            "observed in this session",
        ));
        store.insert(tmux);

        let mut man = EnvCard::new("man");
        man.add(doc(
            "MANPAGER",
            "The pager `man` uses; falls back to PAGER, then `less`.",
            "Str",
            Some("less"),
            Tier::Documented,
            "man man",
        ));
        man.add(doc(
            "MANPATH",
            "Colon-separated list of man page search directories.",
            "PathList",
            None,
            Tier::Documented,
            "man man",
        ));
        store.insert(man);

        let mut curl = EnvCard::new("curl");
        curl.add(doc(
            "CURL_HOME",
            "Home directory for curl's `.curlrc`, when set (overrides `$HOME`).",
            "Path",
            None,
            Tier::Documented,
            "man curl",
        ));
        curl.add(doc(
            "CURL_CA_BUNDLE",
            "The CA bundle curl verifies TLS certificates against.",
            "Path",
            None,
            Tier::Documented,
            "man curl",
        ));
        store.insert(curl);

        let mut codex = EnvCard::new("codex");
        codex.add(doc(
            "CODEX_CONFIG_HOME",
            "Where codex reads `config.toml` and the theme files.",
            "Path",
            Some("~/.config/codex"),
            Tier::Documented,
            "codex docs",
        ));
        codex.add(doc(
            "CODEX_STATE_DIR",
            "Where codex keeps the write-gate state and caches.",
            "Path",
            Some("~/.local/state/codex"),
            Tier::Documented,
            "codex docs",
        ));
        codex.add(doc(
            "CODEX_LOG",
            "When set to `1`, codex logs tool and resolver timing to stderr.",
            "Bool",
            None,
            Tier::Documented,
            "codex docs",
        ));
        store.insert(codex);

        let mut editor = EnvCard::new("edit");
        editor.add(doc(
            "EDITOR",
            "The editor the prompt opens on `Ctrl+E`-style verbs.",
            "Str",
            Some("vi"),
            Tier::Documented,
            "posix",
        ));
        editor.add(doc(
            "VISUAL",
            "Preferred over EDITOR when set.",
            "Str",
            None,
            Tier::Documented,
            "posix",
        ));
        store.insert(editor);

        store
    }

    /// The view lines for a card: one line per entry with its doc, type, default, tier and source.
    pub fn lines(&self, binary: &str) -> Vec<String> {
        let Some(card) = self.get(binary) else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        lines.push(format!(
            "bin.{}.env · {} vars · tier {}",
            card.binary,
            card.vars.len(),
            card.tier().map(Tier::name).unwrap_or("none")
        ));
        for var in &card.vars {
            let default = var
                .default
                .as_deref()
                .map(|value| format!("  default: {value}"))
                .unwrap_or_default();
            let secret = if var.secret { "  @secret" } else { "" };
            lines.push(format!(
                "  {:<22} {:<8} {}  [{} · {}]{default}{secret}",
                var.name,
                var.ty,
                var.doc,
                var.tier.name(),
                var.sources.join(", "),
            ));
        }
        lines
    }

    /// The cell for `bin.<binary>.env` (`var = None`): a directory whose children are the card's
    /// variables; or `bin.<binary>.env.<VAR>`: an env cell carrying the doc, type, default,
    /// sources and the tier integer.
    pub fn cell(&self, binary: &str, var: Option<&str>) -> Option<Cell> {
        let card = self.get(binary)?;
        let cell_path = match var {
            None => codex_proto::parse_path(&format!("bin.{binary}.env")).ok()?,
            Some(name) => codex_proto::parse_path(&format!("bin.{binary}.env.{name}")).ok()?,
        };
        match var {
            None => {
                let mut cell = Cell::new(cell_path.clone(), CellKind::Directory, DataValue::Null);
                cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
                cell.set_facet(
                    Facet::Desc,
                    DataValue::Str(format!(
                        "discovery card env of bin.{binary}; {} vars; tier {}",
                        card.vars.len(),
                        card.tier().map(Tier::name).unwrap_or("none")
                    )),
                );
                cell.set_facet(Facet::DescOrigin, DataValue::Str("authored".to_string()));
                cell.set_facet(
                    Facet::Source,
                    DataValue::Str(format!(
                        "discovery:{}",
                        card.tier().map(Tier::name).unwrap_or("none")
                    )),
                );
                cell.set_facet(
                    Facet::Tier,
                    DataValue::Int(card.tier().map(Tier::cell_tier).unwrap_or(2)),
                );
                cell.set_null_facet(
                    Facet::Hash,
                    NullReason::not_computed("a discovery card has no file bytes of its own"),
                );
                Some(cell)
            }
            Some(name) => {
                let entry = card.get(name)?;
                let value = match (&entry.default, entry.secret) {
                    (_, true) => DataValue::Str(masked()),
                    (Some(default), false) => DataValue::Str(default.clone()),
                    (None, false) => DataValue::Null,
                };
                let mut cell = Cell::new(cell_path.clone(), CellKind::Env, value.clone());
                cell.set_facet(Facet::Value, value);
                cell.set_facet(Facet::Kind, CellKind::Env.to_value());
                cell.set_facet(Facet::Type, DataValue::Str(entry.ty.clone()));
                let values = if entry.values.is_empty() {
                    String::new()
                } else {
                    format!("; values: {}", entry.values.join(", "))
                };
                cell.set_facet(
                    Facet::Desc,
                    DataValue::Str(format!("{}{values}", entry.doc)),
                );
                cell.set_facet(Facet::DescOrigin, DataValue::Str("authored".to_string()));
                cell.set_facet(
                    Facet::Source,
                    DataValue::Str(format!("discovery:{}", entry.tier.name())),
                );
                cell.set_facet(Facet::Tier, DataValue::Int(entry.tier.cell_tier()));
                if entry.secret {
                    cell.set_facet(Facet::Secret, DataValue::Bool(true));
                }
                cell.set_null_facet(
                    Facet::Hash,
                    NullReason::not_computed(
                        "a discovery card entry is documentation, not a live value",
                    ),
                );
                Some(cell)
            }
        }
    }
}

/// The placeholder a secret entry shows in a cell (R103: masked everywhere).
fn masked() -> String {
    "••••••".to_string()
}

/// The state directory (`CODEX_STATE_DIR`, `$XDG_STATE_HOME/codex`, `~/.local/state/codex`).
pub fn state_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("CODEX_STATE_DIR")
        && !dir.is_empty()
    {
        return std::path::PathBuf::from(dir);
    }
    if let Ok(dir) = std::env::var("XDG_STATE_HOME")
        && !dir.is_empty()
    {
        return std::path::PathBuf::from(dir).join("codex");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    std::path::PathBuf::from(home).join(".local/state/codex")
}

fn which_on(program: &str, path_var: &str) -> Option<std::path::PathBuf> {
    for dir in path_var.split(':').filter(|dir| !dir.is_empty()) {
        let candidate = std::path::Path::new(dir).join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Scan `--help` text for a line naming `name`: the doc line and any admitted values
/// (`one of: a, b` or `(a|b|c)`), when present.
fn scan_help(text: &str, name: &str) -> Option<(String, Vec<String>)> {
    for line in text.lines() {
        let Some(index) = line.find(name) else {
            continue;
        };
        // word-ish boundary: the name must not be glued to another capital/word char before it
        if index > 0
            && line[..index]
                .chars()
                .last()
                .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            continue;
        }
        let after = line[index + name.len()..]
            .trim_start_matches([' ', '=', '-', ':', '\t'])
            .trim();
        let after = after.trim_start_matches(['=', '-', ':']).trim();
        if after.is_empty() {
            continue;
        }
        let doc: String = after.chars().take(240).collect();
        let lower = doc.to_ascii_lowercase();
        let mut values = Vec::new();
        if let Some(pos) = lower.find("one of") {
            let tail = &doc[pos + "one of".len()..];
            let tail = tail.trim_start_matches([':', ' ', '=']);
            let list = tail.split(['.', ';', '\n']).next().unwrap_or(tail);
            for item in list.split(',') {
                let item = item
                    .trim()
                    .trim_matches(|c| c == '`' || c == '"' || c == '\'');
                if !item.is_empty() && item.len() <= 24 && item.split_whitespace().count() == 1 {
                    values.push(item.to_string());
                }
            }
        } else if let Some(open) = doc.find('(')
            && let Some(close) = doc[open..].find(')')
        {
            let inner = &doc[open + 1..open + close];
            if inner.contains('|') {
                for item in inner.split('|') {
                    let item = item.trim();
                    if !item.is_empty() {
                        values.push(item.to_string());
                    }
                }
            }
        }
        return Some((doc, values));
    }
    None
}

/// The deterministic `--help` probe for an environment variable without a curated card (T185):
/// guess the program (`GIT_DIR` → `git`, else the lowercase name), run `<program> --help`, find
/// the line naming the variable and its admitted values, and cache the answer under
/// `<state>/cards/env-<name>.json` keyed by the BLAKE3 hash of the help text (a changed help
/// text re-probes). Never a model call; an unprobeable name is an error carrying the reason.
pub fn probe_doc(name: &str, path_var: &str) -> Result<EnvVarDoc, String> {
    let mut programs: Vec<String> = Vec::new();
    if let Some((prefix, _)) = name.split_once('_') {
        let program = prefix.to_ascii_lowercase();
        if !program.is_empty() {
            programs.push(program);
        }
    }
    programs.push(name.to_ascii_lowercase());
    let cache_path = state_dir()
        .join("cards")
        .join(format!("env-{}.json", name.to_ascii_lowercase()));
    let mut tried: Vec<String> = Vec::new();
    for program in programs {
        let Some(bin) = which_on(&program, path_var) else {
            tried.push(format!("`{program}` is not on PATH"));
            continue;
        };
        let output = match std::process::Command::new(&bin).arg("--help").output() {
            Ok(output) => output,
            Err(error) => {
                tried.push(format!("`{program} --help` did not run: {error}"));
                continue;
            }
        };
        let mut text = String::from_utf8_lossy(&output.stdout).to_string();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        let hash = blake3::hash(text.as_bytes()).to_hex().to_string();
        if let Ok(cached) = std::fs::read_to_string(&cache_path)
            && let Ok(value) = serde_json::from_str::<serde_json::Value>(&cached)
            && value["hash"].as_str() == Some(hash.as_str())
            && let Some(doc) = value["doc"].as_str()
        {
            let values = value["values"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            return Ok(EnvVarDoc {
                name: name.to_string(),
                doc: doc.to_string(),
                default: None,
                ty: "Str".to_string(),
                values,
                secret: false,
                tier: Tier::Documented,
                sources: vec![format!(
                    "probe: {program} --help (cached, hash {})",
                    &hash[..12.min(hash.len())]
                )],
            });
        }
        if let Some((doc, values)) = scan_help(&text, name) {
            if let Some(parent) = cache_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let cached = serde_json::json!({
                "hash": hash,
                "program": program,
                "doc": doc,
                "values": values,
            });
            let _ = std::fs::write(&cache_path, cached.to_string());
            return Ok(EnvVarDoc {
                name: name.to_string(),
                doc,
                default: None,
                ty: "Str".to_string(),
                values,
                secret: false,
                tier: Tier::Documented,
                sources: vec![format!(
                    "probe: {program} --help (hash {})",
                    &hash[..12.min(hash.len())]
                )],
            });
        }
        tried.push(format!("`{program} --help` does not mention `{name}`"));
    }
    Err(format!(
        "no discovery card declares `{name}`; the --help probe found nothing ({})",
        tried.join("; ")
    ))
}
