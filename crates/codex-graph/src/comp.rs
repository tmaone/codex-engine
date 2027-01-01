//! The `comp` domain — components as calculated nodes from §7.9 recipes (M2.5-DoR D2/D6; R36).
//!
//! A recipe is TOML data (`recipes/*.toml` embedded; user overrides/extensions under the codex
//! config root `comp/<name>.toml`). `comp.<name>` computes the surfaces present on this host:
//! `config` (the §7.8 layer stack via [`crate::layers`]), `functions`, `completions`, `cache`,
//! `state`, `man`, `env`, `data`, `plist`, `history`. A surface with nothing present is omitted
//! (recorded in T134's RESULT). `comp.<name>.bins` lists the `bin.<bin>` candidates in PATH
//! order. Member nodes carry `@component = ["comp.<name>"]` and `@component_src` from recipe or
//! convention; [`MembershipIndex`] is shared with [`crate::Graph`], which annotates cells from
//! every domain after resolution.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use codex_formats::{Adapter, TomlAdapter};
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Facet, FacetMap, Map,
    NullReason, SegmentKind,
};
use serde::{Deserialize, Serialize};

use crate::host::Host;
use crate::layers::{Layer, LayerEntry, apply_layers, layers_of, winning_entry};
use crate::resolver::{Resolver, child_path, nearby, not_computed_in_m0, optional_null};

const EMBEDDED_RECIPES: [(&str, &str); 2] = [
    ("fish", include_str!("../recipes/fish.toml")),
    ("eza", include_str!("../recipes/eza.toml")),
];

const RECIPE_FIELDS: [&str; 14] = [
    "bins",
    "config_dirs",
    "functions",
    "completions",
    "cache",
    "state",
    "env",
    "man",
    "share_dirs",
    "defaults",
    "plist_bundle_id",
    "data",
    "history",
    "config",
];

/// The closed §7.9 `surface_kind` vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceKind {
    /// Configuration roots (`config_dirs`).
    Config,
    /// Shared data directories.
    Data,
    /// Generated cache directories.
    Cache,
    /// Persistent state directories.
    State,
    /// Shell history files.
    History,
    /// Shell completion files.
    Completions,
    /// Shell function files.
    Functions,
    /// Man pages.
    Man,
    /// macOS property-list surfaces.
    Plist,
    /// Environment variables the component reads.
    Env,
}

impl SurfaceKind {
    /// Every kind, in §7.9 order.
    pub const ALL: [SurfaceKind; 10] = [
        SurfaceKind::Config,
        SurfaceKind::Data,
        SurfaceKind::Cache,
        SurfaceKind::State,
        SurfaceKind::History,
        SurfaceKind::Completions,
        SurfaceKind::Functions,
        SurfaceKind::Man,
        SurfaceKind::Plist,
        SurfaceKind::Env,
    ];

    /// The snake_case name (`config`, `data`, `cache`, …).
    pub const fn as_str(self) -> &'static str {
        match self {
            SurfaceKind::Config => "config",
            SurfaceKind::Data => "data",
            SurfaceKind::Cache => "cache",
            SurfaceKind::State => "state",
            SurfaceKind::History => "history",
            SurfaceKind::Completions => "completions",
            SurfaceKind::Functions => "functions",
            SurfaceKind::Man => "man",
            SurfaceKind::Plist => "plist",
            SurfaceKind::Env => "env",
        }
    }

    /// Parse a `surface_kind` name.
    pub fn from_name(name: &str) -> Option<SurfaceKind> {
        SurfaceKind::ALL
            .iter()
            .copied()
            .find(|kind| kind.as_str() == name)
    }
}

/// Where a node's component membership came from, in §7.9 confidence order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentSource {
    /// An authored recipe (highest confidence).
    Recipe,
    /// A package file list.
    Package,
    /// The XDG/Apple conventions applied to the component name.
    Convention,
    /// A user-declared root.
    Declared,
}

impl ComponentSource {
    /// The wire name (`recipe`, `package`, `convention`, `declared`).
    pub const fn as_str(self) -> &'static str {
        match self {
            ComponentSource::Recipe => "recipe",
            ComponentSource::Package => "package",
            ComponentSource::Convention => "convention",
            ComponentSource::Declared => "declared",
        }
    }

    /// Confidence rank (lower is stronger).
    pub const fn rank(self) -> u8 {
        match self {
            ComponentSource::Recipe => 0,
            ComponentSource::Package => 1,
            ComponentSource::Convention => 2,
            ComponentSource::Declared => 3,
        }
    }

    /// The stronger of two sources.
    pub const fn strongest(self, other: Self) -> Self {
        if self.rank() <= other.rank() {
            self
        } else {
            other
        }
    }

    /// Parse a source name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "recipe" => Some(ComponentSource::Recipe),
            "package" => Some(ComponentSource::Package),
            "convention" => Some(ComponentSource::Convention),
            "declared" => Some(ComponentSource::Declared),
            _ => None,
        }
    }
}

/// One component recipe (§7.9). Data, not code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    /// The component name (`fish`, `eza`, …).
    pub name: String,
    /// Where the recipe came from (embedded or a user file path).
    pub origin: String,
    /// Binary names (`bin.<name>` candidates in PATH order).
    pub bins: Vec<String>,
    /// Configuration roots (each classified into a §7.8 layer).
    pub config_dirs: Vec<String>,
    /// Function directories.
    pub functions: Vec<String>,
    /// Completion directories.
    pub completions: Vec<String>,
    /// Cache directory.
    pub cache: Option<String>,
    /// State directory.
    pub state: Option<String>,
    /// Environment variables the component reads.
    pub env: Vec<String>,
    /// Man page paths relative to `{prefix}/share/man` (or absolute/`~`).
    pub man: Vec<String>,
    /// Shared data directories.
    pub share_dirs: Vec<String>,
    /// Package default files.
    pub defaults: Vec<String>,
    /// macOS plist bundle identifier.
    pub plist_bundle_id: Option<String>,
    /// Extra data directories.
    pub data: Vec<String>,
    /// History file path.
    pub history: Option<String>,
}

impl Recipe {
    /// Parse one `[comp.<name>]` TOML recipe. Errors carry the recipe path in `path`.
    pub fn parse(name: &str, origin: &str, text: &str) -> Result<Self, CodexError> {
        let document = TomlAdapter::new().parse(text.as_bytes()).map_err(|err| {
            recipe_error(
                origin,
                format!("TOML parse failed: {}", err.to_payload().message),
            )
        })?;
        let DataValue::Map(root) = document.value() else {
            return Err(recipe_error(origin, "the recipe root is not a table"));
        };
        let Some(DataValue::Map(comp)) = root.get("comp") else {
            return Err(recipe_error(origin, "missing a [comp.<name>] table"));
        };
        let Some(DataValue::Map(table)) = comp.get(name) else {
            return Err(recipe_error(
                origin,
                format!("missing a [comp.{name}] section"),
            ));
        };
        for key in table.keys() {
            if !RECIPE_FIELDS.contains(&key) {
                return Err(recipe_error(
                    origin,
                    format!("unknown recipe field `{key}` in [comp.{name}]"),
                ));
            }
        }
        Ok(Self {
            name: name.to_string(),
            origin: origin.to_string(),
            bins: string_list(table, "bins", origin)?,
            config_dirs: {
                let mut dirs = string_list(table, "config_dirs", origin)?;
                dirs.extend(string_list(table, "config", origin)?);
                dirs
            },
            functions: string_list(table, "functions", origin)?,
            completions: string_list(table, "completions", origin)?,
            cache: optional_string(table, "cache", origin)?,
            state: optional_string(table, "state", origin)?,
            env: string_list(table, "env", origin)?,
            man: string_list(table, "man", origin)?,
            share_dirs: string_list(table, "share_dirs", origin)?,
            defaults: string_list(table, "defaults", origin)?,
            plist_bundle_id: optional_string(table, "plist_bundle_id", origin)?,
            data: string_list(table, "data", origin)?,
            history: optional_string(table, "history", origin)?,
        })
    }

    /// Merge a user recipe over a shipped one: lists extend (dedupe, shipped first), scalars
    /// are replaced by the user value when present.
    pub fn merge(mut base: Recipe, user: Recipe) -> Recipe {
        base.origin = user.origin.clone();
        base.bins = extend_unique(base.bins, user.bins);
        base.config_dirs = extend_unique(base.config_dirs, user.config_dirs);
        base.functions = extend_unique(base.functions, user.functions);
        base.completions = extend_unique(base.completions, user.completions);
        base.env = extend_unique(base.env, user.env);
        base.man = extend_unique(base.man, user.man);
        base.share_dirs = extend_unique(base.share_dirs, user.share_dirs);
        base.defaults = extend_unique(base.defaults, user.defaults);
        base.data = extend_unique(base.data, user.data);
        if user.cache.is_some() {
            base.cache = user.cache;
        }
        if user.state.is_some() {
            base.state = user.state;
        }
        if user.plist_bundle_id.is_some() {
            base.plist_bundle_id = user.plist_bundle_id;
        }
        if user.history.is_some() {
            base.history = user.history;
        }
        base
    }
}

fn extend_unique(mut base: Vec<String>, extra: Vec<String>) -> Vec<String> {
    for item in extra {
        if !base.contains(&item) {
            base.push(item);
        }
    }
    base
}

fn recipe_error(origin: &str, message: impl AsRef<str>) -> CodexError {
    CodexError::Coded(
        ErrorPayload::new(
            ErrorCode::Parse,
            format!("recipe `{origin}`: {}", message.as_ref()),
        )
        .with_path(origin.to_string()),
    )
}

fn string_list(table: &Map, key: &str, origin: &str) -> Result<Vec<String>, CodexError> {
    match table.get(key) {
        None => Ok(Vec::new()),
        Some(DataValue::List(items)) => items
            .iter()
            .map(|item| match item {
                DataValue::Str(text) => Ok(text.clone()),
                other => Err(recipe_error(
                    origin,
                    format!("`{key}` must be a list of strings (got {other:?})"),
                )),
            })
            .collect(),
        Some(other) => Err(recipe_error(
            origin,
            format!("`{key}` must be a list of strings (got {other:?})"),
        )),
    }
}

fn optional_string(table: &Map, key: &str, origin: &str) -> Result<Option<String>, CodexError> {
    match table.get(key) {
        None => Ok(None),
        Some(DataValue::Str(text)) => Ok(Some(text.clone())),
        Some(other) => Err(recipe_error(
            origin,
            format!("`{key}` must be a string (got {other:?})"),
        )),
    }
}

/// The loaded recipes: the embedded fish/eza seeds plus user recipes.
#[derive(Debug, Clone, Default)]
pub struct Recipes {
    components: BTreeMap<String, Recipe>,
}

impl Recipes {
    /// Load the embedded recipes and the user recipes for `host`.
    ///
    /// User recipes live under the codex config root (`CODEX_CONFIG_HOME`, else
    /// `$XDG_CONFIG_HOME/codex`, else `~/.config/codex`) in `comp/<name>.toml` (and additionally
    /// `<CODEX_CONFIG_HOME>/codex/comp/<name>.toml` when `CODEX_CONFIG_HOME` is set). A malformed
    /// recipe is an error whose `path` is the recipe file.
    pub fn load(host: &Host) -> Result<Self, CodexError> {
        let mut components = BTreeMap::new();
        for (name, text) in EMBEDDED_RECIPES {
            let origin = format!("embedded:recipes/{name}.toml");
            let recipe = Recipe::parse(name, &origin, text)?;
            components.insert(name.to_string(), recipe);
        }
        let mut seen = BTreeSet::new();
        for dir in user_recipe_dirs(host) {
            let Ok(read) = fs::read_dir(&dir) else {
                continue;
            };
            let mut files: Vec<PathBuf> = read
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "toml"))
                .collect();
            files.sort();
            for path in files {
                let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                    continue;
                };
                let name = stem.to_string();
                let key = path.display().to_string();
                if !seen.insert(key.clone()) {
                    continue;
                }
                let text = fs::read_to_string(&path)
                    .map_err(|err| recipe_error(&key, format!("cannot read: {err}")))?;
                let user = Recipe::parse(&name, &key, &text)?;
                let merged = match components.remove(&name) {
                    Some(base) => Recipe::merge(base, user),
                    None => user,
                };
                components.insert(name, merged);
            }
        }
        Ok(Self { components })
    }

    /// The recipe for `name`, when loaded.
    pub fn get(&self, name: &str) -> Option<&Recipe> {
        self.components.get(name)
    }

    /// The component names, sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.components.keys().map(String::as_str)
    }
}

/// The primary user recipe directory for `host` (`<config_home>/comp`).
pub fn user_recipe_dir(host: &Host) -> PathBuf {
    codex_config_home(host).join("comp")
}

fn codex_config_home(host: &Host) -> PathBuf {
    let lookup = |name: &str| match name {
        "HOME" if !host.home.as_os_str().is_empty() => Some(host.home.display().to_string()),
        other => host
            .var(other)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
    };
    codex_proto::home::config_root(&lookup)
        .map(|resolved| resolved.dir)
        .unwrap_or_else(|| host.home.join(".codex"))
}

fn user_recipe_dirs(host: &Host) -> Vec<PathBuf> {
    let mut dirs = vec![user_recipe_dir(host)];
    if let Some(value) = host.var("CODEX_CONFIG_HOME")
        && !value.is_empty()
    {
        let alt = PathBuf::from(value).join("codex").join("comp");
        if !dirs.contains(&alt) {
            dirs.push(alt);
        }
    }
    dirs
}

fn absolute_var(host: &Host, name: &str) -> Option<PathBuf> {
    host.var(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

#[derive(Debug, Clone)]
struct Expander<'a> {
    host: &'a Host,
}

impl<'a> Expander<'a> {
    fn new(host: &'a Host) -> Self {
        Self { host }
    }

    fn expand(&self, raw: &str) -> Result<PathBuf, String> {
        let mut text = raw.to_string();
        if text.contains("{prefix}") {
            let Some(prefix) = &self.host.prefix else {
                return Err(format!("missing prefix for `{raw}`"));
            };
            text = text.replace("{prefix}", &prefix.display().to_string());
        }
        if text == "~" {
            return Ok(self.host.home.clone());
        }
        if let Some(rest) = text.strip_prefix("~/") {
            if let Some(xdg) = self.xdg_root(rest) {
                return Ok(xdg);
            }
            return Ok(self.host.home.join(rest));
        }
        if let Some(rest) = text.strip_prefix("$HOME/") {
            return Ok(self.host.home.join(rest));
        }
        let path = PathBuf::from(&text);
        if path.is_absolute() {
            Ok(path)
        } else {
            Err(format!("relative path `{raw}`"))
        }
    }

    fn xdg_root(&self, rest: &str) -> Option<PathBuf> {
        let (var, default) = if rest == ".config" || rest.starts_with(".config/") {
            ("XDG_CONFIG_HOME", ".config")
        } else if rest == ".cache" || rest.starts_with(".cache/") {
            ("XDG_CACHE_HOME", ".cache")
        } else if rest == ".local/share" || rest.starts_with(".local/share/") {
            ("XDG_DATA_HOME", ".local/share")
        } else if rest == ".local/state" || rest.starts_with(".local/state/") {
            ("XDG_STATE_HOME", ".local/state")
        } else {
            return None;
        };
        let base = absolute_var(self.host, var).unwrap_or_else(|| self.host.home.join(default));
        let tail = rest
            .strip_prefix(default)
            .unwrap_or("")
            .trim_start_matches('/');
        Some(if tail.is_empty() {
            base
        } else {
            base.join(tail)
        })
    }
}

fn list_paths(paths: &[PathBuf]) -> DataValue {
    DataValue::List(paths.iter().cloned().map(DataValue::Path).collect())
}

fn members_under(root: &Path, only_fish: bool) -> Vec<PathBuf> {
    if root.is_file() {
        return vec![root.to_path_buf()];
    }
    if !root.is_dir() {
        return Vec::new();
    }
    let mut files: Vec<PathBuf> = fs::read_dir(root)
        .map(|read| {
            read.filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| path.is_file())
                .filter(|path| {
                    !only_fish
                        || path
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .is_some_and(|ext| ext == "fish")
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

fn config_members(root: &Path) -> Vec<PathBuf> {
    if root.is_file() {
        return vec![root.to_path_buf()];
    }
    if !root.is_dir() {
        return Vec::new();
    }
    let mut members = Vec::new();
    let config = root.join("config.fish");
    if config.is_file() {
        members.push(config);
    }
    let conf_d = root.join("conf.d");
    if conf_d.is_dir() {
        members.extend(members_under(&conf_d, true));
    }
    if members.is_empty() {
        members.push(root.to_path_buf());
    }
    members
}

fn classify_config_root(path: &Path, host: &Host) -> Layer {
    if host
        .prefix
        .as_ref()
        .is_some_and(|prefix| path.starts_with(prefix))
    {
        return Layer::Package;
    }
    if path.starts_with(&host.home) {
        return Layer::User;
    }
    for var in [
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
    ] {
        if let Some(base) = absolute_var(host, var)
            && path.starts_with(&base)
        {
            return Layer::User;
        }
    }
    if path.starts_with("/etc")
        || path.starts_with("/usr")
        || path.starts_with("/Library")
        || path.starts_with("/var")
    {
        return Layer::Admin;
    }
    Layer::Admin
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

fn bin_candidates(host: &Host, names: &[String]) -> Vec<PathBuf> {
    let raw = host.var("PATH").unwrap_or_default();
    let mut seen_dirs = BTreeSet::new();
    let mut dirs: Vec<PathBuf> = Vec::new();
    for entry in std::env::split_paths(raw)
        .filter(|entry| !entry.as_os_str().is_empty())
        .chain(
            ["/opt/homebrew/bin", "/usr/local/bin"]
                .into_iter()
                .map(PathBuf::from),
        )
    {
        let key = fs::canonicalize(&entry).unwrap_or_else(|_| entry.clone());
        if seen_dirs.insert(key) {
            dirs.push(entry);
        }
    }
    let mut found = Vec::new();
    for name in names {
        for dir in &dirs {
            let candidate = dir.join(name);
            if is_executable(&candidate) && !found.contains(&candidate) {
                found.push(candidate);
            }
        }
    }
    found
}

fn unique_member_key(path: &Path, used: &mut BTreeSet<String>) -> String {
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "root".to_string());
    let base = file_name
        .strip_suffix(".fish")
        .map(str::to_string)
        .unwrap_or(file_name);
    let mut key = base.clone();
    let mut index = 2;
    while used.contains(&key) {
        key = format!("{base}#{index}");
        index += 1;
    }
    used.insert(key.clone());
    key
}

#[derive(Debug, Clone)]
struct BuiltSurface {
    name: String,
    surface_kind: SurfaceKind,
    source: ComponentSource,
    value: DataValue,
    paths: Vec<PathBuf>,
    roots: Vec<PathBuf>,
    layers: Option<Vec<LayerEntry>>,
    members: Vec<(String, PathBuf)>,
}

impl BuiltSurface {
    fn new(
        name: impl Into<String>,
        surface_kind: SurfaceKind,
        source: ComponentSource,
        value: DataValue,
        paths: Vec<PathBuf>,
        roots: Vec<PathBuf>,
        layers: Option<Vec<LayerEntry>>,
    ) -> Self {
        let mut used = BTreeSet::new();
        let members = paths
            .iter()
            .map(|path| (unique_member_key(path, &mut used), path.clone()))
            .collect();
        Self {
            name: name.into(),
            surface_kind,
            source,
            value,
            paths,
            roots,
            layers,
            members,
        }
    }
}

#[derive(Debug, Clone)]
struct BuiltComponent {
    recipe: Recipe,
    bins: Vec<PathBuf>,
    surfaces: BTreeMap<String, BuiltSurface>,
    incomplete: bool,
    skipped: Vec<String>,
}

impl BuiltComponent {
    fn summary(&self) -> DataValue {
        let mut map = Map::new();
        if !self.recipe.bins.is_empty() {
            let mut bins = Map::new();
            bins.insert("paths", list_paths(&self.bins));
            bins.insert("count", DataValue::Int(self.bins.len() as i64));
            map.insert("bins", DataValue::Map(bins));
        }
        for (name, surface) in &self.surfaces {
            let mut item = Map::new();
            item.insert(
                "surface_kind",
                DataValue::Str(surface.surface_kind.as_str().to_string()),
            );
            item.insert("paths", list_paths(&surface.paths));
            item.insert("count", DataValue::Int(surface.paths.len() as i64));
            item.insert(
                "source",
                DataValue::Str(surface.source.as_str().to_string()),
            );
            map.insert(name.clone(), DataValue::Map(item));
        }
        DataValue::Map(map)
    }

    fn coverage(&self) -> DataValue {
        DataValue::List(
            self.surfaces
                .values()
                .map(|surface| {
                    DataValue::Str(format!("{}:{}", surface.name, surface.source.as_str()))
                })
                .collect(),
        )
    }
}

fn build_component(recipe: &Recipe, host: &Host) -> BuiltComponent {
    let expander = Expander::new(host);
    let mut surfaces = BTreeMap::new();
    let mut skipped = Vec::new();
    let mut incomplete = false;

    if recipe.bins.iter().any(|name| name.contains('/')) {
        // Bin names with a slash are not PATH names; skip them explicitly.
        for name in recipe.bins.iter().filter(|name| name.contains('/')) {
            skipped.push(format!("bins: `{name}` is not a PATH name"));
            incomplete = true;
        }
    }
    let bins = bin_candidates(host, &recipe.bins);

    if let Some(surface) =
        build_config_surface(recipe, host, &expander, &mut incomplete, &mut skipped)
    {
        surfaces.insert(surface.name.clone(), surface);
    }
    if let Some(surface) = build_path_surface(
        "functions",
        SurfaceKind::Functions,
        &recipe.functions,
        true,
        &expander,
        &mut incomplete,
        &mut skipped,
    ) {
        surfaces.insert(surface.name.clone(), surface);
    }
    if let Some(surface) = build_path_surface(
        "completions",
        SurfaceKind::Completions,
        &recipe.completions,
        true,
        &expander,
        &mut incomplete,
        &mut skipped,
    ) {
        surfaces.insert(surface.name.clone(), surface);
    }
    if let Some(surface) = build_single_dir_surface(
        "cache",
        SurfaceKind::Cache,
        recipe.cache.as_deref(),
        &format!("~/.cache/{}/", recipe.name),
        &expander,
        &mut incomplete,
        &mut skipped,
    ) {
        surfaces.insert(surface.name.clone(), surface);
    }
    if let Some(surface) = build_single_dir_surface(
        "state",
        SurfaceKind::State,
        recipe.state.as_deref(),
        &format!("~/.local/share/{}/", recipe.name),
        &expander,
        &mut incomplete,
        &mut skipped,
    ) {
        surfaces.insert(surface.name.clone(), surface);
    }
    if let Some(surface) = build_man_surface(recipe, host, &expander, &mut incomplete, &mut skipped)
    {
        surfaces.insert(surface.name.clone(), surface);
    }
    if let Some(surface) = build_simple_list_surface(
        "data",
        SurfaceKind::Data,
        &recipe.share_dirs,
        &expander,
        &mut incomplete,
        &mut skipped,
    ) {
        surfaces.insert(surface.name.clone(), surface);
    }
    if !recipe.data.is_empty()
        && let Some(surface) = build_simple_list_surface(
            "data",
            SurfaceKind::Data,
            &recipe.data,
            &expander,
            &mut incomplete,
            &mut skipped,
        )
    {
        surfaces.entry("data".to_string()).or_insert(surface);
    }
    if let Some(surface) = build_simple_list_surface(
        "defaults",
        SurfaceKind::Config,
        &recipe.defaults,
        &expander,
        &mut incomplete,
        &mut skipped,
    ) {
        surfaces.insert(surface.name.clone(), surface);
    }
    if let Some(surface) = build_history_surface(recipe, &expander, &mut incomplete, &mut skipped) {
        surfaces.insert(surface.name.clone(), surface);
    }
    if let Some(surface) = build_plist_surface(recipe, &expander, &mut incomplete, &mut skipped) {
        surfaces.insert(surface.name.clone(), surface);
    }
    if let Some(surface) = build_env_surface(recipe, host) {
        surfaces.insert(surface.name.clone(), surface);
    }

    BuiltComponent {
        recipe: recipe.clone(),
        bins,
        surfaces,
        incomplete,
        skipped,
    }
}

fn build_config_surface(
    recipe: &Recipe,
    host: &Host,
    expander: &Expander<'_>,
    incomplete: &mut bool,
    skipped: &mut Vec<String>,
) -> Option<BuiltSurface> {
    let mut roots: Vec<(PathBuf, Layer, ComponentSource)> = Vec::new();
    if recipe.config_dirs.is_empty() {
        let convention = format!("~/.config/{}", recipe.name);
        if let Ok(path) = expander.expand(&convention)
            && path.exists()
        {
            roots.push((path, Layer::User, ComponentSource::Convention));
        }
    } else {
        for raw in &recipe.config_dirs {
            match expander.expand(raw) {
                Ok(path) => {
                    let layer = classify_config_root(&path, host);
                    if !path.exists() {
                        *incomplete = true;
                        skipped.push(format!("config_dirs: {} not present", path.display()));
                    }
                    roots.push((path, layer, ComponentSource::Recipe));
                }
                Err(reason) => {
                    *incomplete = true;
                    skipped.push(format!("config_dirs: {reason}"));
                }
            }
        }
    }
    if roots.is_empty() {
        return None;
    }
    let source = roots
        .iter()
        .map(|(_, _, source)| *source)
        .min_by_key(|source| source.rank())
        .unwrap_or(ComponentSource::Recipe);
    let mut grouped: BTreeMap<u8, (Layer, Vec<String>, Vec<PathBuf>)> = BTreeMap::new();
    let mut all_members = Vec::new();
    let mut existing_roots = Vec::new();
    for (root, layer, _) in &roots {
        if root.exists() {
            existing_roots.push(root.clone());
        }
        let members = config_members(root);
        if !members.is_empty() {
            all_members.extend(members.iter().cloned());
        }
        let entry = grouped
            .entry(layer.table_order())
            .or_insert((*layer, Vec::new(), Vec::new()));
        entry.1.push(root.display().to_string());
        entry.2.extend(members);
    }
    if all_members.is_empty() {
        return None;
    }
    let entries: Vec<LayerEntry> = grouped
        .into_values()
        .map(|(layer, sources, members)| {
            LayerEntry::new(layer, sources.join(", "), list_paths(&members))
        })
        .collect();
    let ordered = layers_of(entries);
    let value = winning_entry(&ordered)
        .map(|entry| entry.value.clone())
        .unwrap_or_else(|| DataValue::List(Vec::new()));
    Some(BuiltSurface::new(
        "config",
        SurfaceKind::Config,
        source,
        value,
        all_members,
        existing_roots,
        Some(ordered),
    ))
}

fn build_path_surface(
    name: &str,
    surface_kind: SurfaceKind,
    raws: &[String],
    only_fish: bool,
    expander: &Expander<'_>,
    incomplete: &mut bool,
    skipped: &mut Vec<String>,
) -> Option<BuiltSurface> {
    let mut paths = Vec::new();
    let mut roots = Vec::new();
    if raws.is_empty() {
        return None;
    }
    for raw in raws {
        match expander.expand(raw) {
            Ok(root) => {
                if !root.exists() {
                    *incomplete = true;
                    skipped.push(format!("{name}: {} not present", root.display()));
                    continue;
                }
                roots.push(root.clone());
                let members = members_under(&root, only_fish);
                if members.is_empty() {
                    paths.push(root);
                } else {
                    paths.extend(members);
                }
            }
            Err(reason) => {
                *incomplete = true;
                skipped.push(format!("{name}: {reason}"));
            }
        }
    }
    if paths.is_empty() {
        return None;
    }
    dedupe_paths(&mut paths);
    Some(BuiltSurface::new(
        name,
        surface_kind,
        ComponentSource::Recipe,
        list_paths(&paths),
        paths,
        roots,
        None,
    ))
}

fn build_single_dir_surface(
    name: &str,
    surface_kind: SurfaceKind,
    raw: Option<&str>,
    convention: &str,
    expander: &Expander<'_>,
    incomplete: &mut bool,
    skipped: &mut Vec<String>,
) -> Option<BuiltSurface> {
    let (raw_value, mut source) = match raw {
        Some(value) => (value.to_string(), ComponentSource::Recipe),
        None => (
            convention.trim_end_matches('/').to_string(),
            ComponentSource::Convention,
        ),
    };
    let mut path = match expander.expand(&raw_value) {
        Ok(path) => path,
        Err(reason) => {
            if raw.is_some() {
                *incomplete = true;
                skipped.push(format!("{name}: {reason}"));
            }
            return None;
        }
    };
    if !path.exists() && raw.is_none() {
        // Convention: for state, also try ~/.local/state/<name>.
        if name == "state" {
            let alt = expander.expand(&format!(
                "~/.local/state/{}",
                convention.trim_start_matches("~/.local/share/")
            ));
            if let Ok(alt) = alt
                && alt.exists()
            {
                path = alt;
                source = ComponentSource::Convention;
            }
        }
    }
    if !path.exists() {
        if raw.is_some() {
            *incomplete = true;
            skipped.push(format!("{name}: {} not present", path.display()));
        }
        return None;
    }
    Some(BuiltSurface::new(
        name,
        surface_kind,
        source,
        list_paths(std::slice::from_ref(&path)),
        vec![path],
        Vec::new(),
        None,
    ))
}

fn build_man_surface(
    recipe: &Recipe,
    host: &Host,
    expander: &Expander<'_>,
    incomplete: &mut bool,
    skipped: &mut Vec<String>,
) -> Option<BuiltSurface> {
    let mut paths = Vec::new();
    for raw in &recipe.man {
        let expanded = if raw.starts_with('/') || raw.starts_with('~') || raw.starts_with('$') {
            expander.expand(raw)
        } else {
            let Some(prefix) = &host.prefix else {
                *incomplete = true;
                skipped.push(format!("man: missing prefix for `{raw}`"));
                continue;
            };
            expander.expand(&format!("{}/share/man/{}", prefix.display(), raw))
        };
        match expanded {
            Ok(path) => {
                if path.exists() {
                    paths.push(path);
                } else {
                    *incomplete = true;
                    skipped.push(format!("man: {} not present", path.display()));
                }
            }
            Err(reason) => {
                *incomplete = true;
                skipped.push(format!("man: {reason}"));
            }
        }
    }
    if paths.is_empty() {
        return None;
    }
    Some(BuiltSurface::new(
        "man",
        SurfaceKind::Man,
        ComponentSource::Recipe,
        list_paths(&paths),
        paths,
        Vec::new(),
        None,
    ))
}

fn build_simple_list_surface(
    name: &str,
    surface_kind: SurfaceKind,
    raws: &[String],
    expander: &Expander<'_>,
    incomplete: &mut bool,
    skipped: &mut Vec<String>,
) -> Option<BuiltSurface> {
    let mut paths = Vec::new();
    for raw in raws {
        match expander.expand(raw) {
            Ok(path) => {
                if path.exists() {
                    paths.push(path);
                } else {
                    *incomplete = true;
                    skipped.push(format!("{name}: {} not present", path.display()));
                }
            }
            Err(reason) => {
                *incomplete = true;
                skipped.push(format!("{name}: {reason}"));
            }
        }
    }
    if paths.is_empty() {
        return None;
    }
    Some(BuiltSurface::new(
        name,
        surface_kind,
        ComponentSource::Recipe,
        list_paths(&paths),
        paths,
        Vec::new(),
        None,
    ))
}

fn build_history_surface(
    recipe: &Recipe,
    expander: &Expander<'_>,
    incomplete: &mut bool,
    skipped: &mut Vec<String>,
) -> Option<BuiltSurface> {
    let raw = recipe.history.as_deref()?;
    match expander.expand(raw) {
        Ok(path) if path.exists() => Some(BuiltSurface::new(
            "history",
            SurfaceKind::History,
            ComponentSource::Recipe,
            list_paths(std::slice::from_ref(&path)),
            vec![path],
            Vec::new(),
            None,
        )),
        Ok(path) => {
            *incomplete = true;
            skipped.push(format!("history: {} not present", path.display()));
            None
        }
        Err(reason) => {
            *incomplete = true;
            skipped.push(format!("history: {reason}"));
            None
        }
    }
}

fn build_plist_surface(
    recipe: &Recipe,
    expander: &Expander<'_>,
    incomplete: &mut bool,
    skipped: &mut Vec<String>,
) -> Option<BuiltSurface> {
    let id = recipe.plist_bundle_id.as_deref()?;
    let mut paths = Vec::new();
    for raw in [
        format!("~/Library/Preferences/{id}.plist"),
        format!("~/Library/Application Support/{id}"),
    ] {
        match expander.expand(&raw) {
            Ok(path) if path.exists() => paths.push(path),
            Ok(_) => {}
            Err(reason) => {
                *incomplete = true;
                skipped.push(format!("plist: {reason}"));
            }
        }
    }
    if paths.is_empty() {
        *incomplete = true;
        skipped.push(format!("plist: no macOS surface for `{id}`"));
        return None;
    }
    Some(BuiltSurface::new(
        "plist",
        SurfaceKind::Plist,
        ComponentSource::Recipe,
        list_paths(&paths),
        paths,
        Vec::new(),
        None,
    ))
}

fn build_env_surface(recipe: &Recipe, host: &Host) -> Option<BuiltSurface> {
    let names: Vec<String> = recipe
        .env
        .iter()
        .filter(|name| host.env.contains_key(name.as_str()))
        .cloned()
        .collect();
    if names.is_empty() {
        return None;
    }
    let value = DataValue::List(names.iter().cloned().map(DataValue::Str).collect());
    Some(BuiltSurface::new(
        "env",
        SurfaceKind::Env,
        ComponentSource::Recipe,
        value,
        Vec::new(),
        Vec::new(),
        None,
    ))
}

fn dedupe_paths(paths: &mut Vec<PathBuf>) {
    let mut seen = BTreeSet::new();
    paths.retain(|path| seen.insert(path.clone()));
}

/// A membership record: the components a node belongs to and the strongest source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Membership {
    /// Component cell names (`comp.fish`, …).
    pub components: Vec<String>,
    /// The strongest source among the memberships.
    pub source: ComponentSource,
}

impl Membership {
    fn new(component: &str, source: ComponentSource) -> Self {
        Self {
            components: vec![component.to_string()],
            source,
        }
    }

    fn add(&mut self, component: &str, source: ComponentSource) {
        if !self.components.iter().any(|existing| existing == component) {
            self.components.push(component.to_string());
        }
        self.source = self.source.strongest(source);
    }

    fn merge(&mut self, other: &Membership) {
        for component in &other.components {
            if !self.components.iter().any(|existing| existing == component) {
                self.components.push(component.clone());
            }
        }
        self.source = self.source.strongest(other.source);
    }
}

/// The component membership index shared by the comp resolver and the graph.
#[derive(Debug, Clone, Default)]
pub struct MembershipIndex {
    cells: BTreeMap<String, Membership>,
    paths: BTreeMap<PathBuf, Membership>,
    config_roots: BTreeMap<PathBuf, Membership>,
}

impl MembershipIndex {
    /// Whether nothing is indexed.
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty() && self.paths.is_empty() && self.config_roots.is_empty()
    }

    /// Record a component on an exact cell path.
    pub fn insert_cell(
        &mut self,
        cell_path: impl Into<String>,
        component: &str,
        source: ComponentSource,
    ) {
        self.cells
            .entry(cell_path.into())
            .and_modify(|entry| entry.add(component, source))
            .or_insert_with(|| Membership::new(component, source));
    }

    /// Record a component on a file or directory path.
    pub fn insert_path(&mut self, path: PathBuf, component: &str, source: ComponentSource) {
        self.paths
            .entry(path)
            .and_modify(|entry| entry.add(component, source))
            .or_insert_with(|| Membership::new(component, source));
    }

    /// Record a component on a configuration root (config cells under it are members).
    pub fn insert_config_root(&mut self, root: PathBuf, component: &str, source: ComponentSource) {
        self.config_roots
            .entry(root)
            .and_modify(|entry| entry.add(component, source))
            .or_insert_with(|| Membership::new(component, source));
    }

    /// Look up membership for a cell path and its value.
    pub fn lookup(
        &self,
        path: &CellPath,
        value: &DataValue,
        home: Option<&Path>,
    ) -> Option<Membership> {
        if let Some(membership) = self.cells.get(&path.to_string()) {
            return Some(membership.clone());
        }
        if path.root == "config"
            && let Some(first) = path.segments.first().and_then(key_of)
            && let Some(file) = expand_config_file_key(&first, home)
        {
            if let Some(membership) = self.paths.get(&file) {
                return Some(membership.clone());
            }
            for (root, membership) in &self.config_roots {
                if file.starts_with(root) {
                    return Some(membership.clone());
                }
            }
        }
        match value {
            DataValue::Path(path) => self.paths.get(path).cloned(),
            DataValue::List(items) => {
                let mut combined: Option<Membership> = None;
                for item in items {
                    if let DataValue::Path(path) = item
                        && let Some(membership) = self.paths.get(path)
                    {
                        match &mut combined {
                            Some(existing) => existing.merge(membership),
                            None => combined = Some(membership.clone()),
                        }
                    }
                }
                combined
            }
            _ => None,
        }
    }

    /// Apply membership facets to a resolved cell (used by the graph and the comp resolver).
    pub fn apply_cell(&self, cell: &mut Cell, home: Option<&Path>) {
        if self.is_empty() {
            return;
        }
        if let Some(membership) = self.lookup(&cell.path, &cell.value, home) {
            merge_cell_facets(cell, &membership);
        }
    }

    /// Apply membership facets to a `FacetMap` (used by `Graph::facets`).
    pub fn apply_facets(
        &self,
        path: &CellPath,
        value: Option<&DataValue>,
        facets: &mut FacetMap,
        home: Option<&Path>,
    ) {
        if self.is_empty() {
            return;
        }
        let null = DataValue::Null;
        let value_ref = value.unwrap_or(&null);
        if let Some(membership) = self.lookup(path, value_ref, home) {
            let existing = facet_membership(facets);
            let merged = match existing {
                Some(mut current) => {
                    current.merge(&membership);
                    current
                }
                None => membership,
            };
            facets.set(
                Facet::Component,
                DataValue::List(
                    merged
                        .components
                        .iter()
                        .cloned()
                        .map(DataValue::Str)
                        .collect(),
                ),
            );
            facets.set(
                Facet::ComponentSrc,
                DataValue::Str(merged.source.as_str().to_string()),
            );
        }
    }
}

fn key_of(segment: &codex_proto::Segment) -> Option<String> {
    match &segment.kind {
        SegmentKind::Key(key) => Some(key.clone()),
        _ => None,
    }
}

fn expand_config_file_key(key: &str, home: Option<&Path>) -> Option<PathBuf> {
    if key == "~" {
        return home.map(Path::to_path_buf);
    }
    if let Some(rest) = key.strip_prefix("~/") {
        return home.map(|home| home.join(rest));
    }
    if let Some(rest) = key.strip_prefix("$HOME/") {
        return home.map(|home| home.join(rest));
    }
    let path = PathBuf::from(key);
    path.is_absolute().then_some(path)
}

fn merge_cell_facets(cell: &mut Cell, membership: &Membership) {
    let existing = facet_membership(&cell.facets);
    let merged = match existing {
        Some(mut current) => {
            current.merge(membership);
            current
        }
        None => membership.clone(),
    };
    cell.set_facet(
        Facet::Component,
        DataValue::List(
            merged
                .components
                .iter()
                .cloned()
                .map(DataValue::Str)
                .collect(),
        ),
    );
    cell.set_facet(
        Facet::ComponentSrc,
        DataValue::Str(merged.source.as_str().to_string()),
    );
}

fn facet_membership(facets: &FacetMap) -> Option<Membership> {
    let components = match facets.value(Facet::Component) {
        Some(DataValue::List(items)) => items
            .iter()
            .filter_map(|item| match item {
                DataValue::Str(text) => Some(text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>(),
        _ => return None,
    };
    if components.is_empty() {
        return None;
    }
    let source = facets
        .value(Facet::ComponentSrc)
        .and_then(DataValue::as_str)
        .and_then(ComponentSource::from_name)
        .unwrap_or(ComponentSource::Recipe);
    Some(Membership { components, source })
}

fn insert_surface_membership(index: &mut MembershipIndex, name: &str, surface: &BuiltSurface) {
    let component = format!("comp.{name}");
    let surface_cell = format!("{component}.{}", surface.name);
    index.insert_cell(surface_cell.clone(), &component, surface.source);
    for root in &surface.roots {
        index.insert_path(root.clone(), &component, surface.source);
    }
    for path in &surface.paths {
        index.insert_path(path.clone(), &component, surface.source);
    }
    for (key, path) in &surface.members {
        index.insert_path(path.clone(), &component, surface.source);
        index.insert_cell(format!("{surface_cell}.{key}"), &component, surface.source);
    }
    if surface.name == "config" {
        for root in &surface.roots {
            index.insert_config_root(root.clone(), &component, surface.source);
        }
    }
}

/// The `comp` domain resolver built from recipes and a [`Host`].
#[derive(Debug)]
pub struct CompResolver {
    host: Host,
    components: BTreeMap<String, BuiltComponent>,
    membership: MembershipIndex,
    error: Option<CodexError>,
}

impl CompResolver {
    /// Build the component resolver for `host`.
    pub fn from_host(host: &Host) -> Self {
        let recipes = match Recipes::load(host) {
            Ok(recipes) => recipes,
            Err(err) => {
                return Self {
                    host: host.clone(),
                    components: BTreeMap::new(),
                    membership: MembershipIndex::default(),
                    error: Some(err),
                };
            }
        };
        let mut membership = MembershipIndex::default();
        let mut components = BTreeMap::new();
        for (name, recipe) in recipes.components {
            let built = build_component(&recipe, host);
            let component = format!("comp.{name}");
            membership.insert_cell(component.clone(), &component, ComponentSource::Recipe);
            for bin in &recipe.bins {
                if !bin.contains('/') {
                    membership.insert_cell(
                        format!("bin.{bin}"),
                        &component,
                        ComponentSource::Recipe,
                    );
                }
            }
            for path in &built.bins {
                membership.insert_path(path.clone(), &component, ComponentSource::Recipe);
            }
            if !recipe.bins.is_empty() {
                membership.insert_cell(
                    format!("comp.{name}.bins"),
                    &component,
                    ComponentSource::Recipe,
                );
            }
            for surface in built.surfaces.values() {
                insert_surface_membership(&mut membership, &name, surface);
            }
            components.insert(name, built);
        }
        Self {
            host: host.clone(),
            components,
            membership,
            error: None,
        }
    }

    /// The membership index the graph uses to annotate member cells.
    pub fn membership(&self) -> &MembershipIndex {
        &self.membership
    }

    /// The loaded recipe map (for tests and callers that want the recipe data).
    pub fn recipes(&self) -> Result<Recipes, CodexError> {
        if let Some(err) = &self.error {
            return Err(err.clone());
        }
        Ok(Recipes {
            components: self
                .components
                .iter()
                .map(|(name, built)| (name.clone(), built.recipe.clone()))
                .collect(),
        })
    }

    fn root_cell(&self, path: &CellPath) -> Cell {
        let mut cell = Cell::new(path.clone(), CellKind::Directory, DataValue::Null);
        cell.set_facet(Facet::Value, DataValue::Null);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("Null".to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str("components computed from recipes (§7.9)".to_string()),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell
    }

    fn component_cell(&self, path: &CellPath, name: &str, built: &BuiltComponent) -> Cell {
        let value = built.summary();
        let surface_count = built.surfaces.len();
        let mut cell = Cell::new(path.clone(), CellKind::Directory, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("Map".to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!(
                "component `{name}`: {surface_count} surfaces present (recipe `{}`; {} skipped)",
                built.recipe.origin,
                built.skipped.len()
            )),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Source, DataValue::Str(built.recipe.origin.clone()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_facet(Facet::Incomplete, DataValue::Bool(built.incomplete));
        cell.set_facet(Facet::Coverage, built.coverage());
        cell
    }

    fn bins_cell(&self, path: &CellPath, built: &BuiltComponent) -> Cell {
        let value = list_paths(&built.bins);
        let mut cell = Cell::new(path.clone(), CellKind::Directory, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("List[Path]".to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!(
                "binaries of comp.{} in PATH order ({})",
                built.recipe.name,
                built.bins.len()
            )),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Source, DataValue::Str(built.recipe.origin.clone()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_null_facet(
            Facet::Hash,
            NullReason::not_computed("a path list has no file bytes"),
        );
        cell
    }

    fn surface_cell(
        &self,
        path: &CellPath,
        component: &str,
        surface: &BuiltSurface,
        recipe_origin: &str,
    ) -> Cell {
        let type_label = match &surface.value {
            DataValue::List(items) => match items.first() {
                Some(DataValue::Str(_)) | Some(DataValue::Bool(_)) | Some(DataValue::Int(_)) => {
                    "List[Str]"
                }
                _ => "List[Path]",
            },
            _ => "Value",
        };
        let mut cell = Cell::new(path.clone(), CellKind::Directory, surface.value.clone());
        cell.set_facet(Facet::Value, surface.value.clone());
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(Facet::Type, DataValue::Str(type_label.to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!(
                "{} surface of comp.{component} (surface_kind: {}; source: {})",
                surface.name,
                surface.surface_kind.as_str(),
                surface.source.as_str()
            )),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Source, DataValue::Str(recipe_origin.to_string()));
        cell.set_facet(
            Facet::Ext,
            DataValue::Str(surface.surface_kind.as_str().to_string()),
        );
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_null_facet(
            Facet::Hash,
            NullReason::not_computed("a component surface has no single file"),
        );
        if let Some(layers) = &surface.layers {
            apply_layers(&mut cell, layers.clone());
        }
        cell
    }

    fn member_cell(
        &self,
        path: &CellPath,
        component: &str,
        surface: &BuiltSurface,
        member_path: &Path,
    ) -> Cell {
        let kind = if member_path.is_dir() {
            CellKind::Directory
        } else {
            CellKind::File
        };
        let value = DataValue::Path(member_path.to_path_buf());
        let mut cell = Cell::new(path.clone(), kind, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, kind.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("Path".to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!(
                "{} member of comp.{component}",
                surface.surface_kind.as_str()
            )),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(
            Facet::Source,
            DataValue::Str(member_path.display().to_string()),
        );
        cell.set_facet(
            Facet::Ext,
            DataValue::Str(surface.surface_kind.as_str().to_string()),
        );
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell
    }

    fn segmented_keys(path: &CellPath) -> Result<Vec<String>, CodexError> {
        path.segments
            .iter()
            .map(|segment| match &segment.kind {
                SegmentKind::Key(key) => Ok(key.clone()),
                _ => Err(CodexError::NotFound {
                    path: path.to_string(),
                    candidates: Vec::new(),
                }),
            })
            .collect()
    }

    fn finish_cell(&self, mut cell: Cell) -> Cell {
        self.membership.apply_cell(&mut cell, Some(&self.host.home));
        cell
    }
}

impl Resolver for CompResolver {
    fn domain(&self) -> &'static str {
        "comp"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        if let Some(err) = &self.error {
            return Err(err.clone());
        }
        if path.is_root() {
            return Ok(self.finish_cell(self.root_cell(path)));
        }
        let keys = Self::segmented_keys(path)?;
        let Some(name) = keys.first().map(String::as_str) else {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            });
        };
        let Some(built) = self.components.get(name) else {
            if path.segments.iter().any(|segment| segment.optional) {
                return Ok(optional_null(path, &format!("no component `{name}`")));
            }
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: nearby(name, self.components.keys().map(String::as_str)),
            });
        };
        if keys.len() == 1 {
            return Ok(self.finish_cell(self.component_cell(path, name, built)));
        }
        let child = keys[1].as_str();
        if child == "bins" {
            if keys.len() > 2 {
                return self.resolve_deep_bins(path, built, &keys[2..]);
            }
            return Ok(self.finish_cell(self.bins_cell(path, built)));
        }
        let Some(surface) = built.surfaces.get(child) else {
            if path.segments.iter().any(|segment| segment.optional) {
                return Ok(optional_null(
                    path,
                    &format!("comp.{name} has no surface `{child}`"),
                ));
            }
            let mut candidates: Vec<&str> = built.surfaces.keys().map(String::as_str).collect();
            if !built.recipe.bins.is_empty() {
                candidates.push("bins");
            }
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: nearby(child, candidates.into_iter()),
            });
        };
        if keys.len() == 2 {
            return Ok(self.finish_cell(self.surface_cell(
                path,
                name,
                surface,
                &built.recipe.origin,
            )));
        }
        if keys.len() == 3 {
            for (key, member_path) in &surface.members {
                if key == &keys[2] {
                    return Ok(self.finish_cell(self.member_cell(
                        path,
                        name,
                        surface,
                        member_path,
                    )));
                }
            }
        }
        if path.segments.last().is_some_and(|segment| segment.optional) {
            return Ok(optional_null(
                path,
                &format!(
                    "no member `{}` of comp.{name}.{child}",
                    keys.get(2).map(String::as_str).unwrap_or("")
                ),
            ));
        }
        let candidates: Vec<&str> = surface
            .members
            .iter()
            .map(|(key, _)| key.as_str())
            .collect();
        Err(CodexError::NotFound {
            path: path.to_string(),
            candidates: if keys.len() == 3 {
                nearby(&keys[2], candidates.into_iter())
            } else {
                Vec::new()
            },
        })
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        if let Some(err) = &self.error {
            return Err(err.clone());
        }
        if path.is_root() {
            let mut cells: Vec<Cell> = Vec::new();
            for name in self.components.keys() {
                let child = child_path(path, name);
                cells.push(self.resolve(&child)?);
            }
            cells.sort_by_key(|cell| cell.path.to_string());
            return Ok(cells);
        }
        let keys = Self::segmented_keys(path)?;
        let Some(name) = keys.first().map(String::as_str) else {
            return Ok(Vec::new());
        };
        let Some(built) = self.components.get(name) else {
            return Ok(Vec::new());
        };
        if keys.len() == 1 {
            let mut cells = Vec::new();
            if !built.recipe.bins.is_empty() {
                let child = child_path(path, "bins");
                cells.push(self.resolve(&child)?);
            }
            for surface_name in built.surfaces.keys() {
                let child = child_path(path, surface_name);
                cells.push(self.resolve(&child)?);
            }
            cells.sort_by_key(|cell| cell.path.to_string());
            return Ok(cells);
        }
        if keys.len() == 2 {
            let child = keys[1].as_str();
            if child == "bins" {
                let mut cells: Vec<Cell> = Vec::new();
                let mut used = BTreeSet::new();
                for bin_path in &built.bins {
                    let key = unique_member_key(bin_path, &mut used);
                    let member_path = child_path(path, &key);
                    let value = DataValue::Path(bin_path.clone());
                    let mut cell = Cell::new(member_path.clone(), CellKind::Binary, value.clone());
                    cell.set_facet(Facet::Value, value);
                    cell.set_facet(Facet::Kind, CellKind::Binary.to_value());
                    cell.set_facet(Facet::Type, DataValue::Str("Path".to_string()));
                    cell.set_facet(
                        Facet::Desc,
                        DataValue::Str(format!("binary of comp.{name}")),
                    );
                    cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
                    cell.set_facet(Facet::Tier, DataValue::Int(2));
                    cells.push(self.finish_cell(cell));
                }
                cells.sort_by_key(|cell| cell.path.to_string());
                return Ok(cells);
            }
            if let Some(surface) = built.surfaces.get(child) {
                let mut cells: Vec<Cell> = Vec::new();
                for (key, member_path) in &surface.members {
                    let member = child_path(path, key);
                    cells.push(self.finish_cell(self.member_cell(
                        &member,
                        name,
                        surface,
                        member_path,
                    )));
                }
                cells.sort_by_key(|cell| cell.path.to_string());
                return Ok(cells);
            }
        }
        Ok(Vec::new())
    }

    fn facets(&self, path: &CellPath, wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let mut cell = self.resolve(path)?;
        for &facet in wanted {
            if cell.facet_value(facet).is_some() || cell.facets.is_null(facet) {
                continue;
            }
            let reason = match facet {
                Facet::Size | Facet::Mtime => {
                    NullReason::not_applicable_to_facet(facet, CellKind::Directory)
                }
                other => not_computed_in_m0(other, "comp"),
            };
            cell.set_null_facet(facet, reason);
        }
        Ok(cell.facets)
    }
}

impl CompResolver {
    fn resolve_deep_bins(
        &self,
        path: &CellPath,
        built: &BuiltComponent,
        rest: &[String],
    ) -> Result<Cell, CodexError> {
        if rest.len() != 1 {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            });
        }
        let mut used = BTreeSet::new();
        for bin_path in &built.bins {
            let key = unique_member_key(bin_path, &mut used);
            if key == rest[0] {
                let value = DataValue::Path(bin_path.clone());
                let mut cell = Cell::new(path.clone(), CellKind::Binary, value.clone());
                cell.set_facet(Facet::Value, value);
                cell.set_facet(Facet::Kind, CellKind::Binary.to_value());
                cell.set_facet(Facet::Type, DataValue::Str("Path".to_string()));
                cell.set_facet(
                    Facet::Desc,
                    DataValue::Str(format!("binary of comp.{}", built.recipe.name)),
                );
                cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
                cell.set_facet(Facet::Tier, DataValue::Int(2));
                return Ok(self.finish_cell(cell));
            }
        }
        if path.segments.last().is_some_and(|segment| segment.optional) {
            return Ok(optional_null(path, "no such binary candidate"));
        }
        Err(CodexError::NotFound {
            path: path.to_string(),
            candidates: Vec::new(),
        })
    }
}
