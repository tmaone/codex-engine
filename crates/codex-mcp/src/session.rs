//! Graph/session state for the MCP bridge: the host graph plus the config resolver, the index
//! metadata layout, path aliases, cache hints and directory staleness signatures.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use codex_graph::{FsResolver, Graph};
use codex_index::{IndexLayout, hash_bytes};
use codex_proto::{
    Cell, CellPath, CodexError, DataValue, Facet, Segment, SegmentKind, Span, parse_path,
};
use codex_write::StateDir;
use serde_json::{Value, json};

use crate::agents::config_root_from_env;
use crate::config::ConfigResolver;
use crate::fn_resolver::FnResolver;

/// The MCP session: a host graph with `fs`, `env`, `bin` and the config resolver mounted, plus
/// the codex cache/index layout and the uptime clock.
#[derive(Debug)]
pub struct Session {
    graph: Graph,
    home: PathBuf,
    fish_dir: PathBuf,
    config_root: PathBuf,
    state_root: PathBuf,
    explicit_state: bool,
    layout: Option<IndexLayout>,
    explicit_layout: bool,
    started: Instant,
}

/// The per-directory signature recorded in a children cursor (§17.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DirectorySignature {
    pub(crate) dev: u64,
    pub(crate) ino: u64,
    pub(crate) mtime_ns: i64,
    pub(crate) listing_hash: String,
}

impl Session {
    /// Open a session from the process environment (`HOME`, `CODEX_CACHE_DIR`, XDG paths).
    pub fn from_env() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        let fish_dir = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .map(|base| base.join("fish"))
            .unwrap_or_else(|| home.join(".config").join("fish"));
        let layout = IndexLayout::from_env().or_else(|| {
            Some(IndexLayout::at_cache_root(
                home.join(".cache").join("codex"),
            ))
        });
        let config_root =
            config_root_from_env().unwrap_or_else(|| home.join(".config").join("codex"));
        let state_root = StateDir::resolve(None, None, Some(&home))
            .unwrap_or_else(|| home.join(".local").join("state").join("codex"));
        Self::build(
            home,
            fish_dir,
            layout,
            true,
            false,
            config_root,
            state_root,
            false,
        )
    }

    /// Open an isolated session rooted at `home` (used by in-process tests and embedders).
    pub fn for_home(home: impl Into<PathBuf>, cache_root: Option<PathBuf>) -> Self {
        let home = home.into();
        let fish_dir = home.join(".config").join("fish");
        let cache_root = cache_root.unwrap_or_else(|| home.join(".cache").join("codex"));
        let layout = Some(IndexLayout::at_cache_root(cache_root));
        let config_root = home.join(".config").join("codex");
        let state_root = StateDir::resolve(None, None, Some(&home))
            .unwrap_or_else(|| home.join(".local").join("state").join("codex"));
        Self::build(
            home,
            fish_dir,
            layout,
            true,
            true,
            config_root,
            state_root,
            true,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        home: PathBuf,
        fish_dir: PathBuf,
        layout: Option<IndexLayout>,
        host: bool,
        explicit_layout: bool,
        config_root: PathBuf,
        state_root: PathBuf,
        explicit_state: bool,
    ) -> Self {
        let mut graph = if host { Graph::host() } else { Graph::new() };
        if host {
            graph.mount(Box::new(FsResolver::new(&home)));
        }
        graph.mount(Box::new(ConfigResolver::from_roots([&fish_dir])));
        graph.mount(Box::new(FnResolver::new(&config_root)));
        Self {
            graph,
            home,
            fish_dir,
            config_root,
            state_root,
            explicit_state,
            layout,
            explicit_layout,
            started: Instant::now(),
        }
    }

    /// The codex config root (`CODEX_CONFIG_HOME` / `$XDG_CONFIG_HOME/codex` / `~/.config/codex`).
    pub fn config_root(&self) -> &Path {
        &self.config_root
    }

    /// The state root resolved for this session (env override, else platform default under home).
    pub fn state_root(&self) -> PathBuf {
        if self.explicit_state {
            return self.state_root.clone();
        }
        StateDir::resolve(
            std::env::var_os("CODEX_STATE_DIR")
                .as_deref()
                .and_then(|value| value.to_str()),
            std::env::var_os("XDG_STATE_HOME")
                .as_deref()
                .and_then(|value| value.to_str()),
            Some(&self.home),
        )
        .unwrap_or_else(|| self.state_root.clone())
    }

    /// The mounted graph.
    pub(crate) fn graph(&self) -> &Graph {
        &self.graph
    }

    /// The home directory used for `~`, cache scope and the fish config root.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Translate a `shell.fish.*` view into the canonical `config."<file>".*` path, or parse a
    /// normal cell path.
    pub(crate) fn resolve_input_path(&self, text: &str) -> Result<CellPath, CodexError> {
        let path = parse_path(text)?;
        if path.root != "shell" {
            return Ok(path);
        }
        let keys: Vec<String> = path
            .segments
            .iter()
            .filter_map(|segment| match &segment.kind {
                SegmentKind::Key(key) => Some(key.clone()),
                _ => None,
            })
            .collect();
        let mut canonical: Vec<String> = Vec::new();
        match keys.first().map(String::as_str) {
            Some("fish") => match keys.get(1).map(String::as_str) {
                Some("config") => {
                    canonical.push(
                        self.fish_dir
                            .join("config.fish")
                            .to_string_lossy()
                            .into_owned(),
                    );
                    let mut rest = keys[2..].to_vec();
                    if rest.first().is_some_and(|key| key == "paths") {
                        rest[0] = "PATH".to_string();
                    }
                    canonical.extend(rest);
                }
                Some("confd") if keys.len() >= 3 => {
                    canonical.push(
                        self.fish_dir
                            .join("conf.d")
                            .join(format!("{}.fish", keys[2]))
                            .to_string_lossy()
                            .into_owned(),
                    );
                    canonical.extend(keys[3..].to_vec());
                }
                Some("functions") if keys.len() >= 3 => {
                    canonical.push(
                        self.fish_dir
                            .join("functions")
                            .join(format!("{}.fish", keys[2]))
                            .to_string_lossy()
                            .into_owned(),
                    );
                    canonical.push("functions".to_string());
                    canonical.push(keys[2].clone());
                    canonical.extend(keys[3..].to_vec());
                }
                _ => {
                    return Err(CodexError::NotFound {
                        path: text.to_string(),
                        candidates: Vec::new(),
                    });
                }
            },
            _ => {
                return Err(CodexError::NotFound {
                    path: text.to_string(),
                    candidates: Vec::new(),
                });
            }
        }
        Ok(path_from_keys("config", &canonical))
    }

    /// Whether a path is inside the session home (cacheScope `private`).
    pub(crate) fn cache_scope_for_cell(&self, cell: &Cell) -> &'static str {
        match cell.path.root.as_str() {
            "fs" => match &cell.value {
                DataValue::Path(target) if target.starts_with(&self.home) => "private",
                DataValue::Path(_) => "public",
                _ => "private",
            },
            _ => "private",
        }
    }

    /// `ttlMs` for a path root (§17.5): `env.*` 0, config 1000, listings 5000.
    pub(crate) fn ttl_ms_for_root(root: &str) -> u64 {
        match root {
            "env" => 0,
            "config" | "shell" => 1000,
            _ => 5000,
        }
    }

    /// `ttlMs` for a listing: always 5000.
    pub(crate) const LISTING_TTL_MS: u64 = 5000;

    /// `ttlMs` for status: 5000.
    pub(crate) const STATUS_TTL_MS: u64 = 5000;

    /// Build the §17.4 stale-cursor signature for a directory listing. The hash includes the
    /// directory's entries and their per-entry lstat facts, so both add/remove and content-size
    /// or mtime changes invalidate a cursor.
    pub(crate) fn directory_signature(&self, cell: &Cell, children: &[Cell]) -> DirectorySignature {
        let mut dev = 0;
        let mut ino = 0;
        let mut mtime_ns = 0;
        if let DataValue::Path(target) = &cell.value
            && let Ok(metadata) = fs::symlink_metadata(target)
        {
            let (meta_dev, meta_ino, meta_mtime) = metadata_sig(&metadata);
            dev = meta_dev;
            ino = meta_ino;
            mtime_ns = meta_mtime;
        }
        let mut material = String::new();
        for child in children {
            material.push_str(&child.path.to_string());
            material.push('|');
            material.push_str(child.kind.map(|kind| kind.as_str()).unwrap_or("none"));
            material.push('|');
            if let Some(Value::Number(number)) =
                child.facets.value(Facet::Size).map(DataValue::to_json)
            {
                material.push_str(&number.to_string());
            }
            material.push('|');
            if let Some(Value::Number(number)) =
                child.facets.value(Facet::Mtime).map(DataValue::to_json)
            {
                material.push_str(&number.to_string());
            }
            material.push('|');
            if let DataValue::Path(target) = &child.value
                && let Ok(metadata) = fs::symlink_metadata(target)
            {
                let (child_dev, child_ino, child_mtime) = metadata_sig(&metadata);
                material.push_str(&format!(
                    "{child_dev}:{child_ino}:{child_mtime}:{}",
                    metadata.len()
                ));
            }
            material.push('\n');
        }
        DirectorySignature {
            dev,
            ino,
            mtime_ns,
            listing_hash: hash_bytes(material.as_bytes()),
        }
    }

    /// Resolve the index layout per call: an explicit `for_home` cache root wins; otherwise
    /// `CODEX_CACHE_DIR` / `XDG_CACHE_HOME` / `HOME` via `IndexLayout::from_env`, falling back
    /// to the session layout and then the session home.
    pub(crate) fn current_layout(&self) -> IndexLayout {
        if self.explicit_layout
            && let Some(layout) = self.layout.clone()
        {
            return layout;
        }
        IndexLayout::from_env()
            .or_else(|| self.layout.clone())
            .unwrap_or_else(|| IndexLayout::at_cache_root(self.home.join(".cache").join("codex")))
    }

    /// The `status` tool result object.
    pub(crate) fn status_object(&self) -> Value {
        let layout = self.current_layout();
        let (present, schema_version, built_at, lag_s) = match layout.read_meta() {
            Ok(meta) => {
                let lag = parse_rfc3339_utc(&meta.built_at).map(|built| {
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|duration| i64::try_from(duration.as_secs()).unwrap_or(i64::MAX))
                        .unwrap_or(0);
                    (now - built).max(0)
                });
                (
                    true,
                    Value::from(meta.schema_version),
                    Value::String(meta.built_at),
                    lag.map(Value::from).unwrap_or(Value::Null),
                )
            }
            Err(_) => (false, Value::Null, Value::Null, Value::Null),
        };
        json!({
            "epoch": self.graph.epoch().get(),
            "uptime_s": self.started.elapsed().as_secs(),
            "index": {
                "present": present,
                "schema_version": schema_version,
                "built_at": built_at,
                "lag_s": lag_s,
            },
            "semantic": Value::Null,
            "model": Value::Null,
            "queue_depth": 0,
            "ttlMs": Self::STATUS_TTL_MS,
            "cacheScope": "private",
        })
    }
}

fn path_from_keys(root: &str, keys: &[String]) -> CellPath {
    CellPath {
        root: root.to_string(),
        segments: keys
            .iter()
            .map(|key| Segment {
                kind: SegmentKind::Key(key.clone()),
                optional: false,
                call: None,
                span: Span::zero(),
            })
            .collect(),
    }
}

#[cfg(unix)]
fn metadata_sig(metadata: &fs::Metadata) -> (u64, u64, i64) {
    use std::os::unix::fs::MetadataExt;
    let seconds = metadata.mtime();
    let nanos = metadata.mtime_nsec();
    (
        metadata.dev(),
        metadata.ino(),
        seconds.saturating_mul(1_000_000_000).saturating_add(nanos),
    )
}

#[cfg(not(unix))]
fn metadata_sig(_metadata: &fs::Metadata) -> (u64, u64, i64) {
    (0, 0, 0)
}

fn parse_rfc3339_utc(text: &str) -> Option<i64> {
    let body = text.strip_suffix('Z')?;
    let (date, time) = body.split_once('T')?;
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: i64 = date_parts.next()?.parse().ok()?;
    let day: i64 = date_parts.next()?.parse().ok()?;
    let mut time_parts = time.split(':');
    let hour: i64 = time_parts.next()?.parse().ok()?;
    let minute: i64 = time_parts.next()?.parse().ok()?;
    let second: i64 = time_parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_epoch_matches_known_dates() {
        assert_eq!(parse_rfc3339_utc("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_rfc3339_utc("2026-12-30T09:21:33Z"),
            Some(1_798_622_493)
        );
    }

    #[test]
    fn unsupported_shell_alias_is_not_found() {
        let home = std::env::temp_dir().join("codex-mcp-session-test");
        let session = Session::for_home(home, None);
        assert!(session.resolve_input_path("shell.fish.nope").is_err());
    }
}
