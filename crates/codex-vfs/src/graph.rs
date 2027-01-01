//! The `graph` source — the control filesystem (2-R100 §13.2; ORD-192 / T196).
//!
//! The machine graph (`codex_graph::Graph::host()`) as a directory tree: a container cell is a
//! directory, and every cell (container or leaf) carries four facet files — `<name>@value`,
//! `<name>@type`, `<name>@kind`, `<name>@desc`. `<name>@value` is the value as JSON (a string is
//! quoted, a list or map is its JSON form — the same §7.2 literal `codex set` reads).
//!
//! **The write path is the gate.** The source is read-only unless it was opened with `--rw`; in
//! rw mode a write to a `<name>@value` file buffers and, on `flush`, runs `codex set <cell> =
//! <value>` through `codex_write` (`plan_write` — §24.8 refusals, W1–W7 — then `commit_plan` —
//! the lock, the snapshot, the epoch, the history line whose agent carries the mount's audit
//! tag). Nothing writes a file directly, nothing skips the gate or the audit. Every other facet
//! and every cell that is not a `codex set` address is `EROFS`; a value that does not parse is
//! `EINVAL`; a gate refusal (`E_GRANT_DENIED`, `E_NOT_WRITABLE`, `E_MANAGED`, …) is `EACCES`.
//!
//! Names are the cell segments with `%`, `/` and `@` percent-encoded (`%25`, `%2F`, `%40`), so a
//! config file segment (`/Users/…/config.fish`) is one directory name and the trailing `@facet`
//! is unambiguous. Lookups walk the graph's own `children()` listings, so list indices and
//! quoted keys come back the way the graph spells them.

use std::collections::BTreeMap;
use std::sync::Mutex;

use codex_graph::Graph;
use codex_proto::{Cell, CellPath, DataValue, Facet, FacetEntry, Segment, SegmentKind, Span};

use crate::caps::Capabilities;
use crate::gate::{SetOptions, set_cell};
use crate::spec::MountSpec;
use crate::{Attr, DirEntry, Kind, StatFs, VfsError, Volume, normalise};

/// The facet files every cell carries, in the order `readdir` lists them.
pub const FACETS: [&str; 4] = ["value", "type", "kind", "desc"];

/// The options a `graph` volume is opened with.
#[derive(Debug, Clone)]
pub struct GraphOptions {
    /// The domain the volume is rooted at (`None` = the whole graph: the root lists the domains).
    pub domain: Option<String>,
    /// Read-only (the default: `--rw` opens the gate-written path).
    pub read_only: bool,
    /// The state directory the gate commits into (`<state>/history`, `<state>/snapshots`).
    pub state_dir: std::path::PathBuf,
    /// The audit tag recorded in every commit's history line.
    pub audit_tag: String,
}

impl Default for GraphOptions {
    fn default() -> Self {
        Self {
            domain: None,
            read_only: true,
            state_dir: std::path::PathBuf::new(),
            audit_tag: "mount:graph".to_string(),
        }
    }
}

/// The `graph` source: the control filesystem.
pub struct GraphSource {
    graph: Mutex<Graph>,
    domain: Option<String>,
    read_only: bool,
    state_dir: std::path::PathBuf,
    audit_tag: String,
    buffers: Mutex<BTreeMap<String, Vec<u8>>>,
    env: Option<crate::addr::AddressEnv>,
    /// The answer store root the `answers/` view reads (T210).
    answers_root: Option<std::path::PathBuf>,
}

impl std::fmt::Debug for GraphSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GraphSource")
            .field("domain", &self.domain)
            .field("read_only", &self.read_only)
            .field("audit_tag", &self.audit_tag)
            .finish()
    }
}

/// Percent-encode a cell segment into a directory name.
pub fn encode_segment(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '/' => out.push_str("%2F"),
            '@' => out.push_str("%40"),
            other => out.push(other),
        }
    }
    out
}

/// Decode a directory name back to the cell segment.
pub fn decode_segment(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            let hex: String = chars.clone().take(2).collect();
            let decoded = match hex.as_str() {
                "25" => Some('%'),
                "2F" | "2f" => Some('/'),
                "40" => Some('@'),
                _ => None,
            };
            if let Some(value) = decoded {
                out.push(value);
                for _ in 0..2 {
                    chars.next();
                }
                continue;
            }
        }
        out.push(ch);
    }
    out
}

/// The name a child cell has under its parent (its last segment: a key or an index).
fn child_name(child: &Cell) -> Option<String> {
    let segment = child.path.segments.last()?;
    match &segment.kind {
        SegmentKind::Key(name) => Some(name.clone()),
        SegmentKind::Index(index) => Some(index.to_string()),
        _ => None,
    }
}

fn is_container(value: &DataValue) -> bool {
    matches!(
        value,
        DataValue::Map(_) | DataValue::List(_) | DataValue::Table(_)
    )
}

impl GraphSource {
    /// Open the graph source over the host graph with `options`.
    pub fn open(options: GraphOptions) -> Result<Self, String> {
        if let Some(domain) = &options.domain {
            let graph = Graph::host();
            if graph.mount_of(domain).is_none() {
                return Err(format!(
                    "no graph domain `{domain}` (domains: {})",
                    graph.domains().collect::<Vec<_>>().join(", ")
                ));
            }
            drop(graph);
        }
        Ok(Self::with_graph(Graph::host(), options))
    }

    /// Open the graph source over an injected graph (hermetic tests).
    pub fn with_graph(mut graph: Graph, options: GraphOptions) -> Self {
        // the srv registry (ORD-204 / T208): `srv/<name>` is the IDL + status file, `srv` the
        // entry listing; the resolver is mounted so the domain also resolves as cells
        graph.mount(Box::new(codex_netnode::srv::SrvResolver::new()));
        Self {
            graph: Mutex::new(graph),
            domain: options.domain,
            read_only: options.read_only,
            state_dir: options.state_dir,
            audit_tag: options.audit_tag,
            buffers: Mutex::new(BTreeMap::new()),
            env: None,
            answers_root: None,
        }
    }

    /// The answer store root the `answers/` view reads (T210; the default root when not set).
    pub fn with_answers_root(mut self, root: std::path::PathBuf) -> Self {
        self.answers_root = Some(root);
        self
    }

    /// The address environment the gate's `codex set` resolves against (the process `HOME` /
    /// `XDG_CONFIG_HOME` when not set here).
    pub fn with_env(mut self, env: crate::addr::AddressEnv) -> Self {
        self.env = Some(env);
        self
    }

    /// The source's name (`graph`, or `graph:<domain>`).
    pub fn name(&self) -> String {
        match &self.domain {
            Some(domain) => format!("graph:{domain}"),
            None => "graph".to_string(),
        }
    }

    /// Whether the volume refuses writes.
    pub fn read_only(&self) -> bool {
        self.read_only
    }

    fn buffers(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Vec<u8>>> {
        self.buffers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Split a volume path into its cell names and the trailing facet (`@facet`), decoding the
    /// names (`Errs` on `..`).
    fn split(&self, path: &str) -> Result<(Vec<String>, Option<String>), VfsError> {
        let key = normalise(path)?;
        if key.is_empty() {
            return Ok((Vec::new(), None));
        }
        let mut names: Vec<String> = key.split('/').map(decode_segment).collect();
        let mut facet: Option<String> = None;
        if let Some(last) = names.last_mut()
            && let Some((name, suffix)) = last.rsplit_once('@')
        {
            facet = Some(suffix.to_string());
            *last = name.to_string();
        }
        Ok((names, facet))
    }

    /// Walk the listings from the volume root to `names`; `Ok(None)` when a name is not a child
    /// of its parent.
    fn walk(&self, names: &[String]) -> Result<Option<CellPath>, VfsError> {
        let graph = self
            .graph
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut current = match &self.domain {
            Some(domain) => CellPath::root(domain.clone()),
            None => CellPath::root(names.first().cloned().unwrap_or_default()),
        };
        let start = if self.domain.is_some() { 0 } else { 1 };
        if self.domain.is_none() {
            if names.is_empty() {
                return Ok(None);
            }
            if graph.mount_of(&current.root).is_none() {
                return Ok(None);
            }
        }
        for name in &names[start..] {
            let children = graph.children(&current).unwrap_or_default();
            if let Some(child) = children
                .iter()
                .find(|child| child_name(child).as_deref() == Some(name.as_str()))
            {
                current = child.path.clone();
                continue;
            }
            // a level the graph does not enumerate (e.g. `shell.fish.*` resolves on demand but
            // lists nothing): address the name as a key segment directly
            let mut segments = current.segments.clone();
            segments.push(Segment {
                kind: SegmentKind::Key(name.clone()),
                optional: false,
                call: None,
                span: Span::zero(),
            });
            let candidate = CellPath {
                root: current.root.clone(),
                segments,
            };
            match graph.resolve(&candidate) {
                Ok(_) => current = candidate,
                Err(_) => return Ok(None),
            }
        }
        Ok(Some(current))
    }

    /// The cell path the volume names address (a `codex set` address when the names are a set
    /// path): the domain as the root, every name a key segment.
    fn cell_path_for(&self, names: &[String]) -> CellPath {
        match &self.domain {
            Some(domain) => CellPath {
                root: domain.clone(),
                segments: names
                    .iter()
                    .map(|name| Segment {
                        kind: SegmentKind::Key(name.clone()),
                        optional: false,
                        call: None,
                        span: Span::zero(),
                    })
                    .collect(),
            },
            None => CellPath {
                root: names.first().cloned().unwrap_or_default(),
                segments: names
                    .iter()
                    .skip(1)
                    .map(|name| Segment {
                        kind: SegmentKind::Key(name.clone()),
                        optional: false,
                        call: None,
                        span: Span::zero(),
                    })
                    .collect(),
            },
        }
    }

    /// Whether `names` is the `config` domain's file segment (a directory the graph does not
    /// enumerate: `config."<file>"` is not a cell, its children are).
    fn file_segment_dir(&self, names: &[String]) -> bool {
        self.domain.as_deref() == Some("config") && names.len() == 1
    }

    /// `srv` at the volume root (the registry directory; ORD-204).
    fn srv_root(&self, names: &[String]) -> bool {
        self.domain.is_none() && names.len() == 1 && names[0] == "srv"
    }

    /// `srv/<name>`: the IDL + status file of one registry entry (ORD-204).
    fn srv_entry(&self, names: &[String]) -> Option<&'static codex_netnode::srv::SrvEntry> {
        if self.domain.is_some() || names.len() != 2 || names[0] != "srv" {
            return None;
        }
        codex_netnode::srv::find(&names[1])
    }

    /// The bytes of the `srv/<name>` file: the status header and the IDL document.
    fn srv_bytes(entry: &codex_netnode::srv::SrvEntry) -> Vec<u8> {
        codex_netnode::srv::describe_text(entry).into_bytes()
    }

    /// `answers` at the volume root (the answer store view; T210 / ORD-206).
    fn answers_root(&self, names: &[String]) -> bool {
        self.domain.is_none() && names.len() == 1 && names[0] == "answers"
    }

    /// `answers/<file>`: one stored answer, addressed by the file name of its key (T210). The
    /// view is read-only: `answers get|pin|unpin|prune|share` are the mutating verbs.
    fn answers_entry(&self, names: &[String]) -> Option<codex_netnode::answers::AnswerEntry> {
        if self.domain.is_some() || names.len() != 2 || names[0] != "answers" {
            return None;
        }
        self.answers_store().find(&names[1])
    }

    /// The answer store the `answers/` view reads (the configured root, else the default).
    fn answers_store(&self) -> codex_netnode::answers::AnswerStore {
        let root = self
            .answers_root
            .clone()
            .unwrap_or_else(codex_netnode::answers::answers_root);
        codex_netnode::answers::AnswerStore::open(root)
    }

    /// The bytes of an `answers/<file>` file: the stored entry as JSON.
    fn answers_bytes(entry: &codex_netnode::answers::AnswerEntry) -> Vec<u8> {
        let mut text = serde_json::to_string_pretty(entry).unwrap_or_default();
        text.push('\n');
        text.into_bytes()
    }

    /// Render one facet file of a cell.
    fn facet_bytes(cell: &Cell, facet: &str) -> Result<Vec<u8>, VfsError> {
        let text = match facet {
            "value" => serde_json::to_string(&cell.value.to_json()).unwrap_or_default(),
            "type" => cell.type_label(),
            "kind" => cell
                .kind
                .map(|kind| kind.as_str().to_string())
                .unwrap_or_else(|| "null".to_string()),
            "desc" => match cell.facets.get(Facet::Desc) {
                Some(FacetEntry::Value(value)) => match value {
                    DataValue::Str(text) => text.clone(),
                    other => serde_json::to_string(&other.to_json()).unwrap_or_default(),
                },
                Some(FacetEntry::Null(reason)) => format!("null ({})", reason.why),
                None => "null".to_string(),
            },
            _ => return Err(VfsError::NotFound),
        };
        Ok(format!("{text}\n").into_bytes())
    }

    fn cell_at(&self, names: &[String]) -> Result<Option<Cell>, VfsError> {
        if names.is_empty() {
            return Ok(None);
        }
        let graph = self
            .graph
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if self.domain.is_none() && names.len() == 1 {
            // a bare domain name: the domain root cell
            if graph.mount_of(&names[0]).is_none() {
                return Ok(None);
            }
            return Ok(Some(
                graph
                    .resolve(&CellPath::root(names[0].clone()))
                    .map_err(map_graph_error)?,
            ));
        }
        // the names as the graph spells the cell (a `codex set` address when it is one)
        let direct = self.cell_path_for(names);
        if let Ok(cell) = graph.resolve(&direct) {
            return Ok(Some(cell));
        }
        drop(graph);
        let Some(path) = self.walk(names)? else {
            return Ok(None);
        };
        let graph = self
            .graph
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match graph.resolve(&path) {
            Ok(cell) => Ok(Some(cell)),
            Err(_) => Ok(None),
        }
    }
}

fn map_graph_error(error: codex_proto::CodexError) -> VfsError {
    match error.code() {
        codex_proto::ErrorCode::NotFound => VfsError::NotFound,
        codex_proto::ErrorCode::Unsupported => VfsError::Unsupported(error.to_string()),
        _ => VfsError::Io(error.to_string()),
    }
}

impl Volume for GraphSource {
    fn getattr(&self, path: &str) -> Result<Attr, VfsError> {
        let (names, facet) = self.split(path)?;
        let size = self
            .buffers()
            .get(&normalise(path)?)
            .map(|bytes| bytes.len() as u64);
        match facet {
            Some(facet) => {
                if !FACETS.contains(&facet.as_str()) {
                    return Err(VfsError::NotFound);
                }
                let Some(cell) = self.cell_at(&names)? else {
                    return Err(VfsError::NotFound);
                };
                let bytes = Self::facet_bytes(&cell, &facet)?;
                let size = size.unwrap_or(bytes.len() as u64);
                Ok(Attr::file(size, 0))
            }
            None => {
                if names.is_empty() {
                    return Ok(Attr::dir(0));
                }
                if self.srv_root(&names) {
                    return Ok(Attr::dir(0));
                }
                if self.answers_root(&names) {
                    return Ok(Attr::dir(0));
                }
                if let Some(entry) = self.srv_entry(&names) {
                    return Ok(Attr::file(Self::srv_bytes(entry).len() as u64, 0));
                }
                if let Some(entry) = self.answers_entry(&names) {
                    return Ok(Attr::file(Self::answers_bytes(&entry).len() as u64, 0));
                }
                match self.cell_at(&names)? {
                    Some(cell) if is_container(&cell.value) => Ok(Attr::dir(0)),
                    // the `config` domain's file segment is a directory the graph does not
                    // enumerate (`config."<file>"` is not a cell; `config."<file>".<path>` is):
                    // one name under the `config` root is that file directory
                    _ if self.file_segment_dir(&names) => Ok(Attr::dir(0)),
                    _ => Err(VfsError::NotFound),
                }
            }
        }
    }

    fn readdir(&self, path: &str) -> Result<Vec<DirEntry>, VfsError> {
        let (names, facet) = self.split(path)?;
        if facet.is_some() {
            return Err(VfsError::NotDir);
        }
        if self.srv_root(&names) {
            let mut entries: Vec<DirEntry> = codex_netnode::srv::entries()
                .iter()
                .map(|entry| DirEntry {
                    name: entry.name.to_string(),
                    kind: Kind::File,
                })
                .collect();
            entries.sort_by(|a, b| a.name.cmp(&b.name));
            return Ok(entries);
        }
        if self.srv_entry(&names).is_some() {
            return Err(VfsError::NotDir);
        }
        if self.answers_root(&names) {
            let mut entries: Vec<DirEntry> = self
                .answers_store()
                .list()
                .iter()
                .map(|entry| DirEntry {
                    name: codex_netnode::answers::file_name_of(&entry.key),
                    kind: Kind::File,
                })
                .collect();
            entries.sort_by(|a, b| a.name.cmp(&b.name));
            return Ok(entries);
        }
        if self.answers_entry(&names).is_some() {
            return Err(VfsError::NotDir);
        }
        if names.is_empty() && self.domain.is_none() {
            let graph = self
                .graph
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut entries: Vec<DirEntry> = graph
                .domains()
                .map(|domain| DirEntry {
                    name: encode_segment(domain),
                    kind: Kind::Dir,
                })
                .collect();
            entries.sort_by(|a, b| a.name.cmp(&b.name));
            return Ok(entries);
        }
        let cell_path = if names.len() == 1 && self.domain.is_none() {
            CellPath::root(names[0].clone())
        } else {
            match self.walk(&names)? {
                Some(path) => path,
                None => return Ok(Vec::new()),
            }
        };
        let children = {
            let graph = self
                .graph
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            match graph.children(&cell_path) {
                Ok(children) => children,
                Err(error) if error.code() == codex_proto::ErrorCode::NotFound => Vec::new(),
                Err(error) => return Err(map_graph_error(error)),
            }
        };
        let mut entries: Vec<DirEntry> = Vec::new();
        for child in &children {
            let Some(name) = child_name(child) else {
                continue;
            };
            let encoded = encode_segment(&name);
            for facet in FACETS {
                entries.push(DirEntry {
                    name: format!("{encoded}@{facet}"),
                    kind: Kind::File,
                });
            }
            if is_container(&child.value) {
                entries.push(DirEntry {
                    name: encoded,
                    kind: Kind::Dir,
                });
            }
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    fn read(&self, path: &str, offset: u64, size: u32) -> Result<Vec<u8>, VfsError> {
        let key = normalise(path)?;
        let (names, facet) = self.split(path)?;
        if let Some(buffer) = self.buffers().get(&key) {
            let start = offset.min(buffer.len() as u64) as usize;
            let end = (start + size as usize).min(buffer.len());
            return Ok(buffer[start..end].to_vec());
        }
        if facet.is_none()
            && let Some(entry) = self.srv_entry(&names)
        {
            let bytes = Self::srv_bytes(entry);
            let start = offset.min(bytes.len() as u64) as usize;
            let end = (start + size as usize).min(bytes.len());
            return Ok(bytes[start..end].to_vec());
        }
        if facet.is_none()
            && let Some(entry) = self.answers_entry(&names)
        {
            let bytes = Self::answers_bytes(&entry);
            let start = offset.min(bytes.len() as u64) as usize;
            let end = (start + size as usize).min(bytes.len());
            return Ok(bytes[start..end].to_vec());
        }
        let Some(facet) = facet else {
            if names.is_empty() {
                return Err(VfsError::IsDir);
            }
            return match self.cell_at(&names)? {
                Some(cell) if is_container(&cell.value) => Err(VfsError::IsDir),
                _ if self.file_segment_dir(&names) => Err(VfsError::IsDir),
                _ => Err(VfsError::NotFound),
            };
        };
        if !FACETS.contains(&facet.as_str()) {
            return Err(VfsError::NotFound);
        }
        let Some(cell) = self.cell_at(&names)? else {
            return Err(VfsError::NotFound);
        };
        let bytes = Self::facet_bytes(&cell, &facet)?;
        let start = offset.min(bytes.len() as u64) as usize;
        let end = (start + size as usize).min(bytes.len());
        Ok(bytes[start..end].to_vec())
    }

    fn write(&self, path: &str, offset: u64, data: &[u8]) -> Result<u32, VfsError> {
        let key = normalise(path)?;
        let (names, facet) = self.split(path)?;
        if self.read_only || matches!(names.first().map(String::as_str), Some("srv" | "answers")) {
            return Err(VfsError::ReadOnly);
        }
        if facet.as_deref() != Some("value") {
            return Err(VfsError::ReadOnly);
        }
        if names.is_empty() {
            return Err(VfsError::NotFound);
        }
        let mut buffers = self.buffers();
        let buffer = buffers.entry(key).or_default();
        let end = offset as usize + data.len();
        if buffer.len() < end {
            buffer.resize(end, 0);
        }
        buffer[offset as usize..end].copy_from_slice(data);
        Ok(data.len() as u32)
    }

    fn flush(&self, path: &str) -> Result<(), VfsError> {
        let key = normalise(path)?;
        if self.read_only {
            return Err(VfsError::ReadOnly);
        }
        let (names, facet) = self.split(path)?;
        if facet.as_deref() != Some("value") {
            return Err(VfsError::ReadOnly);
        }
        let Some(buffer) = self.buffers().get(&key).cloned() else {
            return Ok(());
        };
        let literal = String::from_utf8(buffer)
            .map_err(|_| VfsError::Invalid("the value is not UTF-8".to_string()))?;
        // the cell path *is* the `codex set` address (`config."<file>".<path>`), whatever the
        // graph's listings can enumerate: the gate resolves it and refuses what it cannot write
        let address = self.cell_path_for(&names).to_string();
        let options = SetOptions {
            state_dir: self.state_dir.clone(),
            agent: format!("codex-mountd[{}]", self.audit_tag),
        };
        let literal = literal.trim_end();
        match &self.env {
            Some(env) => {
                crate::gate::set_cell_with_env(&address, literal, &options, env)?;
            }
            None => {
                set_cell(&address, literal, &options)?;
            }
        }
        self.buffers().remove(&key);
        Ok(())
    }

    fn create(&self, path: &str, _mode: u32) -> Result<(), VfsError> {
        let key = normalise(path)?;
        let (names, facet) = self.split(path)?;
        if self.read_only || matches!(names.first().map(String::as_str), Some("srv" | "answers")) {
            return Err(VfsError::ReadOnly);
        }
        if facet.as_deref() != Some("value") {
            return Err(VfsError::ReadOnly);
        }
        if names.is_empty() {
            return Err(VfsError::NotFound);
        }
        if self.cell_at(&names)?.is_some() {
            return Err(VfsError::Exists);
        }
        self.buffers().insert(key, Vec::new());
        Ok(())
    }

    fn unlink(&self, _path: &str) -> Result<(), VfsError> {
        Err(mutation_error(self.read_only, "unlink"))
    }

    fn mkdir(&self, _path: &str, _mode: u32) -> Result<(), VfsError> {
        Err(mutation_error(self.read_only, "mkdir"))
    }

    fn rmdir(&self, _path: &str) -> Result<(), VfsError> {
        Err(mutation_error(self.read_only, "rmdir"))
    }

    fn rename(&self, _from: &str, _to: &str) -> Result<(), VfsError> {
        Err(mutation_error(self.read_only, "rename"))
    }

    fn truncate(&self, path: &str, size: u64) -> Result<(), VfsError> {
        let key = normalise(path)?;
        let (names, facet) = self.split(path)?;
        if self.read_only
            || facet.as_deref() != Some("value")
            || matches!(names.first().map(String::as_str), Some("srv" | "answers"))
        {
            return Err(VfsError::ReadOnly);
        }
        let mut buffers = self.buffers();
        let buffer = buffers.entry(key).or_default();
        buffer.resize(size as usize, 0);
        Ok(())
    }

    fn statfs(&self) -> Result<StatFs, VfsError> {
        let files = match &self.domain {
            Some(_) => 1,
            None => {
                let graph = self
                    .graph
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                graph.domains().count() as u64
            }
        };
        Ok(StatFs {
            files,
            used_bytes: 0,
            block_size: 4096,
            total_bytes: 1u64 << 30,
        })
    }

    fn read_only(&self) -> bool {
        self.read_only
    }

    fn capabilities(&self) -> Option<Capabilities> {
        Some(Capabilities::source())
    }
}

fn mutation_error(read_only: bool, op: &str) -> VfsError {
    if read_only {
        VfsError::ReadOnly
    } else {
        VfsError::Unsupported(format!(
            "the graph source does not carry `{op}`: a value cell is written through the gate, not removed"
        ))
    }
}

/// The graph source's [`MountSpec`] (a `graph` mount; read-only unless `--rw`).
pub fn spec_for(
    domain: Option<&str>,
    read_only: bool,
    mountpoint: Option<&str>,
    audit_tag: &str,
) -> MountSpec {
    let mut spec = MountSpec::new("graph", "graph");
    if !read_only {
        spec = spec.writable();
    }
    spec.prefix = domain.unwrap_or("").to_string();
    spec.mountpoint = mountpoint.map(str::to_string);
    spec.audit_tag = audit_tag.to_string();
    spec
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VfsError;

    #[test]
    fn segments_encode_and_decode_round_trip() {
        assert_eq!(
            encode_segment("/Users/x/config.fish"),
            "%2FUsers%2Fx%2Fconfig.fish"
        );
        assert_eq!(
            decode_segment("%2FUsers%2Fx%2Fconfig.fish"),
            "/Users/x/config.fish"
        );
        assert_eq!(decode_segment(&encode_segment("a@b%c/d")), "a@b%c/d");
        assert_eq!(encode_segment("PATH"), "PATH");
    }

    #[test]
    fn a_graph_source_reads_env_and_is_read_only_by_default() {
        let source = GraphSource::open(GraphOptions {
            domain: Some("env".to_string()),
            ..GraphOptions::default()
        })
        .expect("open the env domain");
        assert!(source.read_only());
        let entries = source.readdir("/").expect("readdir");
        let path_value = entries
            .iter()
            .find(|entry| entry.name == "PATH@value")
            .expect("PATH@value is listed");
        assert_eq!(path_value.kind, Kind::File);
        let bytes = source.read("/PATH@value", 0, 1 << 22).expect("read");
        let text = String::from_utf8_lossy(&bytes);
        let parsed: serde_json::Value =
            serde_json::from_str(&text).expect("the value file is JSON");
        assert!(parsed.is_array() || parsed.is_string(), "{text}");
        let kind = source.read("/PATH@kind", 0, 64).expect("kind");
        assert_eq!(String::from_utf8_lossy(&kind).trim(), "env");
        let ty = source.read("/PATH@type", 0, 64).expect("type");
        assert!(!String::from_utf8_lossy(&ty).trim().is_empty());
        assert!(matches!(
            source.write("/PATH@value", 0, b"\"x\""),
            Err(VfsError::ReadOnly)
        ));
        assert!(matches!(
            source.create("/PATH@value", 0o644),
            Err(VfsError::ReadOnly)
        ));
        assert!(matches!(
            source.readdir("/PATH@value"),
            Err(VfsError::NotDir)
        ));
        assert!(matches!(
            source.getattr("/nope@value"),
            Err(VfsError::NotFound)
        ));
        // PATH's value is a list (the path layers): a container — its own facet files exist and
        // its children do not (the list is opaque to the listing)
        assert!(matches!(source.getattr("/PATH"), Ok(attr) if attr.kind == Kind::Dir));
        assert!(matches!(
            source.readdir("/PATH@value"),
            Err(VfsError::NotDir)
        ));
        assert_eq!(source.capabilities(), Some(Capabilities::source()));
        // the whole-graph view lists the domains
        let whole = GraphSource::open(GraphOptions::default()).expect("open the graph");
        let domains: Vec<String> = whole
            .readdir("/")
            .expect("domains")
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        assert!(domains.contains(&"env".to_string()), "{domains:?}");
        assert!(domains.contains(&"sys".to_string()));
        assert!(whole.readdir("/env").is_ok());
        assert!(
            GraphSource::open(GraphOptions {
                domain: Some("nope".to_string()),
                ..GraphOptions::default()
            })
            .is_err()
        );
    }
    #[test]
    fn the_answers_view_lists_the_stored_answers_read_only() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = codex_netnode::answers::AnswerStore::open(dir.path());
        let answered = codex_netnode::answers::infer_with(
            &store,
            "local",
            "coding",
            "the view question",
            8,
            None,
            None,
            None,
            codex_netnode::answers::Reuse::Class,
        );
        let source = GraphSource::with_graph(Graph::host(), GraphOptions::default())
            .with_answers_root(dir.path().to_path_buf());
        let file = codex_netnode::answers::file_name_of(&answered.key);
        let listed: Vec<String> = source
            .readdir("/answers")
            .expect("readdir answers")
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        assert!(listed.contains(&file), "{listed:?}");
        let bytes = source
            .read(&format!("/answers/{file}"), 0, 1 << 22)
            .expect("read the answer");
        let parsed: serde_json::Value =
            serde_json::from_slice(&bytes).expect("the answer file is JSON");
        assert_eq!(parsed["key"], answered.key.as_str());
        assert_eq!(parsed["kind"], "model.infer");
        assert_eq!(parsed["provenance"]["node"], "local");
        assert!(matches!(
            source.write(&format!("/answers/{file}"), 0, b"x"),
            Err(VfsError::ReadOnly)
        ));
        assert!(matches!(
            source.readdir(&format!("/answers/{file}")),
            Err(VfsError::NotDir)
        ));
        assert!(matches!(
            source.read("/answers/no-such-key", 0, 64),
            Err(VfsError::NotFound)
        ));
    }
}
