//! §7.8 resolution layers: the closed six-name vocabulary, the single admin/vendor ↔ user pair
//! table, and the layer stack helpers shared by every resolver.
//!
//! The vocabulary is closed (`os_default`, `declaration`, `package`, `admin`, `user`, `env`).
//! Precedence is the total order `os_default(0) < package(2) < admin(3) < user(4) < env(5)`;
//! `declaration` sits outside it: it constrains, never supplies, and is never shadowed. A node's
//! `@layers` is the ordered list `[{layer, source, value, shadowed}]`; `@layer` names the winning
//! layer; `@value` is the winner's value (single-valued keys: last layer wins). Nothing is merged
//! here — merges are per domain and marked by that domain.
//!
//! The pair table is data (`PAIR_TABLE`), not code per domain. `siblings(path)` looks a path up
//! against it and returns the counterpart on the other side, with `~` expanded from `HOME` and
//! the XDG user roots honoured from `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME` and
//! `XDG_CACHE_HOME` (only when absolute); the `/etc` row's admin side honours
//! `SYSTEM_CONFIG_DIRS` (falling back to `XDG_CONFIG_DIRS`, then `/etc`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use codex_proto::{Cell, DataValue, Facet, Map};
use serde::{Deserialize, Serialize};

use crate::host::Host;

/// The six §7.8 resolution layers, closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    /// What the OS or vendor ships on a clean install (`/bin/zsh`, `/etc/paths`).
    OsDefault,
    /// A set that says what is legal or supported (`/etc/shells`); constrains, never supplies.
    Declaration,
    /// A default installed by a package, owned by it.
    Package,
    /// A machine administrator's override.
    Admin,
    /// The account's own configuration.
    User,
    /// A per-process override (`$SHELL`, the daemon's `PATH`).
    Env,
}

impl Layer {
    /// The six layers in display (table) order; `declaration` sits between `os_default` and
    /// `package`, outside the precedence chain.
    pub const ALL: [Layer; 6] = [
        Layer::OsDefault,
        Layer::Declaration,
        Layer::Package,
        Layer::Admin,
        Layer::User,
        Layer::Env,
    ];

    /// The snake_case name (`os_default`, `declaration`, `package`, `admin`, `user`, `env`).
    pub const fn name(self) -> &'static str {
        match self {
            Layer::OsDefault => "os_default",
            Layer::Declaration => "declaration",
            Layer::Package => "package",
            Layer::Admin => "admin",
            Layer::User => "user",
            Layer::Env => "env",
        }
    }

    /// The precedence score of a supplying layer: `os_default` 0, `package` 2, `admin` 3,
    /// `user` 4, `env` 5. `declaration` sits outside the order and returns `None`.
    pub const fn precedence(self) -> Option<u8> {
        match self {
            Layer::OsDefault => Some(0),
            Layer::Package => Some(2),
            Layer::Admin => Some(3),
            Layer::User => Some(4),
            Layer::Env => Some(5),
            Layer::Declaration => None,
        }
    }

    /// The display order in `@layers` (the §7.8 table row: 0 … 5 with `declaration` at 1).
    pub const fn table_order(self) -> u8 {
        match self {
            Layer::OsDefault => 0,
            Layer::Declaration => 1,
            Layer::Package => 2,
            Layer::Admin => 3,
            Layer::User => 4,
            Layer::Env => 5,
        }
    }

    /// Whether this layer beats `other` in precedence.
    ///
    /// `declaration` never wins; any supplying layer beats it. Supplying layers compare by the
    /// total order `os_default < package < admin < user < env`.
    pub const fn wins_over(self, other: Layer) -> bool {
        match (self.precedence(), other.precedence()) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some(a), Some(b)) => a > b,
        }
    }
}

/// One entry of a node's layer stack: `{layer, source, value, shadowed}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerEntry {
    /// The layer this entry belongs to.
    pub layer: Layer,
    /// Where the value came from (a file path, a command, or a source label).
    pub source: String,
    /// The value contributed by this layer.
    pub value: DataValue,
    /// Whether this entry lost to the winning layer. A `declaration` entry is never shadowed.
    pub shadowed: bool,
}

impl LayerEntry {
    /// A new entry, initially not marked shadowed (`layers_of` computes the flag).
    pub fn new(layer: Layer, source: impl Into<String>, value: DataValue) -> Self {
        Self {
            layer,
            source: source.into(),
            value,
            shadowed: false,
        }
    }

    /// The §7.8 `@layers` JSON-object form, with keys in order `layer, source, value, shadowed`.
    pub fn to_data_value(&self) -> DataValue {
        let mut map = Map::with_capacity(4);
        map.insert("layer", DataValue::Str(self.layer.name().to_string()));
        map.insert("source", DataValue::Str(self.source.clone()));
        map.insert("value", self.value.clone());
        map.insert("shadowed", DataValue::Bool(self.shadowed));
        DataValue::Map(map)
    }
}

impl From<&LayerEntry> for LayerEntry {
    fn from(entry: &LayerEntry) -> Self {
        entry.clone()
    }
}

/// Order a layer stack by precedence (table order), computing `shadowed`:
///
/// * `declaration` entries are never shadowed (`shadowed: false`);
/// * every supplying entry except the last entry of the highest supplying layer is shadowed.
///
/// The input order is preserved within one layer (stable sort). This is the `@layers` list:
/// `layers_of(node)`.
pub fn layers_of<I, E>(entries: I) -> Vec<LayerEntry>
where
    I: IntoIterator<Item = E>,
    E: Into<LayerEntry>,
{
    let mut entries: Vec<LayerEntry> = entries.into_iter().map(Into::into).collect();
    entries.sort_by_key(|entry| entry.layer.table_order());
    let winner = winning_index(&entries);
    for (index, entry) in entries.iter_mut().enumerate() {
        entry.shadowed = entry.layer != Layer::Declaration && Some(index) != winner;
    }
    entries
}

fn winning_index(entries: &[LayerEntry]) -> Option<usize> {
    let best = entries
        .iter()
        .filter_map(|entry| entry.layer.precedence())
        .max();
    if let Some(best) = best {
        return entries
            .iter()
            .rposition(|entry| entry.layer.precedence() == Some(best));
    }
    // A node whose only layer is a declaration (e.g. `shell.valid`) is the declaration itself;
    // a declaration never beats a supplying layer, as handled above.
    entries
        .iter()
        .rposition(|entry| entry.layer == Layer::Declaration)
}

/// The index and reference of the winning entry of an already-ordered stack.
pub fn winning_entry(entries: &[LayerEntry]) -> Option<&LayerEntry> {
    winning_index(entries).and_then(|index| entries.get(index))
}

/// The winning layer of an already-ordered stack.
pub fn winning_layer(entries: &[LayerEntry]) -> Option<Layer> {
    winning_entry(entries).map(|entry| entry.layer)
}

/// Set `@layers` and (when there is a winner) `@layer` on `cell` from `entries`, returning the
/// ordered stack. Resolvers use this once rather than re-deriving precedence.
pub fn apply_layers<I, E>(cell: &mut Cell, entries: I) -> Vec<LayerEntry>
where
    I: IntoIterator<Item = E>,
    E: Into<LayerEntry>,
{
    let entries = layers_of(entries);
    let layers_value = DataValue::List(
        entries
            .iter()
            .map(LayerEntry::to_data_value)
            .collect::<Vec<_>>(),
    );
    cell.set_facet(Facet::Layers, layers_value);
    if let Some(entry) = winning_entry(&entries) {
        cell.set_facet(Facet::Layer, DataValue::Str(entry.layer.name().to_string()));
    }
    entries
}

/// One row of the §7.8 rule-5 pair table: an admin/vendor root and its user counterpart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LayerPair {
    /// The admin/vendor root (e.g. `/etc`, `/usr/share`).
    pub admin: &'static str,
    /// The default user root with `~` (e.g. `~/.config`).
    pub user: &'static str,
    /// The XDG environment variable that overrides the user base, when one exists.
    pub xdg_env: Option<&'static str>,
    /// The subdirectory appended to an XDG base override (the `/usr/share/man` row's `man`).
    pub xdg_suffix: &'static str,
}

/// The one §7.8 rule-5 pair table (admin/vendor ↔ user), in spec row order.
pub const PAIR_TABLE: [LayerPair; 8] = [
    LayerPair {
        admin: "/etc",
        user: "~/.config",
        xdg_env: Some("XDG_CONFIG_HOME"),
        xdg_suffix: "",
    },
    LayerPair {
        admin: "/usr/share",
        user: "~/.local/share",
        xdg_env: Some("XDG_DATA_HOME"),
        xdg_suffix: "",
    },
    LayerPair {
        admin: "/usr/share/man",
        user: "~/.local/share/man",
        xdg_env: Some("XDG_DATA_HOME"),
        xdg_suffix: "man",
    },
    LayerPair {
        admin: "/Library/LaunchDaemons",
        user: "~/Library/LaunchAgents",
        xdg_env: None,
        xdg_suffix: "",
    },
    LayerPair {
        admin: "/Library/Preferences",
        user: "~/Library/Preferences",
        xdg_env: None,
        xdg_suffix: "",
    },
    LayerPair {
        admin: "/Library/Application Support",
        user: "~/Library/Application Support",
        xdg_env: None,
        xdg_suffix: "",
    },
    LayerPair {
        admin: "/var/lib",
        user: "~/.local/state",
        xdg_env: Some("XDG_STATE_HOME"),
        xdg_suffix: "",
    },
    LayerPair {
        admin: "/var/cache",
        user: "~/.cache",
        xdg_env: Some("XDG_CACHE_HOME"),
        xdg_suffix: "",
    },
];

/// The environment inputs for [`siblings_with`]: `HOME` and the XDG overrides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairEnv {
    /// The user's home directory used to expand `~`.
    pub home: PathBuf,
    /// `SYSTEM_CONFIG_DIRS` (or `XDG_CONFIG_DIRS`) entries for the `/etc` row's admin side.
    pub system_config_dirs: Option<Vec<PathBuf>>,
    /// `XDG_CONFIG_HOME`, when set and absolute.
    pub config_home: Option<PathBuf>,
    /// `XDG_DATA_HOME`, when set and absolute.
    pub data_home: Option<PathBuf>,
    /// `XDG_STATE_HOME`, when set and absolute.
    pub state_home: Option<PathBuf>,
    /// `XDG_CACHE_HOME`, when set and absolute.
    pub cache_home: Option<PathBuf>,
}

impl PairEnv {
    /// A hermetic environment with no XDG overrides (`~` expands from `home`).
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self {
            home: home.into(),
            system_config_dirs: None,
            config_home: None,
            data_home: None,
            state_home: None,
            cache_home: None,
        }
    }

    /// Read the environment variables from the process.
    pub fn from_process() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        let mut lookup = BTreeMap::new();
        for name in [
            "SYSTEM_CONFIG_DIRS",
            "XDG_CONFIG_DIRS",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "XDG_CACHE_HOME",
        ] {
            if let Ok(value) = std::env::var(name) {
                lookup.insert(name.to_string(), value);
            }
        }
        Self::from_lookup(home, &lookup)
    }

    /// Read the environment variables from a [`Host`] snapshot.
    pub fn from_host(host: &Host) -> Self {
        Self::from_lookup(host.home.clone(), &host.env)
    }

    fn from_lookup(home: PathBuf, env: &BTreeMap<String, String>) -> Self {
        let absolute = |name: &str| {
            env.get(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        let config_dirs = env
            .get("SYSTEM_CONFIG_DIRS")
            .or_else(|| env.get("XDG_CONFIG_DIRS"))
            .map(|raw| {
                std::env::split_paths(&std::ffi::OsString::from(raw))
                    .filter(|path| path.is_absolute())
                    .collect::<Vec<_>>()
            })
            .filter(|paths| !paths.is_empty());
        Self {
            home,
            system_config_dirs: config_dirs,
            config_home: absolute("XDG_CONFIG_HOME"),
            data_home: absolute("XDG_DATA_HOME"),
            state_home: absolute("XDG_STATE_HOME"),
            cache_home: absolute("XDG_CACHE_HOME"),
        }
    }

    /// Set `SYSTEM_CONFIG_DIRS` entries for the `/etc` row's admin side.
    pub fn with_system_config_dirs(mut self, dirs: Vec<PathBuf>) -> Self {
        self.system_config_dirs = Some(dirs);
        self
    }

    /// Set `XDG_CONFIG_HOME`.
    pub fn with_config_home(mut self, path: impl Into<PathBuf>) -> Self {
        self.config_home = Some(path.into());
        self
    }

    /// Set `XDG_DATA_HOME`.
    pub fn with_data_home(mut self, path: impl Into<PathBuf>) -> Self {
        self.data_home = Some(path.into());
        self
    }

    /// Set `XDG_STATE_HOME`.
    pub fn with_state_home(mut self, path: impl Into<PathBuf>) -> Self {
        self.state_home = Some(path.into());
        self
    }

    /// Set `XDG_CACHE_HOME`.
    pub fn with_cache_home(mut self, path: impl Into<PathBuf>) -> Self {
        self.cache_home = Some(path.into());
        self
    }

    fn user_root(&self, pair: &LayerPair) -> PathBuf {
        match pair.xdg_env {
            Some("XDG_CONFIG_HOME") if self.config_home.is_some() => self
                .config_home
                .clone()
                .unwrap_or_else(|| self.home.join(".config")),
            Some("XDG_DATA_HOME") if self.data_home.is_some() => {
                let base = self
                    .data_home
                    .clone()
                    .unwrap_or_else(|| self.home.join(".local/share"));
                if pair.xdg_suffix.is_empty() {
                    base
                } else {
                    base.join(pair.xdg_suffix)
                }
            }
            Some("XDG_STATE_HOME") if self.state_home.is_some() => self
                .state_home
                .clone()
                .unwrap_or_else(|| self.home.join(".local/state")),
            Some("XDG_CACHE_HOME") if self.cache_home.is_some() => self
                .cache_home
                .clone()
                .unwrap_or_else(|| self.home.join(".cache")),
            _ => expand_tilde(pair.user, &self.home),
        }
    }

    fn admin_bases(&self, pair: &LayerPair) -> Vec<PathBuf> {
        if pair.admin == "/etc"
            && let Some(dirs) = &self.system_config_dirs
        {
            return dirs.clone();
        }
        vec![PathBuf::from(pair.admin)]
    }
}

fn expand_tilde(path: &str, home: &Path) -> PathBuf {
    if path == "~" {
        return home.to_path_buf();
    }
    if let Some(rest) = path.strip_prefix("~/") {
        return home.join(rest);
    }
    PathBuf::from(path)
}

fn lookup_siblings(path: &Path, env: &PairEnv) -> Option<PathBuf> {
    let expanded = if let Some(text) = path.to_str() {
        expand_tilde(text, &env.home)
    } else {
        path.to_path_buf()
    };
    for pair in &PAIR_TABLE {
        let user_root = env.user_root(pair);
        let admin_bases = env.admin_bases(pair);
        for admin in &admin_bases {
            if let Ok(relative) = expanded.strip_prefix(admin) {
                return Some(if relative.as_os_str().is_empty() {
                    user_root.clone()
                } else {
                    user_root.join(relative)
                });
            }
        }
        if let Ok(relative) = expanded.strip_prefix(&user_root) {
            let admin = admin_bases.first()?;
            return Some(if relative.as_os_str().is_empty() {
                admin.clone()
            } else {
                admin.join(relative)
            });
        }
    }
    None
}

/// The admin/vendor ↔ user counterpart of `path` from the §7.8 pair table, using the process
/// environment (`HOME`, the XDG variables and `SYSTEM_CONFIG_DIRS`) and expanding `~`.
///
/// Returns the counterpart in the other direction (admin → user, user → admin), or `None` when
/// `path` is under no row.
pub fn siblings(path: &Path) -> Option<PathBuf> {
    lookup_siblings(path, &PairEnv::from_process())
}

/// [`siblings`] with an explicit [`PairEnv`] (hermetic tests and callers holding a `Host`).
pub fn siblings_with(path: &Path, env: &PairEnv) -> Option<PathBuf> {
    lookup_siblings(path, env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use codex_proto::CellPath;

    fn entry(layer: Layer, value: &str) -> LayerEntry {
        LayerEntry::new(
            layer,
            format!("source-{}", layer.name()),
            DataValue::Str(value.to_string()),
        )
    }

    #[test]
    fn declaration_never_beats_a_supplying_layer() {
        assert!(!Layer::Declaration.wins_over(Layer::OsDefault));
        assert!(!Layer::Declaration.wins_over(Layer::Env));
        assert!(Layer::User.wins_over(Layer::Declaration));
        assert!(Layer::Env.wins_over(Layer::User));
        assert!(Layer::User.wins_over(Layer::Admin));
        assert!(Layer::Admin.wins_over(Layer::Package));
        assert!(Layer::Package.wins_over(Layer::OsDefault));
    }

    #[test]
    fn layers_of_orders_marks_shadowed_and_keeps_declarations_unshadowed() {
        let ordered = layers_of(vec![
            entry(Layer::Env, "env"),
            entry(Layer::User, "user"),
            entry(Layer::OsDefault, "os"),
            entry(Layer::Declaration, "decl"),
            entry(Layer::Admin, "admin"),
            entry(Layer::Package, "pkg"),
        ]);
        let names: Vec<&str> = ordered.iter().map(|e| e.layer.name()).collect();
        assert_eq!(
            names,
            vec![
                "os_default",
                "declaration",
                "package",
                "admin",
                "user",
                "env"
            ]
        );
        assert_eq!(winning_layer(&ordered), Some(Layer::Env));
        assert!(!ordered[5].shadowed);
        assert!(!ordered[1].shadowed, "declaration is never shadowed");
        assert!(ordered[0].shadowed);
        assert!(ordered[2].shadowed);
        assert!(ordered[3].shadowed);
        assert!(ordered[4].shadowed);
    }

    #[test]
    fn apply_layers_sets_layer_and_layers_facets() {
        let mut cell = Cell::new(
            "shell.default".parse::<CellPath>().expect("path"),
            codex_proto::CellKind::Shell,
            DataValue::Path("/bin/fish".into()),
        );
        let ordered = apply_layers(
            &mut cell,
            vec![entry(Layer::OsDefault, "os"), entry(Layer::User, "user")],
        );
        assert_eq!(ordered.len(), 2);
        assert_eq!(
            cell.facet_value(Facet::Layer),
            Some(&DataValue::Str("user".into()))
        );
        match cell.facet_value(Facet::Layers) {
            Some(DataValue::List(items)) => assert_eq!(items.len(), 2),
            other => panic!("expected layers list, got {other:?}"),
        }
    }
}
