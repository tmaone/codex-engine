//! The `ctx` domain — the session context (§7.10 C8, R37; M2.5-DoR D3): `ctx.cwd`, `ctx.loc`,
//! `ctx.prev`, `ctx.stack`, `ctx.aliases.<name>`, `ctx.imports.<name>` and `ctx.history`.
//!
//! The session store is `<state>/session.json` under the `codex-write` state dir
//! (`CODEX_STATE_DIR`, else `$XDG_STATE_HOME/codex`, else the platform default): 0700 directory,
//! 0600 atomic JSON write. History is bounded at [`HISTORY_CAP`] entries (200), newest first,
//! each `{path, ts, via}` with `via ∈ {cd, pushd, import, get}` and an RFC 3339 UTC `ts`.
//!
//! User aliases come from `<config_home>/config.toml` under the `[aliases]` table (a map of
//! `name = "<cell path>"`; `[aliases.<name>]` with a `path` string is also accepted); session
//! aliases and imports live only in the session file. T134's `codex_config_home` rule applies:
//! `CODEX_CONFIG_HOME` → `$XDG_CONFIG_HOME/codex` → `$HOME/.config/codex`.
//!
//! `@count` on `ctx.history` has no member in the closed facet vocabulary (`codex-proto` is out
//! of this order's scope): it is carried as [`Facet::Children`] (and `@recent` carries the recent
//! path strings); `codex get ...@count` maps the facet name onto that count in `get.rs`.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use codex_formats::{Adapter, TomlAdapter};
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Facet, FacetMap, Map,
    NullReason, Segment, SegmentKind, Span, parse_path,
};
use codex_write::StateDir;
use serde::{Deserialize, Serialize};

use crate::graph::{Graph, KNOWN_DOMAINS};
use crate::host::Host;
use crate::resolver::{Resolver, child_path, nearby, not_computed_in_m0, optional_null};

/// The history bound (§7.10 C8; recorded in ORD-135 RESULT): 200 entries, newest first.
pub const HISTORY_CAP: usize = 200;
/// `via` value for `cd` (and `cd -`, and `popd` since it is not in the vocabulary).
pub const VIA_CD: &str = "cd";
/// `via` value for `pushd`.
pub const VIA_PUSHD: &str = "pushd";
/// `via` value for `import`.
pub const VIA_IMPORT: &str = "import";
/// `via` value for a unique-prefix binding made by `codex get`.
pub const VIA_GET: &str = "get";

/// One session history entry: `{path, ts, via}` (§7.10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// The location (an absolute fs path or a graph cell path).
    pub path: String,
    /// RFC 3339 UTC timestamp.
    pub ts: String,
    /// How the location was entered (`cd`, `pushd`, `import`, `get`).
    pub via: String,
}

/// The persisted session state (`session.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionState {
    /// The session's current directory (always an absolute fs path).
    pub cwd: String,
    /// The location cursor: an absolute fs path or a graph cell path.
    pub loc: String,
    /// The previous location (`cd -`); `None` when there is none.
    pub prev: Option<String>,
    /// The pushd/popd stack, oldest first.
    pub stack: Vec<String>,
    /// Session aliases: name → bound cell path.
    pub aliases: BTreeMap<String, String>,
    /// Session imports: alias → bound cell path (the syntactic import record).
    pub imports: BTreeMap<String, String>,
    /// Recent locations, newest first, capped at [`HISTORY_CAP`].
    pub history: Vec<HistoryEntry>,
}

impl SessionState {
    /// The default state for a home directory: cwd and loc are `home`, everything else empty.
    pub fn default_for(home: &Path) -> Self {
        let path = home.display().to_string();
        Self {
            cwd: path.clone(),
            loc: path,
            prev: None,
            stack: Vec::new(),
            aliases: BTreeMap::new(),
            imports: BTreeMap::new(),
            history: Vec::new(),
        }
    }

    /// Insert a history entry at the front (newest first), enforcing [`HISTORY_CAP`].
    pub fn push_history(&mut self, path: impl Into<String>, via: &str, ts: impl Into<String>) {
        self.history.insert(
            0,
            HistoryEntry {
                path: path.into(),
                ts: ts.into(),
                via: via.to_string(),
            },
        );
        self.history.truncate(HISTORY_CAP);
    }

    /// The typed value of a location: a `Path` for an fs location (absolute), a `Str` for a
    /// graph cell path.
    pub fn location_value(location: &str) -> DataValue {
        if location.starts_with('/') {
            DataValue::Path(PathBuf::from(location))
        } else {
            DataValue::Str(location.to_string())
        }
    }

    /// The `@type` label of a location value (`Path` or `CellPath`).
    pub fn location_type(location: &str) -> &'static str {
        if location.starts_with('/') {
            "Path"
        } else {
            "CellPath"
        }
    }
}

/// The session store: the state root, the user's home, the config path for user aliases and the
/// uid stamped on ctx entries.
#[derive(Debug, Clone)]
pub struct SessionStore {
    state_root: PathBuf,
    home: PathBuf,
    config_path: PathBuf,
    uid: String,
}

impl SessionStore {
    /// Build the store for an injected [`Host`] (hermetic tests and the graph).
    pub fn for_host(host: &Host) -> Self {
        let state_root = StateDir::resolve(
            host.var("CODEX_STATE_DIR"),
            host.var("XDG_STATE_HOME"),
            Some(&host.home),
        )
        .unwrap_or_else(|| host.home.join(".local/state/codex"));
        Self {
            state_root,
            home: host.home.clone(),
            config_path: codex_config_home(host).join("config.toml"),
            uid: host.uid.clone(),
        }
    }

    /// Build the store from the current process environment.
    pub fn discover() -> Self {
        Self::for_host(&Host::process())
    }

    /// The state root (`<state>/session.json` lives here).
    pub fn state_root(&self) -> &Path {
        &self.state_root
    }

    /// The user's home directory.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// The user alias config path (`<config_home>/config.toml`).
    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    /// The uid put in `@by`.
    pub fn uid(&self) -> &str {
        &self.uid
    }

    /// The session file path (`<state>/session.json`).
    pub fn session_path(&self) -> PathBuf {
        self.state_root.join("session.json")
    }

    /// Load the session; a missing file yields the defaults with cwd/loc = `$HOME`.
    pub fn load(&self) -> Result<SessionState, CodexError> {
        let path = self.session_path();
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Ok(SessionState::default_for(&self.home));
            }
            Err(err) => {
                return Err(CodexError::Coded(
                    ErrorPayload::new(
                        ErrorCode::Validation,
                        format!("cannot stat the session file `{}`: {err}", path.display()),
                    )
                    .with_path(path.display().to_string()),
                ));
            }
        };
        if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
            return Err(CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::UnsafePath,
                    format!(
                        "the session file `{}` is not a regular file",
                        path.display()
                    ),
                )
                .with_path(path.display().to_string()),
            ));
        }
        let text = fs::read_to_string(&path).map_err(|err| {
            CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::Validation,
                    format!("cannot read the session file `{}`: {err}", path.display()),
                )
                .with_path(path.display().to_string()),
            )
        })?;
        let mut state: SessionState = serde_json::from_str(&text).map_err(|err| {
            CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::Parse,
                    format!("the session file `{}` is corrupt: {err}", path.display()),
                )
                .with_path(path.display().to_string()),
            )
        })?;
        if state.cwd.is_empty() {
            state.cwd = self.home.display().to_string();
        }
        if state.loc.is_empty() {
            state.loc = state.cwd.clone();
        }
        state.history.truncate(HISTORY_CAP);
        Ok(state)
    }

    /// Persist the session atomically: 0700 state root, 0600 temp file, sync, rename.
    pub fn save(&self, state: &SessionState) -> Result<(), CodexError> {
        StateDir::at(&self.state_root)?;
        let _ = fs::set_permissions(&self.state_root, fs::Permissions::from_mode(0o700));
        let path = self.session_path();
        if let Ok(metadata) = fs::symlink_metadata(&path)
            && metadata.file_type().is_symlink()
        {
            return Err(CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::UnsafePath,
                    format!(
                        "the session file `{}` is a symlink: refused",
                        path.display()
                    ),
                )
                .with_path(path.display().to_string()),
            ));
        }
        let mut text = serde_json::to_string(state).map_err(|err| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("cannot encode the session state: {err}"),
            ))
        })?;
        text.push('\n');
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let temp = self
            .state_root
            .join(format!(".session.{}.{nanos}.tmp", std::process::id()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|err| {
                CodexError::Coded(
                    ErrorPayload::new(
                        ErrorCode::NotWritable,
                        format!(
                            "cannot create the session temp file `{}`: {err}",
                            temp.display()
                        ),
                    )
                    .with_path(temp.display().to_string()),
                )
            })?;
        let write_result = (|| -> std::io::Result<()> {
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            Ok(())
        })();
        drop(file);
        if let Err(err) = write_result {
            let _ = fs::remove_file(&temp);
            return Err(CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::NotWritable,
                    format!(
                        "cannot write the session temp file `{}`: {err}",
                        temp.display()
                    ),
                )
                .with_path(temp.display().to_string()),
            ));
        }
        if let Err(err) = fs::rename(&temp, &path) {
            let _ = fs::remove_file(&temp);
            return Err(CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::NotWritable,
                    format!(
                        "cannot rename `{}` to `{}`: {err}",
                        temp.display(),
                        path.display()
                    ),
                )
                .with_path(path.display().to_string()),
            ));
        }
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        if let Some(parent) = path.parent()
            && let Ok(dir) = fs::File::open(parent)
        {
            let _ = dir.sync_all();
        }
        Ok(())
    }

    /// User aliases from `<config_home>/config.toml` (`[aliases]` map of strings; also accepts
    /// `[aliases.<name>]` with a `path` string).
    pub fn user_aliases(&self) -> Result<BTreeMap<String, String>, CodexError> {
        let path = &self.config_path;
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Ok(BTreeMap::new());
            }
            Err(err) => {
                return Err(CodexError::Coded(
                    ErrorPayload::new(
                        ErrorCode::Validation,
                        format!("cannot stat `{}`: {err}", path.display()),
                    )
                    .with_path(path.display().to_string()),
                ));
            }
        };
        if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
            return Err(CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::UnsafePath,
                    format!("`{}` is not a regular file", path.display()),
                )
                .with_path(path.display().to_string()),
            ));
        }
        let bytes = fs::read(path).map_err(|err| {
            CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::Validation,
                    format!("cannot read `{}`: {err}", path.display()),
                )
                .with_path(path.display().to_string()),
            )
        })?;
        let document = TomlAdapter::new().parse(&bytes).map_err(|err| {
            CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::Parse,
                    format!(
                        "config `{}` does not parse: {}",
                        path.display(),
                        err.to_payload().message
                    ),
                )
                .with_path(path.display().to_string()),
            )
        })?;
        let DataValue::Map(root) = document.value() else {
            return Ok(BTreeMap::new());
        };
        let Some(DataValue::Map(aliases)) = root.get("aliases") else {
            return Ok(BTreeMap::new());
        };
        let mut out = BTreeMap::new();
        for (name, value) in aliases.iter() {
            let target = match value {
                DataValue::Str(text) => text.clone(),
                DataValue::Map(map) => map
                    .get("path")
                    .or_else(|| map.get("target"))
                    .and_then(DataValue::as_str)
                    .map(str::to_string)
                    .ok_or_else(|| {
                        CodexError::Coded(
                            ErrorPayload::new(
                                ErrorCode::Parse,
                                format!(
                                    "config `{}`: `[aliases.{name}]` needs a string `path`",
                                    path.display()
                                ),
                            )
                            .with_path(path.display().to_string()),
                        )
                    })?,
                other => {
                    return Err(CodexError::Coded(
                        ErrorPayload::new(
                            ErrorCode::Parse,
                            format!(
                                "config `{}`: alias `{name}` must be a string or a table (got {other:?})",
                                path.display()
                            ),
                        )
                        .with_path(path.display().to_string()),
                    ));
                }
            };
            out.insert(name.to_string(), target);
        }
        Ok(out)
    }

    /// Current UTC timestamp in RFC 3339 form.
    pub fn now_ts() -> String {
        format_rfc3339_utc(SystemTime::now())
    }
}

fn codex_config_home(host: &Host) -> PathBuf {
    if let Some(value) = host.var("CODEX_CONFIG_HOME")
        && !value.is_empty()
    {
        return PathBuf::from(value);
    }
    if let Some(xdg) = host
        .var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
    {
        return xdg.join("codex");
    }
    host.home.join(".config").join("codex")
}

fn format_rfc3339_utc(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn key_of(segment: &Segment) -> Option<String> {
    match &segment.kind {
        SegmentKind::Key(key) => Some(key.clone()),
        _ => None,
    }
}

fn is_root_domain(name: &str) -> bool {
    KNOWN_DOMAINS.contains(&name) || name == "node" || name == "models"
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::RootDir => out.push("/"),
            Component::Normal(part) => out.push(part),
            Component::Prefix(_) => {}
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from("/")
    } else {
        out
    }
}

fn expand_fs_target(
    raw: &str,
    store: &SessionStore,
    state: &SessionState,
) -> Result<PathBuf, CodexError> {
    if raw == "~" {
        return Ok(store.home().to_path_buf());
    }
    if let Some(rest) = raw.strip_prefix("~/") {
        return Ok(store.home().join(rest));
    }
    if raw.starts_with('~') {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::Validation,
            format!("`{raw}`: `~user` locations are not supported"),
        )));
    }
    let path = PathBuf::from(raw);
    let absolute = if path.is_absolute() {
        path
    } else {
        Path::new(&state.cwd).join(path)
    };
    Ok(normalize_path(&absolute))
}

fn fs_target_location(path: PathBuf, raw: &str) -> Result<String, CodexError> {
    let metadata = fs::metadata(&path).map_err(|_| {
        CodexError::Coded(
            ErrorPayload::new(
                ErrorCode::NotFound,
                format!("location `{raw}`: `{}` does not exist", path.display()),
            )
            .with_path(path.display().to_string()),
        )
    })?;
    if !metadata.is_dir() {
        return Err(CodexError::Coded(
            ErrorPayload::new(
                ErrorCode::Validation,
                format!("location `{raw}`: `{}` is not a directory", path.display()),
            )
            .with_path(path.display().to_string()),
        ));
    }
    Ok(path.display().to_string())
}

fn classify_target(
    raw: &str,
    store: &SessionStore,
    state: &SessionState,
) -> Result<String, CodexError> {
    if raw.starts_with('/') || raw.starts_with('~') || raw.starts_with('.') {
        let path = expand_fs_target(raw, store, state)?;
        return fs_target_location(path, raw);
    }
    let first = raw.split('.').next().unwrap_or(raw);
    if is_root_domain(first) {
        let path = parse_path(raw).map_err(CodexError::Parse)?;
        return Ok(path.to_string());
    }
    let path = expand_fs_target(raw, store, state)?;
    fs_target_location(path, raw)
}

fn set_location(state: &mut SessionState, location: &str) {
    if location.starts_with('/') {
        state.cwd = location.to_string();
    }
    state.loc = location.to_string();
}

/// `codex cd <loc>`: no argument goes to `$HOME`; `-` goes to `ctx.prev`; an fs target sets
/// `cwd` and `loc`; a graph cell path sets `loc` only. Records history with `via = "cd"`.
pub fn cd(
    store: &SessionStore,
    state: &mut SessionState,
    target: Option<&str>,
) -> Result<(), CodexError> {
    let old = state.loc.clone();
    let ts = SessionStore::now_ts();
    match target {
        None => {
            let new = fs_target_location(normalize_path(store.home()), "~")?;
            state.prev = Some(old);
            set_location(state, &new);
            state.push_history(new, VIA_CD, ts);
        }
        Some("-") => {
            let Some(previous) = state.prev.clone() else {
                return Err(CodexError::Coded(ErrorPayload::new(
                    ErrorCode::Validation,
                    "`cd -`: there is no previous location",
                )));
            };
            state.prev = Some(old);
            set_location(state, &previous);
            state.push_history(previous, VIA_CD, ts);
        }
        Some(raw) => {
            let new = classify_target(raw, store, state)?;
            state.prev = Some(old);
            set_location(state, &new);
            state.push_history(new, VIA_CD, ts);
        }
    }
    Ok(())
}

/// `codex pushd <loc>`: pushes the current location and moves. Records history `via = "pushd"`.
pub fn pushd(
    store: &SessionStore,
    state: &mut SessionState,
    target: &str,
) -> Result<(), CodexError> {
    let new = classify_target(target, store, state)?;
    let old = state.loc.clone();
    state.stack.push(old.clone());
    state.prev = Some(old);
    set_location(state, &new);
    state.push_history(new, VIA_PUSHD, SessionStore::now_ts());
    Ok(())
}

/// `codex popd`: pops the top of the stack and moves there; errors when the stack is empty.
/// History records the new location with `via = "cd"` (the fixed vocabulary has no `popd`).
pub fn popd(_store: &SessionStore, state: &mut SessionState) -> Result<(), CodexError> {
    let Some(top) = state.stack.pop() else {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::Validation,
            "`popd`: the location stack is empty",
        )));
    };
    let old = state.loc.clone();
    state.prev = Some(old);
    set_location(state, &top);
    state.push_history(top, VIA_CD, SessionStore::now_ts());
    Ok(())
}

fn validate_alias(alias: &str) -> Result<(), CodexError> {
    if alias.is_empty()
        || alias.contains('/')
        || alias.contains('@')
        || alias.chars().any(char::is_whitespace)
        || alias.split('.').any(str::is_empty)
    {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::Validation,
            format!("`{alias}` is not a valid alias name"),
        )));
    }
    Ok(())
}

/// `codex import <cell path> [as <alias>]`: binds a session alias (default: the last segment),
/// records the import and appends history with `via = "import"`. Returns the alias name.
pub fn import(
    _store: &SessionStore,
    state: &mut SessionState,
    cell: &str,
    alias: Option<&str>,
) -> Result<String, CodexError> {
    let path = parse_path(cell).map_err(CodexError::Parse)?;
    let target = path.to_string();
    let alias = match alias {
        Some(alias) => alias.to_string(),
        None => path.segments.last().and_then(key_of).unwrap_or_default(),
    };
    validate_alias(&alias)?;
    state.aliases.insert(alias.clone(), target.clone());
    state.imports.insert(alias.clone(), target.clone());
    state.push_history(target, VIA_IMPORT, SessionStore::now_ts());
    Ok(alias)
}

#[derive(Debug, Clone)]
struct CombinedAliases {
    entries: BTreeMap<String, (String, &'static str, String)>,
}

impl CombinedAliases {
    fn load(store: &SessionStore, state: &SessionState) -> Result<Self, CodexError> {
        let mut entries = BTreeMap::new();
        for (name, target) in store.user_aliases()? {
            entries.insert(
                name,
                (target, "user", store.config_path().display().to_string()),
            );
        }
        for (name, target) in &state.aliases {
            entries.insert(
                name.clone(),
                (
                    target.clone(),
                    "session",
                    store.session_path().display().to_string(),
                ),
            );
        }
        Ok(Self { entries })
    }

    fn lookup(&self, name: &str) -> Option<&(String, &'static str, String)> {
        self.entries.get(name)
    }
}

#[derive(Debug, Clone)]
struct Snapshot {
    state: SessionState,
    aliases: CombinedAliases,
    store: SessionStore,
}

/// The `ctx` domain resolver. It reads `<state>/session.json` fresh on every resolve so a second
/// CLI process (or an external `codex cd`) is observed without restarting the graph.
#[derive(Debug, Clone)]
pub struct CtxResolver {
    store: SessionStore,
}

impl CtxResolver {
    /// Build the resolver for `host` (state root, home, config path and uid from the seam).
    pub fn from_host(host: &Host) -> Self {
        Self {
            store: SessionStore::for_host(host),
        }
    }

    /// The session store behind the resolver.
    pub fn store(&self) -> &SessionStore {
        &self.store
    }

    fn snapshot(&self) -> Result<Snapshot, CodexError> {
        let state = self.store.load()?;
        let aliases = CombinedAliases::load(&self.store, &state)?;
        Ok(Snapshot {
            state,
            aliases,
            store: self.store.clone(),
        })
    }

    fn root_cell(&self, path: &CellPath, snap: &Snapshot) -> Cell {
        let mut cell = Cell::new(path.clone(), CellKind::Directory, DataValue::Null);
        cell.set_facet(Facet::Value, DataValue::Null);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("Null".to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!(
                "session context ({} locations in history)",
                snap.state.history.len()
            )),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(
            Facet::Source,
            DataValue::Str(snap.store.session_path().display().to_string()),
        );
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_facet(Facet::By, DataValue::Str(snap.store.uid().to_string()));
        cell.set_facet(Facet::Scope, DataValue::Str("session".to_string()));
        cell
    }

    fn location_cell(
        &self,
        path: &CellPath,
        location: Option<&str>,
        state_like: &Snapshot,
        what: &str,
    ) -> Cell {
        let Some(location) = location else {
            let mut cell = Cell::new(path.clone(), CellKind::Directory, DataValue::Null);
            cell.set_facet(Facet::Value, DataValue::Null);
            cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
            cell.set_facet(Facet::Type, DataValue::Str("Null".to_string()));
            cell.set_facet(Facet::Desc, DataValue::Str(format!("no {what} location")));
            cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
            cell.set_facet(Facet::Tier, DataValue::Int(2));
            cell.set_facet(
                Facet::By,
                DataValue::Str(state_like.store.uid().to_string()),
            );
            cell.set_facet(Facet::Scope, DataValue::Str("session".to_string()));
            return cell;
        };
        let value = SessionState::location_value(location);
        let mut cell = Cell::new(path.clone(), CellKind::Directory, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(
            Facet::Type,
            DataValue::Str(SessionState::location_type(location).to_string()),
        );
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!("{what} location ({location})")),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(
            Facet::Source,
            DataValue::Str(state_like.store.session_path().display().to_string()),
        );
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_facet(
            Facet::By,
            DataValue::Str(state_like.store.uid().to_string()),
        );
        cell.set_facet(Facet::Scope, DataValue::Str("session".to_string()));
        cell
    }

    fn history_map(entry: &HistoryEntry) -> DataValue {
        let mut map = Map::with_capacity(3);
        map.insert("path", DataValue::Str(entry.path.clone()));
        map.insert("ts", DataValue::Str(entry.ts.clone()));
        map.insert("via", DataValue::Str(entry.via.clone()));
        DataValue::Map(map)
    }

    fn history_cell(&self, path: &CellPath, snap: &Snapshot) -> Cell {
        let items: Vec<DataValue> = snap.state.history.iter().map(Self::history_map).collect();
        let value = DataValue::List(items);
        let count = snap.state.history.len() as i64;
        let mut cell = Cell::new(path.clone(), CellKind::Directory, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(
            Facet::Type,
            DataValue::Str("List[{path, ts, via}]".to_string()),
        );
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!(
                "recent locations, newest first ({count} of at most {HISTORY_CAP})"
            )),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(
            Facet::Source,
            DataValue::Str(snap.store.session_path().display().to_string()),
        );
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_facet(Facet::By, DataValue::Str(snap.store.uid().to_string()));
        cell.set_facet(Facet::Scope, DataValue::Str("session".to_string()));
        // `@count` carrier: the closed facet set has no `count`; see the module docs.
        cell.set_facet(Facet::Children, DataValue::Int(count));
        cell.set_facet(
            Facet::Recent,
            DataValue::List(
                snap.state
                    .history
                    .iter()
                    .map(|entry| DataValue::Str(entry.path.clone()))
                    .collect(),
            ),
        );
        cell
    }

    fn history_entry_cell(&self, path: &CellPath, entry: &HistoryEntry, snap: &Snapshot) -> Cell {
        let value = Self::history_map(entry);
        let mut cell = Cell::new(path.clone(), CellKind::Directory, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(
            Facet::Type,
            DataValue::Str("Map[path, ts, via]".to_string()),
        );
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!(
                "history entry: {} via {} at {}",
                entry.path, entry.via, entry.ts
            )),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(
            Facet::Source,
            DataValue::Str(snap.store.session_path().display().to_string()),
        );
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_facet(Facet::By, DataValue::Str(snap.store.uid().to_string()));
        cell.set_facet(Facet::Scope, DataValue::Str("session".to_string()));
        cell
    }

    fn history_leaf_cell(
        &self,
        path: &CellPath,
        field: &str,
        entry: &HistoryEntry,
        snap: &Snapshot,
    ) -> Cell {
        let value = match field {
            "path" => DataValue::Str(entry.path.clone()),
            "ts" => DataValue::Str(entry.ts.clone()),
            "via" => DataValue::Str(entry.via.clone()),
            _ => DataValue::Null,
        };
        let mut cell = Cell::new(path.clone(), CellKind::Directory, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("Str".to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!("history entry {field}")),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(
            Facet::Source,
            DataValue::Str(snap.store.session_path().display().to_string()),
        );
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_facet(Facet::By, DataValue::Str(snap.store.uid().to_string()));
        cell.set_facet(Facet::Scope, DataValue::Str("session".to_string()));
        cell
    }

    fn alias_cell(
        &self,
        path: &CellPath,
        name: &str,
        target: &str,
        scope: &str,
        import: bool,
        snap: &Snapshot,
    ) -> Cell {
        let value = DataValue::Str(target.to_string());
        let source = if scope == "user" {
            snap.store.config_path().display().to_string()
        } else {
            snap.store.session_path().display().to_string()
        };
        let mut cell = Cell::new(path.clone(), CellKind::Directory, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("CellPath".to_string()));
        let kind = if import {
            "session import alias"
        } else {
            "alias"
        };
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!("{kind} `{name}` -> `{target}` ({scope})")),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Source, DataValue::Str(source));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_facet(Facet::Scope, DataValue::Str(scope.to_string()));
        cell.set_facet(Facet::By, DataValue::Str(snap.store.uid().to_string()));
        if import {
            cell.set_facet(Facet::Ext, DataValue::Str("import".to_string()));
        }
        cell
    }

    fn container_cell(&self, path: &CellPath, what: &str, snap: &Snapshot) -> Cell {
        let mut cell = Cell::new(path.clone(), CellKind::Directory, DataValue::Null);
        cell.set_facet(Facet::Value, DataValue::Null);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("Null".to_string()));
        cell.set_facet(Facet::Desc, DataValue::Str(format!("session {what}")));
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(
            Facet::Source,
            DataValue::Str(snap.store.session_path().display().to_string()),
        );
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_facet(Facet::By, DataValue::Str(snap.store.uid().to_string()));
        cell.set_facet(Facet::Scope, DataValue::Str("session".to_string()));
        cell
    }

    fn stack_cell(&self, path: &CellPath, snap: &Snapshot) -> Cell {
        let value = DataValue::List(
            snap.state
                .stack
                .iter()
                .map(|location| SessionState::location_value(location))
                .collect(),
        );
        let count = snap.state.stack.len() as i64;
        let mut cell = Cell::new(path.clone(), CellKind::Directory, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(
            Facet::Type,
            DataValue::Str("List[Path|CellPath]".to_string()),
        );
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!(
                "pushed locations, oldest first ({count} on the stack)"
            )),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(
            Facet::Source,
            DataValue::Str(snap.store.session_path().display().to_string()),
        );
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_facet(Facet::By, DataValue::Str(snap.store.uid().to_string()));
        cell.set_facet(Facet::Scope, DataValue::Str("session".to_string()));
        cell
    }

    fn alias_leaf(
        &self,
        path: &CellPath,
        keys: &[String],
        imports_only: bool,
        snap: &Snapshot,
    ) -> Result<Cell, CodexError> {
        if keys.len() < 2 {
            return Ok(self.finish_cell(if imports_only {
                self.container_cell(path, "imports", snap)
            } else {
                self.container_cell(path, "aliases", snap)
            }));
        }
        let name = keys[1..].join(".");
        if imports_only {
            if let Some(target) = snap.state.imports.get(&name) {
                return Ok(
                    self.finish_cell(self.alias_cell(path, &name, target, "session", true, snap))
                );
            }
            let candidates: Vec<&str> = snap.state.imports.keys().map(String::as_str).collect();
            if path.segments.last().is_some_and(|segment| segment.optional) {
                return Ok(optional_null(path, &format!("no import alias `{name}`")));
            }
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: nearby(&name, candidates.into_iter()),
            });
        }
        if let Some((target, scope, _source)) = snap.aliases.lookup(&name) {
            let import = snap.state.imports.contains_key(&name);
            return Ok(self.finish_cell(self.alias_cell(path, &name, target, scope, import, snap)));
        }
        if path.segments.last().is_some_and(|segment| segment.optional) {
            return Ok(optional_null(path, &format!("no alias `{name}`")));
        }
        Err(CodexError::NotFound {
            path: path.to_string(),
            candidates: nearby(&name, snap.aliases.entries.keys().map(String::as_str)),
        })
    }

    fn finish_cell(&self, mut cell: Cell) -> Cell {
        if cell.kind.is_none() {
            return cell;
        }
        let kind = cell.kind.unwrap_or(CellKind::Directory);
        for facet in [
            Facet::Size,
            Facet::Mtime,
            Facet::Hash,
            Facet::Ops,
            Facet::Writable,
            Facet::ManagedBy,
        ] {
            if cell.facet_value(facet).is_none() && !cell.facets.is_null(facet) {
                let reason = if matches!(facet, Facet::Size | Facet::Mtime) {
                    NullReason::not_applicable_to_facet(facet, kind)
                } else {
                    not_computed_in_m0(facet, "ctx")
                };
                cell.set_null_facet(facet, reason);
            }
        }
        cell
    }

    fn root_keys() -> [&'static str; 7] {
        [
            "cwd", "history", "imports", "aliases", "loc", "prev", "stack",
        ]
    }
}

impl Resolver for CtxResolver {
    fn domain(&self) -> &'static str {
        "ctx"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        if path.is_root() {
            let snap = self.snapshot()?;
            return Ok(self.finish_cell(self.root_cell(path, &snap)));
        }
        let snap = self.snapshot()?;
        let segments = path.segments.clone();
        let Some(first_key) = segments.first().and_then(key_of) else {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Self::root_keys().map(str::to_string).to_vec(),
            });
        };
        let cell = match first_key.as_str() {
            "cwd" => {
                if segments.len() > 1 {
                    return Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: Vec::new(),
                    });
                }
                self.location_cell(path, Some(&snap.state.cwd), &snap, "working directory")
            }
            "loc" => {
                if segments.len() > 1 {
                    return Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: Vec::new(),
                    });
                }
                self.location_cell(path, Some(&snap.state.loc), &snap, "current")
            }
            "prev" => {
                if segments.len() > 1 {
                    return Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: Vec::new(),
                    });
                }
                self.location_cell(path, snap.state.prev.as_deref(), &snap, "previous")
            }
            "stack" => {
                if segments.len() > 1 {
                    return Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: Vec::new(),
                    });
                }
                self.stack_cell(path, &snap)
            }
            "aliases" | "imports" => {
                let imports_only = first_key == "imports";
                let keys: Vec<String> = segments
                    .iter()
                    .map(|segment| match &segment.kind {
                        SegmentKind::Key(key) => key.clone(),
                        _ => String::new(),
                    })
                    .collect();
                self.alias_leaf(path, &keys, imports_only, &snap)?
            }
            "history" => {
                if segments.len() == 1 {
                    self.history_cell(path, &snap)
                } else {
                    match &segments[1].kind {
                        SegmentKind::Index(index) => {
                            let entry = usize::try_from(*index)
                                .ok()
                                .and_then(|i| snap.state.history.get(i))
                                .cloned();
                            let Some(entry) = entry else {
                                if path.segments.last().is_some_and(|s| s.optional) {
                                    return Ok(self.finish_cell(optional_null(
                                        path,
                                        "no such history entry",
                                    )));
                                }
                                return Err(CodexError::NotFound {
                                    path: path.to_string(),
                                    candidates: Vec::new(),
                                });
                            };
                            if segments.len() == 2 {
                                self.history_entry_cell(path, &entry, &snap)
                            } else if segments.len() == 3 {
                                let Some(field) = key_of(&segments[2]) else {
                                    return Err(CodexError::NotFound {
                                        path: path.to_string(),
                                        candidates: vec![
                                            "path".to_string(),
                                            "ts".to_string(),
                                            "via".to_string(),
                                        ],
                                    });
                                };
                                if !matches!(field.as_str(), "path" | "ts" | "via") {
                                    return Err(CodexError::NotFound {
                                        path: path.to_string(),
                                        candidates: vec![
                                            "path".to_string(),
                                            "ts".to_string(),
                                            "via".to_string(),
                                        ],
                                    });
                                }
                                self.history_leaf_cell(path, &field, &entry, &snap)
                            } else {
                                return Err(CodexError::NotFound {
                                    path: path.to_string(),
                                    candidates: Vec::new(),
                                });
                            }
                        }
                        _ => {
                            return Err(CodexError::NotFound {
                                path: path.to_string(),
                                candidates: Vec::new(),
                            });
                        }
                    }
                }
            }
            other => {
                if path.segments.last().is_some_and(|segment| segment.optional) {
                    return Ok(optional_null(path, &format!("no ctx child `{other}`")));
                }
                return Err(CodexError::NotFound {
                    path: path.to_string(),
                    candidates: nearby(other, Self::root_keys().into_iter()),
                });
            }
        };
        Ok(self.finish_cell(cell))
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let snap = self.snapshot()?;
        if path.is_root() {
            let mut cells = Vec::new();
            for key in Self::root_keys() {
                let child = child_path(path, key);
                cells.push(self.resolve(&child)?);
            }
            cells.sort_by_key(|cell| cell.path.to_string());
            return Ok(cells);
        }
        let segments = path.segments.clone();
        let Some(first_key) = segments.first().and_then(key_of) else {
            return Ok(Vec::new());
        };
        let mut cells = Vec::new();
        match first_key.as_str() {
            "aliases" => {
                let names: Vec<String> = snap.aliases.entries.keys().cloned().collect();
                for name in names {
                    let child = child_path(path, &name);
                    let mut keys = vec![first_key.clone()];
                    keys.extend(name.split('.').map(str::to_string));
                    cells.push(self.finish_cell(self.alias_leaf(&child, &keys, false, &snap)?));
                }
            }
            "imports" => {
                let names: Vec<String> = snap.state.imports.keys().cloned().collect();
                for name in names {
                    let child = child_path(path, &name);
                    let mut keys = vec![first_key.clone()];
                    keys.extend(name.split('.').map(str::to_string));
                    cells.push(self.finish_cell(self.alias_leaf(&child, &keys, true, &snap)?));
                }
            }
            "history" if segments.len() == 1 => {
                for (index, entry) in snap.state.history.iter().enumerate() {
                    if let Ok(child) = parse_path(&format!("ctx.history[{index}]")) {
                        cells.push(self.finish_cell(self.history_entry_cell(&child, entry, &snap)));
                    }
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
                Facet::Size | Facet::Mtime => {
                    NullReason::not_applicable_to_facet(facet, CellKind::Directory)
                }
                other => not_computed_in_m0(other, "ctx"),
            };
            cell.set_null_facet(facet, reason);
        }
        Ok(cell.facets)
    }
}

/// How a `codex get` argument was resolved (§7.10 order).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolutionMethod {
    /// Already a rooted cell path (resolved directly).
    Direct,
    /// A leading `/`, `~` or `.` fs path (converted to `fs."…"`).
    FsPath,
    /// A session or user alias.
    Alias,
    /// `ctx.loc` (or `ctx.cwd` for an fs location) plus the relative suffix.
    Relative,
    /// A unique prefix of a known cell path (recorded in history with `via = "get"`).
    Prefix,
}

/// The result of resolving a `codex get` argument.
#[derive(Debug, Clone)]
pub struct ResolvedArgument {
    /// The rooted cell path to resolve.
    pub path: CellPath,
    /// Which §7.10 step produced the binding.
    pub method: ResolutionMethod,
}

fn fs_cell_path(path: &Path) -> Result<CellPath, CodexError> {
    let text = path.display().to_string();
    if text.contains('"') || text.contains('\n') {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::Parse,
            format!("path `{text}` cannot be written as a quoted cell path"),
        )));
    }
    Ok(CellPath {
        root: "fs".to_string(),
        segments: vec![Segment {
            kind: SegmentKind::Key(text),
            optional: false,
            call: None,
            span: Span::zero(),
        }],
    })
}

fn leading_fs_argument(
    trimmed: &str,
    store: Option<&SessionStore>,
    state: Option<&SessionState>,
) -> Result<Option<CellPath>, CodexError> {
    if !(trimmed.starts_with('/') || trimmed.starts_with('~') || trimmed.starts_with('.')) {
        return Ok(None);
    }
    let home = store
        .map(SessionStore::home)
        .unwrap_or_else(|| Path::new("/"));
    let cwd = state
        .map(|state| state.cwd.clone())
        .unwrap_or_else(|| home.display().to_string());
    let path = if trimmed == "~" {
        home.to_path_buf()
    } else if let Some(rest) = trimmed.strip_prefix("~/") {
        home.join(rest)
    } else if trimmed.starts_with('~') {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::Validation,
            format!("`{trimmed}`: `~user` locations are not supported"),
        )));
    } else {
        let path = PathBuf::from(trimmed);
        if path.is_absolute() {
            path
        } else {
            Path::new(&cwd).join(path)
        }
    };
    Ok(Some(fs_cell_path(&normalize_path(&path))?))
}

fn combined_aliases_for_resolution(
    store: &SessionStore,
    state: &SessionState,
) -> Result<BTreeMap<String, String>, CodexError> {
    let mut aliases = store.user_aliases()?;
    for (name, target) in &state.aliases {
        aliases.insert(name.clone(), target.clone());
    }
    Ok(aliases)
}

fn resolve_alias(input: &str, aliases: &BTreeMap<String, String>) -> Option<CellPath> {
    let mut best: Option<(&str, &str)> = None;
    for (name, target) in aliases {
        let matches = input == name
            || input
                .strip_prefix(name.as_str())
                .is_some_and(|rest| rest.starts_with('.'));
        if matches
            && best
                .map(|(best_name, _)| name.len() > best_name.len())
                .unwrap_or(true)
        {
            best = Some((name.as_str(), target.as_str()));
        }
    }
    let (name, target) = best?;
    let suffix = &input[name.len()..];
    let combined = format!("{target}{suffix}");
    parse_path(&combined).ok()
}

fn ambiguous(input: &str, candidates: &[CellPath]) -> CodexError {
    let names: Vec<String> = candidates.iter().take(5).map(ToString::to_string).collect();
    CodexError::Coded(
        ErrorPayload::new(
            ErrorCode::Ambiguous,
            format!("`{input}` matches {} known cell paths", candidates.len()),
        )
        .with_hint(format!("candidates: {}", names.join(", ")))
        .with_candidates(names),
    )
}

fn prefix_candidates(graph: &Graph, input: &str) -> Vec<CellPath> {
    let mut matches: Vec<CellPath> = Vec::new();
    if let Some((parent, _)) = input.rsplit_once('.') {
        let mut candidate_parent = parent.to_string();
        loop {
            if let Ok(path) = parse_path(&candidate_parent)
                && graph.resolve(&path).is_ok()
            {
                if let Ok(children) = graph.children(&path) {
                    for child in children {
                        let text = child.path.to_string();
                        if text.starts_with(input) {
                            matches.push(child.path);
                        }
                    }
                }
                break;
            }
            let Some((head, _)) = candidate_parent.rsplit_once('.') else {
                break;
            };
            candidate_parent = head.to_string();
            if candidate_parent.is_empty() {
                break;
            }
        }
    } else {
        for domain in KNOWN_DOMAINS.iter().copied().chain(["node", "models"]) {
            if domain.starts_with(input)
                && let Ok(path) = parse_path(domain)
            {
                matches.push(path);
            }
        }
    }
    matches.sort_by_key(|path| path.to_string());
    matches.dedup();
    matches
}

/// Resolve a `codex get` argument through the §7.10 order: alias → `ctx.loc`-relative → unique
/// prefix of a known cell path; several prefix matches yield `E_AMBIGUOUS` with the candidates
/// in the hint. Direct rooted paths pass through unchanged. History is never consulted for a
/// binding; only a unique-prefix binding appends a `via = "get"` history entry.
pub fn resolve_get_argument(graph: &Graph, input: &str) -> Result<ResolvedArgument, CodexError> {
    let trimmed = input.trim();
    let store = graph.ctx_store();
    let session = match store {
        Some(store) => Some(store.load()?),
        None => None,
    };

    if let Some(fs_path) = leading_fs_argument(trimmed, store, session.as_ref())? {
        return Ok(ResolvedArgument {
            path: fs_path,
            method: ResolutionMethod::FsPath,
        });
    }

    let direct_path = parse_path(trimmed)?;
    let mut direct_error: Option<CodexError> = None;
    if is_root_domain(&direct_path.root) {
        match graph.resolve(&direct_path) {
            Ok(_) => {
                return Ok(ResolvedArgument {
                    path: direct_path.clone(),
                    method: ResolutionMethod::Direct,
                });
            }
            Err(error) => direct_error = Some(error),
        }
    }

    if let (Some(store), Some(state)) = (store, session.as_ref()) {
        let aliases = combined_aliases_for_resolution(store, state)?;
        if let Some(path) = resolve_alias(trimmed, &aliases) {
            return Ok(ResolvedArgument {
                path,
                method: ResolutionMethod::Alias,
            });
        }
        if state.loc.starts_with('/') {
            let candidate = normalize_path(&Path::new(&state.cwd).join(trimmed));
            if candidate.exists() {
                return Ok(ResolvedArgument {
                    path: fs_cell_path(&candidate)?,
                    method: ResolutionMethod::Relative,
                });
            }
        } else if !state.loc.is_empty() {
            let combined = format!("{}.{}", state.loc.trim_end_matches('.'), trimmed);
            if let Ok(path) = parse_path(&combined)
                && graph.resolve(&path).is_ok()
            {
                return Ok(ResolvedArgument {
                    path,
                    method: ResolutionMethod::Relative,
                });
            }
        }
    }

    let matches = prefix_candidates(graph, trimmed);
    if matches.len() == 1 {
        let path = matches[0].clone();
        if let (Some(store), Some(state)) = (store, session) {
            let mut updated = state.clone();
            updated.push_history(path.to_string(), VIA_GET, SessionStore::now_ts());
            store.save(&updated)?;
        }
        return Ok(ResolvedArgument {
            path,
            method: ResolutionMethod::Prefix,
        });
    }
    if matches.len() > 1 {
        return Err(ambiguous(trimmed, &matches));
    }

    if is_root_domain(&direct_path.root) {
        return Ok(ResolvedArgument {
            path: direct_path,
            method: ResolutionMethod::Direct,
        });
    }
    if let Some(error) = direct_error {
        return Err(error);
    }
    Ok(ResolvedArgument {
        path: direct_path,
        method: ResolutionMethod::Direct,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_is_newest_first_and_bounded() {
        let mut state = SessionState::default_for(Path::new("/tmp/home"));
        for index in 0..(HISTORY_CAP + 5) {
            state.push_history(format!("/tmp/{index}"), VIA_CD, "2026-01-01T00:00:00Z");
        }
        assert_eq!(state.history.len(), HISTORY_CAP);
        assert_eq!(state.history[0].path, format!("/tmp/{}", HISTORY_CAP + 4));
        assert_eq!(state.history[1].path, format!("/tmp/{}", HISTORY_CAP + 3));
        assert!(state.history.iter().all(|entry| entry.via == VIA_CD));
    }

    #[test]
    fn location_values_are_typed_by_notation() {
        assert_eq!(
            SessionState::location_value("/tmp"),
            DataValue::Path(PathBuf::from("/tmp"))
        );
        assert_eq!(
            SessionState::location_value("sys.devices"),
            DataValue::Str("sys.devices".to_string())
        );
        assert_eq!(SessionState::location_type("/tmp"), "Path");
        assert_eq!(SessionState::location_type("sys.devices"), "CellPath");
    }

    #[test]
    fn rfc3339_formats_epoch_zero() {
        assert_eq!(format_rfc3339_utc(UNIX_EPOCH), "1970-01-01T00:00:00Z");
    }

    #[test]
    fn path_normalisation_folds_dot_and_dotdot() {
        assert_eq!(
            normalize_path(Path::new("/a/b/../c/./d")),
            PathBuf::from("/a/c/d")
        );
    }
}
