//! The codex home (§6.3, D346, T203): **one self-contained root** for every kind of user state.
//!
//! `CODEX_HOME` moves the root (default `~/.codex`); the subtrees of §6.3 are the only layout —
//! `config.toml`, `workspace.toml`, `init.codex`, `workspace.codex`, `providers.toml`, `agents/`,
//! `fn/`, `prompts/`, `routines/`, `domains/`, `profiles/`, `seeds/`, `models/`, `embeddings/`,
//! `index/`, `graph/`, `claims/`, `captures/`, `shares/`, `state/`, `cache/`, `logs/`.
//!
//! Two stated exceptions stay where they are: the **runtime** directory (sockets, locks; §6.3 —
//! `/run/codex` on Linux, `/var/run/codex` on macOS for the system scope, `$XDG_RUNTIME_DIR/codex`
//! or `$TMPDIR/codex` per user, never `/tmp`, checked against `sun_path`) and the read-only
//! **machine cache** (`/usr/local/var/codex`, `/var/lib/codex`). A project's `.codex/` stays
//! project-local.
//!
//! **Legacy compatibility** (deprecation window): the old per-kind variables (`CODEX_CONFIG_HOME`,
//! `CODEX_STATE_DIR`, `CODEX_CACHE_DIR`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME`,
//! `XDG_DATA_HOME`) are still honoured by the `*_root` resolvers — explicit overrides, each
//! naming `codex home migrate` in its one-time warning — and a legacy tree is read only where the
//! new path is absent. Without any override the default is the home subtree, never the XDG tree.
//!
//! Everything here is pure path arithmetic over a lookup closure, so callers that resolve against
//! a host environment (the graph's `Host`) and callers that read the process environment share
//! one rule; `fs` is touched only by `tree_exists` (the legacy compat read).

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The root override (§6.3): the whole codex home moves to this directory.
pub const HOME_ENV: &str = "CODEX_HOME";
/// The legacy state-dir variable — an alias kept for the deprecation window.
pub const STATE_ALIAS_ENV: &str = "CODEX_STATE_DIR";
/// The legacy config-root variable.
pub const CONFIG_ALIAS_ENV: &str = "CODEX_CONFIG_HOME";
/// The legacy cache-root variable.
pub const CACHE_ALIAS_ENV: &str = "CODEX_CACHE_DIR";
/// Session-dir override (a graph reader knob; not a root).
pub const SESSION_DIR_ENV: &str = "CODEX_SESSION_DIR";

/// The default home directory name under `$HOME`.
pub const HOME_DIR_NAME: &str = ".codex";

/// The tree root's mode (§6.3): owner-only.
pub const ROOT_MODE: u32 = 0o700;

/// A lookup over environment variables (`Some` = present and non-empty).
pub type Lookup<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Where the root came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeSource {
    /// `$CODEX_HOME`.
    Env(&'static str),
    /// `$HOME/.codex`.
    Default,
}

impl HomeSource {
    /// The short label `codex home path --json` prints.
    pub fn label(self) -> &'static str {
        match self {
            HomeSource::Env(name) => name,
            HomeSource::Default => "default",
        }
    }
}

/// The resolved codex home: the root and its provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    /// The root directory.
    pub root: PathBuf,
    /// Where the root came from.
    pub source: HomeSource,
}

/// Every subtree of §6.3 (the directories under the root).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dir {
    /// Authored agent definitions (`agents/<id>.toml`).
    Agents,
    /// Authored functions (`fn/`).
    Fn,
    /// Prompts (`prompts/`).
    Prompts,
    /// Routines (`routines/`).
    Routines,
    /// Domains (`domains/`).
    Domains,
    /// Profiles (`profiles/<name>/`).
    Profiles,
    /// The T0 seed cache (`seeds/`), rebuildable with `codex seed-sync`.
    Seeds,
    /// Model weights and manifests (`models/`), rebuildable by download.
    Models,
    /// The embed sidecar's own store (`embeddings/`), rebuildable by recompute.
    Embeddings,
    /// The search index (`index/`) — rebuildable.
    Index,
    /// The graph store (`graph/`) — irreplaceable.
    Graph,
    /// The claim ledger (`claims/`) — irreplaceable.
    Claims,
    /// The acquisition captures (`captures/`) — irreplaceable.
    Captures,
    /// Share blocks, manifests, mirrors (`shares/`) — irreplaceable locally.
    Shares,
    /// `daemon.json`, leases, audit, session journals, jobs, history (`state/`).
    State,
    /// The package-description corpus, eval sets, scratch (`cache/`) — prunable.
    Cache,
    /// Daemon and helper logs (`logs/`) — prunable.
    Logs,
    /// The netnode's own namespace (`net/`): node identity, roster, aliases, share manifests.
    Net,
}

/// How a subtree may be treated by `codex home prune`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retention {
    /// Authored configuration — never pruned.
    Authored,
    /// Rebuildable by a command — pruned only by `prune --deep`.
    Rebuildable,
    /// Rebuildable but expensive (models, embeddings) — never pruned by `home prune`.
    Expensive,
    /// Irreplaceable (graph, claims, captures, shares, state) — never pruned.
    Irreplaceable,
    /// Prunable at will.
    Prunable,
}

impl Dir {
    /// Every subtree, in the §6.3 table order.
    pub const ALL: [Dir; 18] = [
        Dir::Agents,
        Dir::Fn,
        Dir::Prompts,
        Dir::Routines,
        Dir::Domains,
        Dir::Profiles,
        Dir::Seeds,
        Dir::Models,
        Dir::Embeddings,
        Dir::Index,
        Dir::Graph,
        Dir::Claims,
        Dir::Captures,
        Dir::Shares,
        Dir::State,
        Dir::Cache,
        Dir::Logs,
        Dir::Net,
    ];

    /// The directory name under the root.
    pub fn name(self) -> &'static str {
        match self {
            Dir::Agents => "agents",
            Dir::Fn => "fn",
            Dir::Prompts => "prompts",
            Dir::Routines => "routines",
            Dir::Domains => "domains",
            Dir::Profiles => "profiles",
            Dir::Seeds => "seeds",
            Dir::Models => "models",
            Dir::Embeddings => "embeddings",
            Dir::Index => "index",
            Dir::Graph => "graph",
            Dir::Claims => "claims",
            Dir::Captures => "captures",
            Dir::Shares => "shares",
            Dir::State => "state",
            Dir::Cache => "cache",
            Dir::Logs => "logs",
            Dir::Net => "net",
        }
    }

    /// The subtree's retention class.
    pub fn retention(self) -> Retention {
        match self {
            Dir::Agents | Dir::Fn | Dir::Prompts | Dir::Routines | Dir::Domains | Dir::Profiles => {
                Retention::Authored
            }
            Dir::Seeds | Dir::Index => Retention::Rebuildable,
            Dir::Models | Dir::Embeddings => Retention::Expensive,
            Dir::Graph | Dir::Claims | Dir::Captures | Dir::Shares | Dir::State | Dir::Net => {
                Retention::Irreplaceable
            }
            Dir::Cache | Dir::Logs => Retention::Prunable,
        }
    }

    /// The directory under a home.
    pub fn path(self, home: &Home) -> PathBuf {
        home.root.join(self.name())
    }
}

/// The home's root-level files (§6.3): the config, the workspace, the two startup programs.
pub const ROOT_FILES: [&str; 5] = [
    "config.toml",
    "workspace.toml",
    "init.codex",
    "workspace.codex",
    "providers.toml",
];

impl Home {
    /// The root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// `config.toml` at the root.
    pub fn config_toml(&self) -> PathBuf {
        self.root.join("config.toml")
    }

    /// `workspace.toml` at the root.
    pub fn workspace_toml(&self) -> PathBuf {
        self.root.join("workspace.toml")
    }

    /// `init.codex` at the root.
    pub fn init_codex(&self) -> PathBuf {
        self.root.join("init.codex")
    }

    /// `workspace.codex` at the root.
    pub fn workspace_codex(&self) -> PathBuf {
        self.root.join("workspace.codex")
    }

    /// `providers.toml` at the root.
    pub fn providers_toml(&self) -> PathBuf {
        self.root.join("providers.toml")
    }

    /// A subtree (the directory; it may not exist yet).
    pub fn dir(&self, dir: Dir) -> PathBuf {
        dir.path(self)
    }

    /// `<home>/state` — daemon.json, leases, audit, sessions, jobs, history.
    pub fn state_dir(&self) -> PathBuf {
        self.dir(Dir::State)
    }

    /// `<home>/state/sessions`.
    pub fn sessions_dir(&self) -> PathBuf {
        self.state_dir().join("sessions")
    }

    /// `<home>/index` — the search index.
    pub fn index_dir(&self) -> PathBuf {
        self.dir(Dir::Index)
    }

    /// `<home>/cache` — the prunable cache.
    pub fn cache_dir(&self) -> PathBuf {
        self.dir(Dir::Cache)
    }

    /// `<home>/logs`.
    pub fn logs_dir(&self) -> PathBuf {
        self.dir(Dir::Logs)
    }

    /// `<home>/models`.
    pub fn models_dir(&self) -> PathBuf {
        self.dir(Dir::Models)
    }

    /// `<home>/net` — the netnode's namespace (kept from the pre-home layout that already used
    /// `~/.codex/net`).
    pub fn net_dir(&self) -> PathBuf {
        self.dir(Dir::Net)
    }
}

fn env_of(lookup: Lookup<'_>, name: &str) -> Option<String> {
    lookup(name).filter(|value| !value.is_empty())
}

/// The process environment as a lookup.
pub fn env_lookup(name: &str) -> Option<String> {
    std::env::var_os(name)
        .and_then(|value| value.into_string().ok())
        .filter(|value| !value.is_empty())
}

/// Resolve the home: `CODEX_HOME` → `~/.codex`. `None` when neither is set.
pub fn resolve(lookup: Lookup<'_>) -> Option<Home> {
    if let Some(root) = env_of(lookup, HOME_ENV) {
        return Some(Home {
            root: PathBuf::from(root),
            source: HomeSource::Env(HOME_ENV),
        });
    }
    env_of(lookup, "HOME").map(|home| Home {
        root: PathBuf::from(home).join(HOME_DIR_NAME),
        source: HomeSource::Default,
    })
}

/// Resolve the home from the process environment.
pub fn home() -> Option<Home> {
    resolve(&env_lookup)
}

/// The home root (panicking-free: `.codex` under cwd when no HOME).
pub fn home_or_dot() -> Home {
    home().unwrap_or(Home {
        root: PathBuf::from(HOME_DIR_NAME),
        source: HomeSource::Default,
    })
}

/// The legacy per-kind roots an installation may still have on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyTrees {
    /// `CODEX_CONFIG_HOME` → `$XDG_CONFIG_HOME/codex` → `~/.config/codex`.
    pub config: Option<PathBuf>,
    /// `CODEX_STATE_DIR` → `$XDG_STATE_HOME/codex` → `~/.local/state/codex`.
    pub state: Option<PathBuf>,
    /// `CODEX_CACHE_DIR` → `$XDG_CACHE_HOME/codex` → `~/.cache/codex` (the index and package
    /// caches that existed on every platform).
    pub cache: Option<PathBuf>,
    /// The macOS convention `~/Library/Caches/codex` (migrated when present; differs from `cache`
    /// on a Mac).
    pub library_cache: Option<PathBuf>,
    /// `$XDG_DATA_HOME/codex` → `~/.local/share/codex`.
    pub data: Option<PathBuf>,
    /// The legacy runtime socket directory: `$XDG_RUNTIME_DIR/codex` (Linux).
    pub runtime: Option<PathBuf>,
}

/// The legacy trees, from the environment as it is (no existence check).
pub fn legacy(lookup: Lookup<'_>) -> LegacyTrees {
    let home = env_of(lookup, "HOME").map(PathBuf::from);
    let config = env_of(lookup, CONFIG_ALIAS_ENV)
        .map(PathBuf::from)
        .or_else(|| env_of(lookup, "XDG_CONFIG_HOME").map(|xdg| Path::new(&xdg).join("codex")))
        .or_else(|| home.as_ref().map(|home| home.join(".config").join("codex")));
    let state = env_of(lookup, STATE_ALIAS_ENV)
        .map(PathBuf::from)
        .or_else(|| env_of(lookup, "XDG_STATE_HOME").map(|xdg| Path::new(&xdg).join("codex")))
        .or_else(|| {
            home.as_ref()
                .map(|home| home.join(".local").join("state").join("codex"))
        });
    let cache = env_of(lookup, CACHE_ALIAS_ENV)
        .map(PathBuf::from)
        .or_else(|| env_of(lookup, "XDG_CACHE_HOME").map(|xdg| Path::new(&xdg).join("codex")))
        .or_else(|| home.as_ref().map(|home| home.join(".cache").join("codex")));
    let library_cache = if cfg!(target_os = "macos") {
        home.as_ref()
            .map(|home| home.join("Library").join("Caches").join("codex"))
    } else {
        None
    };
    let data = env_of(lookup, "XDG_DATA_HOME")
        .map(|xdg| Path::new(&xdg).join("codex"))
        .or_else(|| {
            home.as_ref()
                .map(|home| home.join(".local").join("share").join("codex"))
        });
    let runtime = env_of(lookup, "XDG_RUNTIME_DIR").map(|dir| Path::new(&dir).join("codex"));
    LegacyTrees {
        config,
        state,
        cache,
        library_cache,
        data,
        runtime,
    }
}

/// Which kind of root a resolver was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The config root (root files) → `<home>`.
    Config,
    /// The state root → `<home>/state`.
    State,
    /// The cache root (index consumers) → `<home>` (the index is `<home>/index`).
    Cache,
    /// The data root → `<home>/shares`.
    Data,
    /// The logs directory → `<home>/logs`.
    Logs,
}

impl Kind {
    /// The home subtree a kind maps to.
    pub fn home_path(self, home: &Home) -> PathBuf {
        match self {
            Kind::Config | Kind::Cache => home.root.clone(),
            Kind::State => home.state_dir(),
            Kind::Data => home.dir(Dir::Shares),
            Kind::Logs => home.logs_dir(),
        }
    }
}

/// Where an effective root came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The codex home (`CODEX_HOME` or `~/.codex`), the normal path.
    Home,
    /// A legacy environment variable still honoured in the deprecation window.
    LegacyEnv(&'static str),
    /// The legacy tree on disk, read because the new path is absent (§6.3).
    LegacyTree,
}

impl Source {
    /// The short label for reports.
    pub fn label(self) -> String {
        match self {
            Source::Home => "home".to_string(),
            Source::LegacyEnv(name) => format!("env:{name}"),
            Source::LegacyTree => "legacy-tree".to_string(),
        }
    }
}

/// An effective root: the directory and its provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    /// The directory to use.
    pub dir: PathBuf,
    /// Where it came from.
    pub source: Source,
    /// The legacy directory it stands in for (when `source` is `LegacyTree`).
    pub legacy: Option<PathBuf>,
    /// The new-tree path the resolver would have used (`<home>/…`).
    pub home_path: Option<PathBuf>,
}

impl Resolved {
    /// Whether a legacy path or variable supplied this root.
    pub fn is_legacy(&self) -> bool {
        !matches!(self.source, Source::Home)
    }

    /// The one-time deprecation warning for a legacy root, if any.
    pub fn warning(&self) -> Option<String> {
        match self.source {
            Source::Home => None,
            Source::LegacyEnv(name) => Some(format!(
                "warning: {name} is deprecated (the codex home, §6.3): set CODEX_HOME instead — `codex home migrate` moves the legacy tree"
            )),
            Source::LegacyTree => Some(format!(
                "warning: reading the legacy codex tree {} because {} is absent; run `codex home migrate` to move it under the home",
                self.legacy.as_deref().unwrap_or(Path::new("?")).display(),
                self.home_path
                    .as_deref()
                    .unwrap_or(Path::new("?"))
                    .display(),
            )),
        }
    }
}

/// Resolve one kind of root: `CODEX_HOME` home subtree first, then the legacy variables (with a
/// one-time warning), then the legacy tree on disk when the new path is absent.
pub fn resolve_kind(lookup: Lookup<'_>, kind: Kind) -> Option<Resolved> {
    // 1. The explicit root: CODEX_HOME moves every kind of state.
    if let Some(root) = env_of(lookup, HOME_ENV) {
        let home = Home {
            root: PathBuf::from(root),
            source: HomeSource::Env(HOME_ENV),
        };
        return Some(Resolved {
            dir: kind.home_path(&home),
            source: Source::Home,
            legacy: None,
            home_path: Some(kind.home_path(&home)),
        });
    }
    // 2. A legacy per-kind variable is an explicit override: honoured, flagged for migration.
    if let Some((dir, name)) = legacy_env_root(lookup, kind) {
        return Some(Resolved {
            dir,
            source: Source::LegacyEnv(name),
            legacy: None,
            home_path: resolve(lookup).map(|home| kind.home_path(&home)),
        });
    }
    // 3. The default home (~/.codex): a legacy tree is read only where the new path is absent.
    let home = resolve(lookup)?;
    let new = kind.home_path(&home);
    let legacy_tree = legacy_tree_for(lookup, kind);
    let legacy_exists = legacy_tree.as_ref().is_some_and(|path| path.is_dir());
    let new_exists = new.is_dir();
    if legacy_exists && !new_exists {
        let dir = legacy_tree.clone().unwrap_or_else(|| new.clone());
        return Some(Resolved {
            dir,
            source: Source::LegacyTree,
            legacy: legacy_tree,
            home_path: Some(new),
        });
    }
    Some(Resolved {
        dir: new.clone(),
        source: Source::Home,
        legacy: None,
        home_path: Some(new),
    })
}

/// The legacy tree for a kind (no existence check).
pub fn legacy_tree_for(lookup: Lookup<'_>, kind: Kind) -> Option<PathBuf> {
    let trees = legacy(lookup);
    match kind {
        Kind::Config => trees.config,
        Kind::State => trees.state,
        Kind::Cache => trees.cache,
        Kind::Data => trees.data,
        Kind::Logs => None,
    }
}

/// The explicit legacy variable for a kind: `CODEX_*` first, then the XDG variable.
fn legacy_env_root(lookup: Lookup<'_>, kind: Kind) -> Option<(PathBuf, &'static str)> {
    let first = match kind {
        Kind::Config => Some(CONFIG_ALIAS_ENV),
        Kind::State => Some(STATE_ALIAS_ENV),
        Kind::Cache => Some(CACHE_ALIAS_ENV),
        Kind::Data | Kind::Logs => None,
    };
    if let Some(name) = first
        && let Some(dir) = env_of(lookup, name)
    {
        return Some((PathBuf::from(dir), name));
    }
    let xdg_name = match kind {
        Kind::Config => "XDG_CONFIG_HOME",
        Kind::State => "XDG_STATE_HOME",
        Kind::Cache => "XDG_CACHE_HOME",
        Kind::Data => "XDG_DATA_HOME",
        Kind::Logs => return None,
    };
    env_of(lookup, xdg_name).map(|xdg| (Path::new(&xdg).join("codex"), xdg_name))
}

/// The config root: `<home>`; legacy `CODEX_CONFIG_HOME` → `$XDG_CONFIG_HOME/codex` →
/// `~/.config/codex`.
pub fn config_root(lookup: Lookup<'_>) -> Option<Resolved> {
    resolve_kind(lookup, Kind::Config)
}

/// The state root: `<home>/state`; legacy `CODEX_STATE_DIR` (alias) → `$XDG_STATE_HOME/codex` →
/// `~/.local/state/codex`.
pub fn state_root(lookup: Lookup<'_>) -> Option<Resolved> {
    resolve_kind(lookup, Kind::State)
}

/// The cache root (index, switch tables, corpus): `<home>`; legacy `CODEX_CACHE_DIR` →
/// `$XDG_CACHE_HOME/codex` → `~/.cache/codex` / `~/Library/Caches/codex`.
pub fn cache_root(lookup: Lookup<'_>) -> Option<Resolved> {
    resolve_kind(lookup, Kind::Cache)
}

/// The data root: `<home>/shares`; legacy `$XDG_DATA_HOME/codex` → `~/.local/share/codex`.
pub fn data_root(lookup: Lookup<'_>) -> Option<Resolved> {
    resolve_kind(lookup, Kind::Data)
}

/// The logs directory for a state root: `<home>/logs` when the state root is the home's own
/// `state/` subtree, else `<state root>/logs` (the legacy layout).
pub fn logs_dir(lookup: Lookup<'_>, state_root: &Path) -> PathBuf {
    if let Some(state) = resolve_kind(lookup, Kind::State)
        && state.source == Source::Home
        && state.dir == state_root
        && let Some(home) = resolve(lookup)
    {
        return home.logs_dir();
    }
    state_root.join("logs")
}

/// The process-global one-time warning sink: each key prints once per process.
static WARNED: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// Print a deprecation warning to stderr once per process (keyed).
pub fn warn_once(key: &'static str, message: &str) {
    let first = {
        let mut warned = WARNED
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if warned.contains(&key) {
            false
        } else {
            warned.push(key);
            true
        }
    };
    if first {
        eprintln!("{message}");
    }
}

/// Print a resolved root's warning (if any) once per process.
pub fn warn_resolved(resolved: &Resolved) {
    if let Some(message) = resolved.warning() {
        let key: &'static str = match resolved.source {
            Source::Home => return,
            Source::LegacyEnv(name) => name,
            Source::LegacyTree => "legacy-tree",
        };
        warn_once(key, &message);
    }
}

/// The runtime directory scope (§6.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeScope {
    /// A per-user directory (`$XDG_RUNTIME_DIR/codex`, `$TMPDIR/codex`, or the user fallback).
    User,
    /// The system directory (`/run/codex`, `/var/run/codex`).
    System,
}

/// The runtime directory and why it was chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeDir {
    /// The directory (sockets and locks live here).
    pub dir: PathBuf,
    /// Which scope the directory is.
    pub scope: RuntimeScope,
    /// The rule that produced it (`XDG_RUNTIME_DIR`, `TMPDIR`, `system`, `home-fallback`).
    pub rule: &'static str,
    /// The typed fallback note when a candidate was rejected (too long, not private, `/tmp`).
    pub fallback: Option<String>,
}

/// The usable `sun_path` bytes (excluding the terminating NUL).
pub fn sun_path_usable() -> usize {
    if cfg!(target_os = "macos") { 103 } else { 107 }
}

/// Check a socket path against `sun_path`.
pub fn check_sun_path(path: &Path) -> Result<(), String> {
    let len = path.as_os_str().as_encoded_bytes().len();
    let limit = sun_path_usable();
    if len > limit {
        return Err(format!(
            "socket path `{}` is {len} bytes, over the sun_path limit ({limit} usable bytes)",
            path.display()
        ));
    }
    Ok(())
}

/// Whether a candidate runtime directory is acceptable: absolute, not `/tmp` (nor `/private/tmp`).
pub fn runtime_dir_acceptable(dir: &Path) -> bool {
    if !dir.is_absolute() {
        return false;
    }
    let text = dir.to_string_lossy();
    let trimmed = text.trim_end_matches('/');
    !(matches!(trimmed, "/tmp" | "/private/tmp")
        || trimmed.starts_with("/tmp/")
        || trimmed.starts_with("/private/tmp/"))
}

/// The canonical system runtime directory: `/run/codex` (Linux), `/var/run/codex` (macOS).
pub fn system_runtime_dir() -> PathBuf {
    if cfg!(target_os = "macos") {
        PathBuf::from("/var/run/codex")
    } else {
        PathBuf::from("/run/codex")
    }
}

/// Resolve the runtime directory (§6.3): `$XDG_RUNTIME_DIR/codex` (per user), else `$TMPDIR/codex`
/// (the per-user temp dir; never `/tmp`), else the system directory when the process can write
/// it, else `<home>/state/run` — with a typed note naming the rejected candidate.
pub fn runtime_dir(lookup: Lookup<'_>) -> RuntimeDir {
    let mut fallback: Option<String> = None;
    if let Some(runtime) = env_of(lookup, "XDG_RUNTIME_DIR") {
        let dir = Path::new(&runtime).join("codex");
        if runtime_dir_acceptable(&dir) {
            if let Some(socket) = check_sun_path_len(&dir.join("daemon.sock")) {
                fallback = Some(socket);
            } else {
                return RuntimeDir {
                    dir,
                    scope: RuntimeScope::User,
                    rule: "XDG_RUNTIME_DIR",
                    fallback: None,
                };
            }
        }
    }
    if let Some(tmp) = env_of(lookup, "TMPDIR") {
        let dir = Path::new(&tmp).join("codex");
        if runtime_dir_acceptable(&dir) {
            if let Some(socket) = check_sun_path_len(&dir.join("daemon.sock")) {
                fallback = Some(socket);
            } else {
                return RuntimeDir {
                    dir,
                    scope: RuntimeScope::User,
                    rule: "TMPDIR",
                    fallback,
                };
            }
        }
    }
    let system = system_runtime_dir();
    if let Some(socket) = check_sun_path_len(&system.join("daemon.sock")) {
        fallback = Some(socket);
    } else if writable_dir(&system) {
        return RuntimeDir {
            dir: system,
            scope: RuntimeScope::System,
            rule: "system",
            fallback,
        };
    }
    let home = home_or_dot();
    RuntimeDir {
        dir: home.state_dir().join("run"),
        scope: RuntimeScope::User,
        rule: "home-fallback",
        fallback,
    }
}

fn check_sun_path_len(path: &Path) -> Option<String> {
    check_sun_path(path).err()
}

fn writable_dir(dir: &Path) -> bool {
    let probe = dir.join(format!(".codex-write-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// The subtrees `codex home prune` removes: `cache/` and `logs/`, and with `deep` also `index/`
/// (the rebuildable set; never `models/`, `embeddings/` or an irreplaceable tree).
pub fn prune_set(deep: bool) -> Vec<Dir> {
    let mut dirs = vec![Dir::Cache, Dir::Logs];
    if deep {
        dirs.push(Dir::Index);
    }
    dirs
}

static HOME_PERMS_WARNED: AtomicBool = AtomicBool::new(false);

/// Ensure the home root exists with mode `0700` (§6.3).
pub fn ensure_root(home: &Home) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(&home.root)?;
    let metadata = std::fs::metadata(&home.root)?;
    if metadata.permissions().mode() & 0o777 != ROOT_MODE {
        std::fs::set_permissions(&home.root, std::fs::Permissions::from_mode(ROOT_MODE))?;
        HOME_PERMS_WARNED.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect();
        move |name: &str| map.get(name).cloned()
    }

    #[test]
    fn fresh_home_gives_dot_codex() {
        let lookup = lookup_of(&[("HOME", "/home/u")]);
        let home = resolve(&lookup).unwrap();
        assert_eq!(home.root, PathBuf::from("/home/u/.codex"));
        assert_eq!(home.source, HomeSource::Default);
    }

    #[test]
    fn codex_home_moves_everything() {
        let lookup = lookup_of(&[("HOME", "/home/u"), ("CODEX_HOME", "/x")]);
        let home = resolve(&lookup).unwrap();
        assert_eq!(home.root, PathBuf::from("/x"));
        assert_eq!(home.source, HomeSource::Env(HOME_ENV));
        assert_eq!(home.state_dir(), PathBuf::from("/x/state"));
        assert_eq!(home.sessions_dir(), PathBuf::from("/x/state/sessions"));
        assert_eq!(home.index_dir(), PathBuf::from("/x/index"));
        assert_eq!(home.cache_dir(), PathBuf::from("/x/cache"));
        assert_eq!(home.logs_dir(), PathBuf::from("/x/logs"));
        assert_eq!(home.models_dir(), PathBuf::from("/x/models"));
        assert_eq!(home.config_toml(), PathBuf::from("/x/config.toml"));
        assert_eq!(home.providers_toml(), PathBuf::from("/x/providers.toml"));
        for dir in Dir::ALL {
            assert!(dir.path(&home).starts_with("/x"), "{:?}", dir);
        }
    }

    #[test]
    fn every_subtree_has_a_distinct_name() {
        let mut names: Vec<&str> = Dir::ALL.iter().map(|dir| dir.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Dir::ALL.len());
    }

    #[test]
    fn subtrees_map_onto_the_six_three_table() {
        let lookup = lookup_of(&[("HOME", "/home/u")]);
        let home = resolve(&lookup).unwrap();
        let expected = [
            "agents",
            "fn",
            "prompts",
            "routines",
            "domains",
            "profiles",
            "seeds",
            "models",
            "embeddings",
            "index",
            "graph",
            "claims",
            "captures",
            "shares",
            "state",
            "cache",
            "logs",
            "net",
        ];
        let actual: Vec<String> = Dir::ALL
            .iter()
            .map(|dir| dir.path(&home).display().to_string())
            .collect();
        let want: Vec<String> = expected
            .iter()
            .map(|name| format!("/home/u/.codex/{name}"))
            .collect();
        assert_eq!(actual, want);
        assert_eq!(
            home.config_toml(),
            PathBuf::from("/home/u/.codex/config.toml")
        );
        assert_eq!(
            home.workspace_toml(),
            PathBuf::from("/home/u/.codex/workspace.toml")
        );
        assert_eq!(
            home.init_codex(),
            PathBuf::from("/home/u/.codex/init.codex")
        );
        assert_eq!(
            home.workspace_codex(),
            PathBuf::from("/home/u/.codex/workspace.codex")
        );
    }

    #[test]
    fn legacy_env_still_resolves_and_is_flagged() {
        // HOME only, no legacy dirs on disk: the default home path wins.
        let lookup = lookup_of(&[("HOME", "/nonexistent-home-xyz")]);
        let state = state_root(&lookup).unwrap();
        assert_eq!(
            state.dir,
            PathBuf::from("/nonexistent-home-xyz/.codex/state")
        );
        assert_eq!(state.source, Source::Home);
        assert!(state.warning().is_none());

        let lookup = lookup_of(&[
            ("HOME", "/home/u"),
            ("CODEX_STATE_DIR", "/s"),
            ("CODEX_CONFIG_HOME", "/c"),
            ("CODEX_CACHE_DIR", "/k"),
        ]);
        let state = state_root(&lookup).unwrap();
        assert_eq!(state.dir, PathBuf::from("/s"));
        assert_eq!(state.source, Source::LegacyEnv("CODEX_STATE_DIR"));
        assert!(state.warning().unwrap().contains("codex home migrate"));
        let config = config_root(&lookup).unwrap();
        assert_eq!(config.dir, PathBuf::from("/c"));
        let cache = cache_root(&lookup).unwrap();
        assert_eq!(cache.dir, PathBuf::from("/k"));

        let lookup = lookup_of(&[
            ("HOME", "/home/u"),
            ("XDG_CONFIG_HOME", "/xdg-c"),
            ("XDG_STATE_HOME", "/xdg-s"),
            ("XDG_CACHE_HOME", "/xdg-k"),
            ("XDG_DATA_HOME", "/xdg-d"),
        ]);
        assert_eq!(
            config_root(&lookup).unwrap().dir,
            PathBuf::from("/xdg-c/codex")
        );
        assert_eq!(
            state_root(&lookup).unwrap().dir,
            PathBuf::from("/xdg-s/codex")
        );
        assert_eq!(
            cache_root(&lookup).unwrap().dir,
            PathBuf::from("/xdg-k/codex")
        );
        assert_eq!(
            data_root(&lookup).unwrap().dir,
            PathBuf::from("/xdg-d/codex")
        );
    }

    #[test]
    fn codex_home_beats_legacy_variables() {
        let lookup = lookup_of(&[
            ("HOME", "/home/u"),
            ("CODEX_HOME", "/x"),
            ("CODEX_STATE_DIR", "/s"),
            ("CODEX_CONFIG_HOME", "/c"),
            ("XDG_CACHE_HOME", "/k"),
        ]);
        assert_eq!(state_root(&lookup).unwrap().dir, PathBuf::from("/x/state"));
        assert_eq!(state_root(&lookup).unwrap().source, Source::Home);
        assert_eq!(config_root(&lookup).unwrap().dir, PathBuf::from("/x"));
        assert_eq!(cache_root(&lookup).unwrap().dir, PathBuf::from("/x"));
        assert_eq!(data_root(&lookup).unwrap().dir, PathBuf::from("/x/shares"));
    }

    #[test]
    fn legacy_tree_is_read_only_when_the_new_path_is_absent() {
        let temp = std::env::temp_dir().join(format!("codex-home-test-{}", std::process::id()));
        let home = temp.join("home");
        let legacy = home.join(".local/state/codex");
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&legacy).unwrap();
        let home_text = home.display().to_string();
        let pairs = [("HOME", home_text.as_str())];
        let lookup = lookup_of(&pairs);
        let state = state_root(&lookup).unwrap();
        assert_eq!(state.source, Source::LegacyTree);
        assert_eq!(state.dir, legacy);
        assert_eq!(
            state.home_path.as_deref(),
            Some(home.join(".codex/state").as_path())
        );
        assert!(state.warning().unwrap().contains("codex home migrate"));
        // the new path present → the home wins
        std::fs::create_dir_all(home.join(".codex/state")).unwrap();
        let state = state_root(&lookup).unwrap();
        assert_eq!(state.source, Source::Home);
        assert_eq!(state.dir, home.join(".codex/state"));
        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn home_roots_outrank_config_home_for_models_and_others() {
        let lookup = lookup_of(&[("HOME", "/home/u"), ("CODEX_HOME", "/x")]);
        let home = resolve(&lookup).unwrap();
        assert_eq!(home.state_dir(), PathBuf::from("/x/state"));
        // logs follow the state root only for the home subtree
        assert_eq!(
            logs_dir(&lookup, &home.state_dir()),
            PathBuf::from("/x/logs")
        );
        assert_eq!(
            logs_dir(&lookup, Path::new("/custom/state")),
            PathBuf::from("/custom/state/logs")
        );
    }

    #[test]
    fn prune_set_is_cache_and_logs_and_deep_adds_index() {
        let shallow: Vec<&str> = prune_set(false).into_iter().map(Dir::name).collect();
        assert_eq!(shallow, vec!["cache", "logs"]);
        let deep: Vec<&str> = prune_set(true).into_iter().map(Dir::name).collect();
        assert_eq!(deep, vec!["cache", "logs", "index"]);
        for dir in [
            Dir::Models,
            Dir::Embeddings,
            Dir::Graph,
            Dir::Claims,
            Dir::State,
        ] {
            assert!(!prune_set(true).contains(&dir), "{dir:?} is never pruned");
        }
    }

    #[test]
    fn runtime_dir_prefers_xdg_then_tmpdir_and_never_tmp() {
        let lookup = lookup_of(&[("HOME", "/home/u"), ("XDG_RUNTIME_DIR", "/run/user/501")]);
        let runtime = runtime_dir(&lookup);
        assert_eq!(runtime.dir, PathBuf::from("/run/user/501/codex"));
        assert_eq!(runtime.rule, "XDG_RUNTIME_DIR");
        assert_eq!(runtime.scope, RuntimeScope::User);

        let lookup = lookup_of(&[("HOME", "/home/u"), ("TMPDIR", "/var/folders/x/T")]);
        let runtime = runtime_dir(&lookup);
        assert_eq!(runtime.dir, PathBuf::from("/var/folders/x/T/codex"));
        assert_eq!(runtime.rule, "TMPDIR");

        let lookup = lookup_of(&[("HOME", "/home/u"), ("XDG_RUNTIME_DIR", "/tmp")]);
        let runtime = runtime_dir(&lookup);
        assert_ne!(runtime.dir, PathBuf::from("/tmp/codex"));
        assert!(!runtime.dir.starts_with("/tmp"));
    }

    #[test]
    fn sun_path_is_checked() {
        let long = PathBuf::from(format!("/{}", "a".repeat(120)));
        assert!(check_sun_path(&long).is_err());
        assert!(check_sun_path(Path::new("/run/codex/daemon.sock")).is_ok());
        let limit = sun_path_usable();
        let edge = PathBuf::from(format!("/{}", "b".repeat(limit - 1)));
        assert!(check_sun_path(&edge).is_ok());
        let over = PathBuf::from(format!("/{}", "b".repeat(limit)));
        assert!(check_sun_path(&over).is_err());
    }

    #[test]
    fn warn_once_prints_once_per_key() {
        // the sink is keyed by &'static str; a dedicated key makes the test hermetic
        warn_once("test-key-warn-once", "warning: once");
        warn_once("test-key-warn-once", "warning: once");
        let warned = WARNED.lock().unwrap();
        assert_eq!(
            warned
                .iter()
                .filter(|key| **key == "test-key-warn-once")
                .count(),
            1
        );
    }

    #[test]
    fn ensure_root_creates_0700() {
        use std::os::unix::fs::PermissionsExt;
        let temp =
            std::env::temp_dir().join(format!("codex-home-root-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        let home = Home {
            root: temp.join("home"),
            source: HomeSource::Default,
        };
        ensure_root(&home).unwrap();
        let mode = std::fs::metadata(&home.root).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        let _ = std::fs::remove_dir_all(&temp);
    }
}
