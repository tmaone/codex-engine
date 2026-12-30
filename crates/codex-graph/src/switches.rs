//! `@switches` — the derived, typed switch table for the top-30 binaries (§8.6, §27.3, R33;
//! M2.5-DoR D4/D5/D6; ORD-136).
//!
//! The table is derived from the **captured** help/man corpus only (`data/programs/macos-27.3-arm64-2026-12-23/raw/help/<name>/*`
//! and `os/man/man*/<name>.*`): no network, no LLM, no live `--help` invocation. Parsing is a
//! deterministic heuristic over option-like lines and mdoc `.It Fl …` entries, followed by the
//! recorded `value_type` table:
//!
//! | Metavar / description | `value_type` |
//! |---|---|
//! | `PATH`, `FILE`, `FILE…`, `DIR`, `DIRECTORY` | `Path` |
//! | `GLOB`, `PATTERN`, `PATTERNS` | `Glob` |
//! | `REGEX`, `RE` | `Regex` |
//! | `NUM`, `N`, `-N`, `COUNT`, `SIZE`, `K`, `M`, `BYTES` | `Int` |
//! | `a|b|c` (all alternatives look like literals) | `Enum { values }` |
//! | `BOOL` or no metavar | `Bool` |
//! | anything else | `Any` (never guessed) |
//!
//! Multiple forms of one option merge (`-g, --glob=<GLOB>`), `[no-]` forms become one record
//! with `negatable = true`. The result is cached under the codex cache root (blue-green
//! `switches.json`, `schema_version = 1`, atomic temp+rename, file 0600, dir 0700). When the
//! corpus directory is absent (CI without `data/`) derivation skips with the recorded reason;
//! the shipped `rg` seed (an authored recipe per §8.6, parsed through the same help parser)
//! remains available because the macOS snapshot carries no `rg` capture.
//!
//! The recorded top-30 constant names common binaries present on this host and in the macOS
//! snapshot; `rg` is the one seeded entry (29 snapshot binaries + `rg` = 30 effective here).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Facet, Map,
};
use serde::{Deserialize, Serialize};

use crate::host::Host;

/// Cache schema version for `<cache>/switches.json`.
pub const SWITCH_SCHEMA_VERSION: u32 = 1;
/// The recorded top-30 constant (29 macOS snapshot binaries + the `rg` authored seed).
pub const TOP_30: [&str; 30] = [
    "ls", "cat", "grep", "find", "sort", "sed", "awk", "tar", "ssh", "curl", "jq", "zsh", "bash",
    "chmod", "chown", "cp", "mv", "rm", "mkdir", "rmdir", "head", "tail", "wc", "cut", "diff",
    "ps", "kill", "env", "printf", "rg",
];
/// The macOS snapshot directory, relative to the repository root.
pub const MACOS_SNAPSHOT: &str = "data/programs/macos-27.3-arm64-2026-12-23";
/// Environment variables that override the corpus root (tests/fixtures; first non-empty wins).
pub const CORPUS_ENV_NAMES: [&str; 3] = [
    "CODEX_PROGRAMS_CORPUS",
    "CODEX_CORPUS_DIR",
    "CODEX_SWITCHES_CORPUS",
];
/// Environment variable that overrides the cache root (`CODEX_CACHE_DIR`; same as the index).
pub const CACHE_ENV_NAME: &str = "CODEX_CACHE_DIR";
/// The authored `rg` seed help text (§8.6 names `rg` as a shipped recipe; the macOS snapshot has
/// no `rg` capture). Parsed through the same help parser as captured corpus text.
pub const RG_SEED_HELP: &str = include_str!("../seeds/rg.help.txt");

/// The typed value of a switch (`value_type`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SwitchValueType {
    /// A boolean flag (a bare flag form).
    Bool,
    /// An integer.
    Int,
    /// A filesystem path.
    Path,
    /// A glob pattern.
    Glob,
    /// A regular expression.
    Regex,
    /// One of a closed set of literal alternatives.
    Enum {
        /// The allowed literal values.
        values: Vec<String>,
    },
    /// The honest fallback: the metavar/description did not identify a type.
    Any,
}

impl SwitchValueType {
    /// The type name used in `@type`/error wording (`Glob`, `Enum{a|b}`, …).
    pub fn label(&self) -> String {
        match self {
            SwitchValueType::Bool => "Bool".to_string(),
            SwitchValueType::Int => "Int".to_string(),
            SwitchValueType::Path => "Path".to_string(),
            SwitchValueType::Glob => "Glob".to_string(),
            SwitchValueType::Regex => "Regex".to_string(),
            SwitchValueType::Enum { values } => format!("Enum{{{}}}", values.join("|")),
            SwitchValueType::Any => "Any".to_string(),
        }
    }
}

/// One derived switch record (`bin.<name>.switches.<long>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchRecord {
    /// The long form, e.g. `--glob` (short-only records carry `-x`).
    pub long: String,
    /// The short form, e.g. `-g`, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    /// Whether the switch consumes a value.
    pub takes_value: bool,
    /// The inferred value type.
    pub value_type: SwitchValueType,
    /// The metavar as captured (`GLOB`, `num`, `WHEN`, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metavar: Option<String>,
    /// The one-line help text captured with the switch.
    pub help: String,
    /// Whether a `--[no-]name` form was recorded.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub negatable: bool,
}

impl SwitchRecord {
    /// The key used for `bin.<name>.switches.<key>` (long without leading dashes).
    pub fn key(&self) -> String {
        normalize_switch_name(&self.long)
    }

    /// The JSON map delivered by a cell/facet (`{long, short?, takes_value, value_type,
    /// metavar?, help}` plus `negatable` when true).
    pub fn to_data_value(&self) -> DataValue {
        let mut map = Map::new();
        map.insert("long", DataValue::Str(self.long.clone()));
        if let Some(short) = &self.short {
            map.insert("short", DataValue::Str(short.clone()));
        }
        map.insert("takes_value", DataValue::Bool(self.takes_value));
        map.insert(
            "value_type",
            serde_json::to_value(&self.value_type)
                .ok()
                .and_then(|value| serde_json::from_value::<DataValue>(value).ok())
                .unwrap_or(DataValue::Str(self.value_type.label())),
        );
        if let Some(metavar) = &self.metavar {
            map.insert("metavar", DataValue::Str(metavar.clone()));
        }
        map.insert("help", DataValue::Str(self.help.clone()));
        if self.negatable {
            map.insert("negatable", DataValue::Bool(true));
        }
        DataValue::Map(map)
    }
}

/// The derived table for one binary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BinSwitchTable {
    /// The binary name.
    pub bin: String,
    /// `parsed` (help/man corpus) or `recipe` (the shipped `rg` seed).
    pub origin: String,
    /// A short confidence label (`heuristic` or `authored`).
    pub confidence: String,
    /// The first line of the captured help (R33 `@help`).
    pub help: String,
    /// The switches, sorted by normalized key.
    pub switches: Vec<SwitchRecord>,
}

impl BinSwitchTable {
    /// Look up a switch by long/short name (leading dashes and `_` normalized).
    pub fn lookup(&self, name: &str) -> Option<&SwitchRecord> {
        let wanted = normalize_switch_name(name);
        self.switches.iter().find(|record| {
            record.key() == wanted
                || record
                    .short
                    .as_deref()
                    .is_some_and(|short| normalize_switch_name(short) == wanted)
        })
    }

    /// The `@switches` facet value: a list of records.
    pub fn switches_value(&self) -> DataValue {
        DataValue::List(
            self.switches
                .iter()
                .map(SwitchRecord::to_data_value)
                .collect(),
        )
    }

    /// The `bin.<name>.switches` container value: a map keyed by normalized switch name.
    pub fn container_value(&self) -> DataValue {
        let mut map = Map::new();
        for record in &self.switches {
            map.insert(record.key(), record.to_data_value());
        }
        DataValue::Map(map)
    }
}

/// The derived index: top list, effective set, skips and per-binary tables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchesIndex {
    /// Cache schema version.
    pub schema_version: u32,
    /// The corpus root used.
    pub corpus_root: String,
    /// Whether the corpus directory was present.
    pub corpus_present: bool,
    /// Why corpus derivation was skipped, when it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The recorded top list (possibly limited by a derive verb call).
    pub top: Vec<String>,
    /// Names that produced a table (present on host and derived/seeded).
    pub effective: Vec<String>,
    /// Names in the list that were skipped and why.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub missing: BTreeMap<String, String>,
    /// The derived tables.
    pub bins: BTreeMap<String, BinSwitchTable>,
}

impl SwitchesIndex {
    /// Look up one binary's table.
    pub fn table(&self, bin: &str) -> Option<&BinSwitchTable> {
        self.bins.get(bin)
    }
}

/// The switches cache/derivation store.
#[derive(Debug, Clone)]
pub struct SwitchStore {
    cache_root: Option<PathBuf>,
    corpus_root: PathBuf,
    top: Vec<String>,
    /// `Some` for a host store: only binaries present on this host's PATH are effective.
    host_bins: Option<BTreeSet<String>>,
}

impl SwitchStore {
    /// The store for an injected host snapshot (the graph and hermetic tests).
    pub fn for_host(host: &Host) -> Self {
        let cache_root = cache_root_for_host(host);
        let corpus_root = corpus_root_for_host(host);
        let path_var = host.var("PATH").unwrap_or_default();
        let host_bins = Some(host_bins(path_var, &TOP_30));
        Self {
            cache_root,
            corpus_root,
            top: TOP_30.iter().map(|name| (*name).to_string()).collect(),
            host_bins,
        }
    }

    /// The store for the current process environment (`codex switches …`, `codex run`).
    pub fn discover() -> Self {
        Self::for_host(&Host::process())
    }

    /// A test/fixture store over explicit roots and names; no host-PATH filter is applied.
    pub fn with_roots(cache_root: Option<PathBuf>, corpus_root: PathBuf, top: Vec<String>) -> Self {
        Self {
            cache_root,
            corpus_root,
            top,
            host_bins: None,
        }
    }

    /// The cache root, when resolvable.
    pub fn cache_root(&self) -> Option<&Path> {
        self.cache_root.as_deref()
    }

    /// The corpus root.
    pub fn corpus_root(&self) -> &Path {
        &self.corpus_root
    }

    /// The top list.
    pub fn top(&self) -> &[String] {
        &self.top
    }

    /// `<cache>/switches.json`, when a cache root is known.
    pub fn cache_path(&self) -> Option<PathBuf> {
        self.cache_root
            .as_ref()
            .map(|root| root.join("switches.json"))
    }

    /// Look up one binary's table (loads the cache or derives on demand).
    pub fn table(&self, bin: &str) -> Option<BinSwitchTable> {
        if !self.top.iter().any(|name| name == bin) && bin != "rg" {
            return None;
        }
        let index = self.load_or_derive().ok()?;
        index.table(bin).cloned()
    }

    /// Load a current cache, else derive, write the cache and return the index.
    pub fn load_or_derive(&self) -> Result<SwitchesIndex, CodexError> {
        if let Some(cache) = self.cache_path()
            && let Ok(text) = fs::read_to_string(&cache)
            && let Ok(index) = serde_json::from_str::<SwitchesIndex>(&text)
            && index.schema_version == SWITCH_SCHEMA_VERSION
            && index.top == self.top
            && index.corpus_root == self.corpus_root.display().to_string()
        {
            return Ok(index);
        }
        let index = self.derive(None)?;
        if self.cache_path().is_some() {
            self.save_cache(&index)?;
        }
        Ok(index)
    }

    /// Derive from the corpus (and the `rg` seed). `limit` truncates the top list.
    pub fn derive(&self, limit: Option<usize>) -> Result<SwitchesIndex, CodexError> {
        let names: Vec<String> = match limit {
            Some(limit) => self.top.iter().take(limit).cloned().collect(),
            None => self.top.clone(),
        };
        let corpus_present = corpus_present(&self.corpus_root);
        let reason = if corpus_present {
            None
        } else {
            Some(format!(
                "corpus not found at {}: derivation skipped",
                self.corpus_root.display()
            ))
        };
        let mut effective = Vec::new();
        let mut missing = BTreeMap::new();
        let mut bins = BTreeMap::new();
        for name in &names {
            if let Some(host_bins) = &self.host_bins
                && !host_bins.contains(name)
            {
                missing.insert(name.clone(), "not on this host".to_string());
                continue;
            }
            if corpus_present && let Some(table) = derive_from_corpus(&self.corpus_root, name) {
                if table.switches.is_empty() {
                    missing.insert(name.clone(), "no switches parsed from corpus".to_string());
                    continue;
                }
                effective.push(name.clone());
                bins.insert(name.clone(), table);
                continue;
            }
            if name == "rg" {
                let table = derive_from_seed_rg();
                if !table.switches.is_empty() {
                    effective.push(name.clone());
                    bins.insert(name.clone(), table);
                    continue;
                }
            }
            missing.insert(
                name.clone(),
                if corpus_present {
                    "not in corpus and no seed".to_string()
                } else {
                    "corpus absent and no seed".to_string()
                },
            );
        }
        Ok(SwitchesIndex {
            schema_version: SWITCH_SCHEMA_VERSION,
            corpus_root: self.corpus_root.display().to_string(),
            corpus_present,
            reason,
            top: names,
            effective,
            missing,
            bins,
        })
    }

    /// Derive, write the cache, and return the index (the `switches derive` verb).
    pub fn derive_and_cache(&self, limit: Option<usize>) -> Result<SwitchesIndex, CodexError> {
        let index = self.derive(limit)?;
        self.save_cache(&index)?;
        Ok(index)
    }

    /// Write `<cache>/switches.json` atomically (0700 dir, 0600 file).
    pub fn save_cache(&self, index: &SwitchesIndex) -> Result<(), CodexError> {
        let Some(root) = &self.cache_root else {
            return Ok(());
        };
        fs::create_dir_all(root).map_err(|err| cache_error("create cache dir", root, &err))?;
        let _ = fs::set_permissions(root, fs::Permissions::from_mode(0o700));
        let path = root.join("switches.json");
        let mut text = serde_json::to_string_pretty(index).map_err(|err| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("cannot encode switches cache: {err}"),
            ))
        })?;
        text.push('\n');
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let temp = root.join(format!(".switches.{}.{nanos}.tmp", std::process::id()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|err| cache_error("create cache temp file", &temp, &err))?;
        let write_result = (|| -> std::io::Result<()> {
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            Ok(())
        })();
        drop(file);
        if let Err(err) = write_result {
            let _ = fs::remove_file(&temp);
            return Err(cache_error("write cache temp file", &temp, &err));
        }
        if let Err(err) = fs::rename(&temp, &path) {
            let _ = fs::remove_file(&temp);
            return Err(cache_error("rename cache file", &path, &err));
        }
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        Ok(())
    }
}

fn cache_error(action: &str, path: &Path, err: &std::io::Error) -> CodexError {
    CodexError::Coded(
        ErrorPayload::new(
            ErrorCode::Validation,
            format!("cannot {action} `{}`: {err}", path.display()),
        )
        .with_path(path.display().to_string()),
    )
}

fn cache_root_for_host(host: &Host) -> Option<PathBuf> {
    if let Some(value) = host.var(CACHE_ENV_NAME)
        && !value.is_empty()
    {
        return Some(PathBuf::from(value));
    }
    if let Some(xdg) = host
        .var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
    {
        return Some(xdg.join("codex"));
    }
    if host.home.as_os_str().is_empty() {
        None
    } else {
        Some(host.home.join(".cache/codex"))
    }
}

fn corpus_root_for_host(host: &Host) -> PathBuf {
    for name in CORPUS_ENV_NAMES {
        if let Some(value) = host.var(name)
            && !value.is_empty()
        {
            return PathBuf::from(value);
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(MACOS_SNAPSHOT)
}

fn corpus_present(root: &Path) -> bool {
    root.join("programs.jsonl").is_file()
        || root.join("raw/help").is_dir()
        || root.join("os/man").is_dir()
}

fn host_bins(path_var: &str, names: &[&str]) -> BTreeSet<String> {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(path_var)
        .filter(|entry| !entry.as_os_str().is_empty())
        .collect();
    for extra in ["/opt/homebrew/bin", "/usr/local/bin"] {
        let extra = PathBuf::from(extra);
        if !dirs.iter().any(|dir| dir == &extra) {
            dirs.push(extra);
        }
    }
    let mut found = BTreeSet::new();
    for name in names {
        for dir in &dirs {
            let candidate = dir.join(name);
            if let Ok(metadata) = fs::metadata(&candidate)
                && metadata.is_file()
                && is_executable(&metadata)
            {
                found.insert((*name).to_string());
                break;
            }
        }
    }
    found
}

fn is_executable(metadata: &fs::Metadata) -> bool {
    metadata.permissions().mode() & 0o111 != 0
}

/// Normalize a switch name: strip leading dashes and fold `_` to `-`.
pub fn normalize_switch_name(name: &str) -> String {
    name.trim().trim_start_matches('-').replace('_', "-")
}

fn derive_from_seed_rg() -> BinSwitchTable {
    let lines = RG_SEED_HELP.lines().collect::<Vec<_>>();
    let help = lines
        .iter()
        .map(|line| line.trim())
        .find(|line| !line.is_empty())
        .unwrap_or("rg")
        .to_string();
    let mut records = BTreeMap::new();
    parse_help_into(RG_SEED_HELP, &mut records);
    BinSwitchTable {
        bin: "rg".to_string(),
        origin: "recipe".to_string(),
        confidence: "authored".to_string(),
        help,
        switches: records.into_values().collect(),
    }
}

struct CorpusRead {
    help_first_line: String,
    help_text: Option<String>,
    man_text: Option<String>,
}

fn derive_from_corpus(corpus_root: &Path, name: &str) -> Option<BinSwitchTable> {
    let read = read_corpus_text(corpus_root, name);
    let mut records = BTreeMap::new();
    if let Some(help) = &read.help_text {
        parse_help_into(help, &mut records);
    }
    if let Some(man) = &read.man_text {
        parse_man_into(man, &mut records);
    }
    if records.is_empty() {
        return None;
    }
    Some(BinSwitchTable {
        bin: name.to_string(),
        origin: "parsed".to_string(),
        confidence: "heuristic".to_string(),
        help: read.help_first_line,
        switches: records.into_values().collect(),
    })
}

fn read_corpus_text(corpus_root: &Path, name: &str) -> CorpusRead {
    let mut best_text: Option<String> = None;
    let mut best_count = 0usize;
    let mut best_first = String::new();
    let help_dir = corpus_root.join("raw/help").join(name);
    if help_dir.is_dir() {
        let mut files: Vec<PathBuf> = fs::read_dir(&help_dir)
            .map(|iter| {
                iter.flatten()
                    .map(|entry| entry.path())
                    .filter(|path| {
                        path.extension()
                            .and_then(|ext| ext.to_str())
                            .is_some_and(|ext| ext == "out" || ext == "err")
                    })
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        for path in files {
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            if text.len() > 2 * 1024 * 1024 {
                continue;
            }
            let first_line = text
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or_default();
            if best_first.is_empty() && !first_line.is_empty() {
                best_first = first_line.chars().take(500).collect();
            }
            let mut records = BTreeMap::new();
            parse_help_into(&text, &mut records);
            let count = records.len();
            if count > best_count {
                best_count = count;
                if !first_line.is_empty() {
                    best_first = first_line.chars().take(500).collect();
                }
                best_text = Some(text);
            }
        }
    }
    let mut man_text: Option<String> = None;
    let man_root = corpus_root.join("os/man");
    if man_root.is_dir() {
        let mut sections: Vec<PathBuf> = fs::read_dir(&man_root)
            .map(|iter| {
                iter.flatten()
                    .map(|entry| entry.path())
                    .filter(|path| path.is_dir())
                    .collect()
            })
            .unwrap_or_default();
        sections.sort();
        for section in sections {
            let Ok(entries) = fs::read_dir(&section) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let file_name = entry.file_name();
                let Some(file_name) = file_name.to_str() else {
                    continue;
                };
                if file_name.starts_with(&format!("{name}.")) {
                    if let Ok(text) = fs::read_to_string(&path)
                        && text.len() <= 2 * 1024 * 1024
                    {
                        man_text = Some(text);
                    }
                    break;
                }
            }
            if man_text.is_some() {
                break;
            }
        }
    }
    if best_first.is_empty()
        && let Some(man) = &man_text
    {
        best_first = first_man_help_line(man).chars().take(500).collect();
    }
    CorpusRead {
        help_first_line: best_first,
        help_text: best_text,
        man_text,
    }
}

fn first_man_help_line(man: &str) -> String {
    let mut lines = man.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(".Nd ") {
            let text = rest.trim();
            if !text.is_empty() {
                return text.to_string();
            }
        }
        if matches!(trimmed, ".Sh NAME" | ".SH NAME")
            && let Some(next) = lines.peek()
        {
            let text = roff_plain(next);
            if !text.is_empty() {
                return text;
            }
        }
    }
    String::new()
}

/// Parse a captured help text (GNU/BSD style option lines) into switch records.
pub fn parse_help_text(text: &str) -> Vec<SwitchRecord> {
    let mut records = BTreeMap::new();
    parse_help_into(text, &mut records);
    records.into_values().collect()
}

/// Infer a switch value type from a metavar and help text, with the recorded table.
pub fn infer_value_type(metavar: Option<&str>, help: &str, takes_value: bool) -> SwitchValueType {
    if !takes_value {
        return SwitchValueType::Bool;
    }
    let raw = metavar.unwrap_or("").trim();
    let cleaned = raw
        .trim_matches(|ch| matches!(ch, '<' | '>' | '[' | ']' | '=' | '(' | ')'))
        .trim();
    if let Some(values) = enum_from_pipe(cleaned) {
        return SwitchValueType::Enum { values };
    }
    if let Some(values) = enum_from_help(help) {
        return SwitchValueType::Enum { values };
    }
    let upper = cleaned
        .trim_end_matches('…')
        .trim_end_matches("...")
        .trim_start_matches('-')
        .trim_start_matches('+')
        .to_ascii_uppercase();
    if upper == "BOOL" || upper == "BOOLEAN" {
        return SwitchValueType::Bool;
    }
    if matches!(
        upper.as_str(),
        "PATH" | "FILE" | "FILE…" | "FILES" | "DIR" | "DIRECTORY" | "FILEPATH"
    ) {
        return SwitchValueType::Path;
    }
    if matches!(upper.as_str(), "GLOB" | "PATTERN" | "PATTERNS") {
        return SwitchValueType::Glob;
    }
    if matches!(upper.as_str(), "REGEX" | "RE") {
        return SwitchValueType::Regex;
    }
    if matches!(
        upper.as_str(),
        "NUM" | "N" | "COUNT" | "SIZE" | "K" | "M" | "BYTES" | "NUMBER" | "LINES" | "DEPTH"
    ) {
        return SwitchValueType::Int;
    }
    SwitchValueType::Any
}

fn is_literal_alternative(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() || text.len() > 32 {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    if lower != text {
        return false;
    }
    if !text
        .chars()
        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '_' | '-' | '.'))
    {
        return false;
    }
    !matches!(
        text,
        "path" | "file" | "dir" | "directory" | "pattern" | "regex" | "num" | "count" | "size"
    )
}

fn enum_from_pipe(text: &str) -> Option<Vec<String>> {
    let trimmed = text
        .trim()
        .trim_matches(|ch| matches!(ch, '<' | '>' | '[' | ']'));
    if !trimmed.contains('|') {
        return None;
    }
    let values: Vec<String> = trimmed
        .split('|')
        .map(|part| part.trim().to_string())
        .collect();
    if values.len() >= 2 && values.iter().all(|value| is_literal_alternative(value)) {
        Some(values)
    } else {
        None
    }
}

fn enum_from_help(help: &str) -> Option<Vec<String>> {
    for token in help.split(|ch: char| {
        ch.is_whitespace() || matches!(ch, ',' | ';' | '(' | ')' | '[' | ']' | '"' | '\'')
    }) {
        let token = token.trim_matches(|ch| matches!(ch, '.' | ':' | '='));
        if !token.contains('|') {
            continue;
        }
        if let Some(values) = enum_from_pipe(token) {
            return Some(values);
        }
    }
    None
}

fn parse_help_into(text: &str, records: &mut BTreeMap<String, SwitchRecord>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut index = 0usize;
    while index < lines.len() {
        let line = lines[index];
        let trimmed = line.trim_start();
        let is_option_line = trimmed.starts_with('-')
            && !trimmed.starts_with("- ")
            && trimmed
                .split_whitespace()
                .next()
                .is_some_and(|first| first.starts_with('-') && first.len() >= 2);
        if !is_option_line {
            index += 1;
            continue;
        }
        let (spec, mut help) = split_spec_help(trimmed);
        if spec.contains(" or ") || spec.contains("usage:") {
            index += 1;
            continue;
        }
        if help.is_empty() {
            let look = index + 1;
            if look < lines.len() {
                let next = lines[look];
                let next_trimmed = next.trim();
                if !next_trimmed.is_empty()
                    && !next_trimmed.starts_with('-')
                    && (next.starts_with(' ') || next.starts_with('\t'))
                {
                    help = next_trimmed.to_string();
                }
            }
        }
        merge_forms(parse_option_spec(&spec, &help), records);
        index += 1;
    }
}

fn split_spec_help(trimmed: &str) -> (String, String) {
    let mut split_at: Option<usize> = None;
    let mut chars = trimmed.char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        if ch == '\t' {
            split_at = Some(idx);
            break;
        }
        if ch == ' ' {
            let mut count = 1usize;
            while let Some((_, next)) = chars.peek() {
                if *next == ' ' {
                    count += 1;
                    chars.next();
                } else {
                    break;
                }
            }
            if count >= 2 {
                split_at = Some(idx);
                break;
            }
        }
    }
    match split_at {
        Some(idx) => {
            let spec = trimmed[..idx].trim().to_string();
            let help = trimmed[idx..].trim().to_string();
            (spec, help)
        }
        None => (trimmed.trim().to_string(), String::new()),
    }
}

struct Form {
    kind: FormKind,
    name: String,
    negatable: bool,
}

enum FormKind {
    Long,
    Short,
}

fn parse_option_spec(spec: &str, help: &str) -> Vec<SwitchRecord> {
    let normalized = spec.replace(',', " ");
    let tokens: Vec<&str> = normalized.split_whitespace().collect();
    let mut forms: Vec<Form> = Vec::new();
    let mut metavar: Option<String> = None;
    let mut takes_value = false;
    let mut index = 0usize;
    while index < tokens.len() {
        let token = tokens[index];
        if let Some(rest) = token.strip_prefix("--") {
            let (name_part, value_part, bracket_negatable) = match rest.strip_prefix("[no-]") {
                Some(after) => {
                    let (name, value) = split_name_value(after);
                    (name, value, true)
                }
                None => {
                    let (name, value) = split_name_value(rest);
                    (name, value, false)
                }
            };
            if !name_part.is_empty() {
                let (name, mut negatable) = strip_negatable(name_part);
                negatable |= bracket_negatable;
                forms.push(Form {
                    kind: FormKind::Long,
                    name,
                    negatable,
                });
                if let Some(value) = value_part {
                    takes_value = true;
                    if let Some(meta) = clean_metavar(&value) {
                        metavar = Some(meta);
                    }
                }
            }
        } else if token.starts_with('-') && token.len() >= 2 {
            let rest = &token[1..];
            let (name_part, value_part) = split_name_value(rest);
            if name_part.chars().count() == 1 {
                forms.push(Form {
                    kind: FormKind::Short,
                    name: name_part.to_string(),
                    negatable: false,
                });
                if let Some(value) = value_part {
                    takes_value = true;
                    if let Some(meta) = clean_metavar(&value) {
                        metavar = Some(meta);
                    }
                }
            } else if name_part.chars().all(|ch| ch.is_ascii_alphabetic()) && name_part.len() <= 3 {
                for ch in name_part.chars() {
                    forms.push(Form {
                        kind: FormKind::Short,
                        name: ch.to_string(),
                        negatable: false,
                    });
                }
                if let Some(value) = value_part {
                    takes_value = true;
                    if let Some(meta) = clean_metavar(&value) {
                        metavar = Some(meta);
                    }
                }
            }
        } else if (token.starts_with('<')
            || token.starts_with('[')
            || token.starts_with('=')
            || token == "BOOL"
            || token
                .chars()
                .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '-'))
            && let Some(meta) = clean_metavar(token)
            && !forms.is_empty()
        {
            takes_value = true;
            metavar = Some(meta);
        }
        index += 1;
    }
    if forms.is_empty() {
        return Vec::new();
    }
    let value_type = infer_value_type(metavar.as_deref(), help, takes_value);
    let shorts: Vec<String> = forms
        .iter()
        .filter(|form| matches!(form.kind, FormKind::Short))
        .map(|form| format!("-{}", form.name))
        .collect();
    let longs: Vec<(String, bool)> = forms
        .iter()
        .filter(|form| matches!(form.kind, FormKind::Long))
        .map(|form| (form.name.clone(), form.negatable))
        .collect();
    let mut out = Vec::new();
    if longs.is_empty() {
        for short in shorts {
            out.push(SwitchRecord {
                long: short,
                short: None,
                takes_value,
                value_type: value_type.clone(),
                metavar: metavar.clone(),
                help: help.trim().to_string(),
                negatable: false,
            });
        }
    } else {
        for (name, negatable) in longs {
            out.push(SwitchRecord {
                long: format!("--{name}"),
                short: shorts.first().cloned(),
                takes_value,
                value_type: value_type.clone(),
                metavar: metavar.clone(),
                help: help.trim().to_string(),
                negatable,
            });
        }
    }
    out
}

fn split_name_value(rest: &str) -> (&str, Option<String>) {
    if let Some(eq) = rest.find('=') {
        let name = &rest[..eq];
        let value = rest[eq + 1..].trim();
        return (name, Some(value.to_string()));
    }
    if let Some(open) = rest.find(['<', '[']) {
        let name = &rest[..open];
        let value = rest[open..].trim();
        return (name, Some(value.to_string()));
    }
    (rest, None)
}

fn strip_negatable(name: &str) -> (String, bool) {
    if let Some(inner) = name.strip_prefix("[no-]") {
        return (inner.to_string(), true);
    }
    (name.to_string(), false)
}

fn clean_metavar(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let trimmed = trimmed.trim_matches(|ch| matches!(ch, '<' | '>' | '[' | ']' | '(' | ')'));
    let trimmed = trimmed.trim_start_matches('=');
    let trimmed = trimmed.trim_matches(|ch| matches!(ch, '<' | '>' | '[' | ']' | '(' | ')'));
    let trimmed = trimmed.trim_end_matches(',').trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn merge_forms(forms: Vec<SwitchRecord>, records: &mut BTreeMap<String, SwitchRecord>) {
    for form in forms {
        let key = form.key();
        let mut form = form;
        if form.long.starts_with("--")
            && let Some(short) = form.short.clone()
        {
            let short_key = normalize_switch_name(&short);
            let is_short_only = records
                .get(&short_key)
                .is_some_and(|existing| existing.long == short);
            if is_short_only
                && short_key != key
                && let Some(mut existing) = records.remove(&short_key)
            {
                merge_record(&mut existing, form);
                form = existing;
            }
        }
        match records.get_mut(&key) {
            Some(existing) => merge_record(existing, form),
            None => {
                records.insert(key, form);
            }
        }
    }
}

fn merge_record(existing: &mut SwitchRecord, incoming: SwitchRecord) {
    if existing.short.is_none() {
        existing.short = incoming.short.clone();
    }
    if !existing.negatable {
        existing.negatable = incoming.negatable;
    }
    if existing.help.is_empty() || incoming.help.len() > existing.help.len() {
        existing.help = incoming.help.clone();
    }
    if existing.metavar.is_none() {
        existing.metavar = incoming.metavar.clone();
    }
    let existing_specificity = type_specificity(&existing.value_type);
    let incoming_specificity = type_specificity(&incoming.value_type);
    if (!existing.takes_value && incoming.takes_value)
        || incoming_specificity > existing_specificity
    {
        existing.takes_value = existing.takes_value || incoming.takes_value;
        existing.value_type = incoming.value_type.clone();
    }
    if existing.long.starts_with('-')
        && !existing.long.starts_with("--")
        && incoming.long.starts_with("--")
    {
        existing.long = incoming.long;
    }
}

fn type_specificity(ty: &SwitchValueType) -> u8 {
    match ty {
        SwitchValueType::Any => 0,
        SwitchValueType::Bool => 1,
        SwitchValueType::Int
        | SwitchValueType::Path
        | SwitchValueType::Glob
        | SwitchValueType::Regex => 2,
        SwitchValueType::Enum { .. } => 3,
    }
}

/// Parse a captured mdoc man page (`.It Fl …` option entries) into switch records.
pub fn parse_man_text(text: &str) -> Vec<SwitchRecord> {
    let mut records = BTreeMap::new();
    parse_man_into(text, &mut records);
    records.into_values().collect()
}

fn parse_man_into(text: &str, records: &mut BTreeMap<String, SwitchRecord>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut index = 0usize;
    while index < lines.len() {
        let line = lines[index];
        if !line.starts_with(".It ") || !line.contains("Fl") {
            index += 1;
            continue;
        }
        let spec = line.trim_start_matches(".It ").trim();
        let mut help = String::new();
        let mut look = index + 1;
        while look < lines.len() {
            let next = lines[look];
            if next.starts_with(".It ")
                || next.starts_with(".Sh ")
                || next.starts_with(".Ss ")
                || next.starts_with(".El")
            {
                break;
            }
            let cleaned = roff_plain(next);
            if !cleaned.is_empty() {
                help = cleaned;
                break;
            }
            look += 1;
        }
        let forms = parse_man_option_line(spec, &help);
        merge_forms(forms, records);
        index += 1;
    }
}

fn roff_plain(line: &str) -> String {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if !trimmed.starts_with('.') {
        return trimmed.to_string();
    }
    let mut words: Vec<String> = Vec::new();
    let mut tokens = trimmed.split_whitespace();
    let Some(macro_name) = tokens.next() else {
        return String::new();
    };
    let macro_name = macro_name.trim_start_matches('.');
    match macro_name {
        "Ar" | "Cm" | "Va" | "Ev" | "Fl" | "Nm" | "Dq" | "Sq" | "Ql" => {
            for token in tokens {
                if matches!(token, "Ns" | "Oo" | "Oc" | "Op" | "Pq" | "Xo" | "Xc" | "No") {
                    continue;
                }
                words.push(token.to_string());
            }
        }
        _ => return String::new(),
    }
    words.join(" ").trim().to_string()
}

fn parse_man_option_line(spec: &str, help: &str) -> Vec<SwitchRecord> {
    let mut forms: Vec<Form> = Vec::new();
    let mut metavar: Option<String> = None;
    let mut takes_value = false;
    let segments: Vec<&str> = spec.split(',').collect();
    for segment in segments {
        let tokens: Vec<&str> = segment.split_whitespace().collect();
        let mut index = 0usize;
        while index < tokens.len() {
            if tokens[index] != "Fl" {
                index += 1;
                continue;
            }
            let Some(next) = tokens.get(index + 1) else {
                break;
            };
            if *next == "Fl" {
                let Some(long_token) = tokens.get(index + 2) else {
                    break;
                };
                let (raw_name, after_eq) = match long_token.split_once('=') {
                    Some((name, rest)) => (name, Some(rest)),
                    None => (*long_token, None),
                };
                let raw_name = raw_name.trim_start_matches('-');
                let (name, negatable) = strip_negatable(raw_name);
                if !name.is_empty() {
                    forms.push(Form {
                        kind: FormKind::Long,
                        name,
                        negatable,
                    });
                }
                if after_eq.is_some() {
                    takes_value = true;
                }
                if let Some(meta) = man_metavar(&tokens, index + 3) {
                    takes_value = true;
                    metavar = Some(meta);
                }
                index += 3;
                continue;
            }
            if next.starts_with('-') {
                let raw_name = next.trim_start_matches('-');
                let (name, negatable) = strip_negatable(raw_name);
                if !name.is_empty() {
                    forms.push(Form {
                        kind: FormKind::Long,
                        name,
                        negatable,
                    });
                }
                if let Some(meta) = man_metavar(&tokens, index + 2) {
                    takes_value = true;
                    metavar = Some(meta);
                }
                index += 2;
                continue;
            }
            if next.chars().count() == 1 {
                forms.push(Form {
                    kind: FormKind::Short,
                    name: (*next).to_string(),
                    negatable: false,
                });
                if let Some(meta) = man_metavar(&tokens, index + 2) {
                    takes_value = true;
                    metavar = Some(meta);
                }
            } else if next.chars().all(|ch| ch.is_ascii_alphabetic()) && next.len() <= 4 {
                for ch in next.chars() {
                    forms.push(Form {
                        kind: FormKind::Short,
                        name: ch.to_string(),
                        negatable: false,
                    });
                }
                if let Some(meta) = man_metavar(&tokens, index + 2) {
                    takes_value = true;
                    metavar = Some(meta);
                }
            }
            index += 2;
        }
    }
    if forms.is_empty() {
        return Vec::new();
    }
    let value_type = infer_value_type(metavar.as_deref(), help, takes_value);
    let shorts: Vec<String> = forms
        .iter()
        .filter(|form| matches!(form.kind, FormKind::Short))
        .map(|form| format!("-{}", form.name))
        .collect();
    let longs: Vec<(String, bool)> = forms
        .iter()
        .filter(|form| matches!(form.kind, FormKind::Long))
        .map(|form| (form.name.clone(), form.negatable))
        .collect();
    let mut out = Vec::new();
    if longs.is_empty() {
        for short in shorts {
            out.push(SwitchRecord {
                long: short,
                short: None,
                takes_value,
                value_type: value_type.clone(),
                metavar: metavar.clone(),
                help: help.trim().to_string(),
                negatable: false,
            });
        }
    } else {
        for (name, negatable) in longs {
            out.push(SwitchRecord {
                long: format!("--{name}"),
                short: shorts.first().cloned(),
                takes_value,
                value_type: value_type.clone(),
                metavar: metavar.clone(),
                help: help.trim().to_string(),
                negatable,
            });
        }
    }
    out
}

fn man_metavar(tokens: &[&str], start: usize) -> Option<String> {
    let mut index = start;
    while index < tokens.len() {
        if tokens[index] == "Ar" {
            return tokens
                .get(index + 1)
                .map(|token| clean_metavar(token).unwrap_or_default());
        }
        if tokens[index].starts_with("Ar") && tokens[index].len() > 2 {
            return clean_metavar(&tokens[index][2..]);
        }
        index += 1;
    }
    None
}

/// Build the `bin.<name>.switches` container cell and the switch leaf cell.
pub fn switches_container_cell(path: &CellPath, table: &BinSwitchTable) -> Cell {
    let value = table.container_value();
    let mut cell = Cell::new(path.clone(), CellKind::Directory, value.clone());
    cell.set_facet(Facet::Value, value);
    cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
    cell.set_facet(
        Facet::Type,
        DataValue::Str(format!("Map[{} switches]", table.switches.len())),
    );
    cell.set_facet(
        Facet::Desc,
        DataValue::Str(format!(
            "derived switch table for `{}` ({} switches, origin {})",
            table.bin,
            table.switches.len(),
            table.origin
        )),
    );
    cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
    cell.set_facet(Facet::Switches, table.switches_value());
    cell.set_facet(Facet::SwitchesOrigin, DataValue::Str(table.origin.clone()));
    cell.set_facet(
        Facet::SwitchesConf,
        DataValue::Str(table.confidence.clone()),
    );
    cell.set_facet(Facet::Help, DataValue::Str(table.help.clone()));
    cell
}

/// Build one switch leaf cell (`bin.<name>.switches.<key>`).
pub fn switch_leaf_cell(path: &CellPath, record: &SwitchRecord) -> Cell {
    let value = record.to_data_value();
    let mut cell = Cell::new(path.clone(), CellKind::Directory, value.clone());
    cell.set_facet(Facet::Value, value.clone());
    cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
    cell.set_facet(
        Facet::Type,
        DataValue::Str("Map[long,short,takes_value,value_type,metavar,help]".to_string()),
    );
    cell.set_facet(
        Facet::Desc,
        DataValue::Str(format!(
            "switch {} ({}){}",
            record.long,
            record.value_type.label(),
            if record.takes_value {
                " takes a value"
            } else {
                ""
            }
        )),
    );
    cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
    cell.set_facet(Facet::Switches, DataValue::List(vec![value]));
    cell.set_facet(Facet::SwitchesOrigin, DataValue::Str("parsed".to_string()));
    cell.set_facet(Facet::SwitchesConf, DataValue::Str("heuristic".to_string()));
    cell
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metavar_table_and_enum_fallbacks() {
        assert_eq!(
            infer_value_type(Some("PATH"), "", true),
            SwitchValueType::Path
        );
        assert_eq!(
            infer_value_type(Some("FILE"), "", true),
            SwitchValueType::Path
        );
        assert_eq!(
            infer_value_type(Some("GLOB"), "", true),
            SwitchValueType::Glob
        );
        assert_eq!(
            infer_value_type(Some("NUM"), "", true),
            SwitchValueType::Int
        );
        assert_eq!(
            infer_value_type(Some("REGEX"), "", true),
            SwitchValueType::Regex
        );
        assert_eq!(
            infer_value_type(Some("WHEN"), "always|auto|never", true),
            SwitchValueType::Enum {
                values: vec![
                    "always".to_string(),
                    "auto".to_string(),
                    "never".to_string()
                ]
            }
        );
        assert_eq!(
            infer_value_type(Some("THING"), "unclear", true),
            SwitchValueType::Any
        );
        assert_eq!(infer_value_type(None, "", false), SwitchValueType::Bool);
    }

    #[test]
    fn help_parser_merges_short_long_and_negatable() {
        let text = "\
Usage: tool [OPTIONS]
  -g, --glob=<GLOB>           Include glob
  -n, --max-count <NUM>       Max matches
  --[no-]hidden               Search hidden files
  -f, --file <FILE>           Read patterns from FILE
  -i, --ignore-case           Ignore case
  --color=always|auto|never   Color mode
";
        let records = parse_help_text(text);
        let by_key: BTreeMap<String, SwitchRecord> = records
            .iter()
            .map(|record| (record.key(), record.clone()))
            .collect();
        assert_eq!(
            by_key.get("glob").map(|record| &record.value_type),
            Some(&SwitchValueType::Glob)
        );
        assert_eq!(
            by_key.get("glob").and_then(|record| record.short.clone()),
            Some("-g".to_string())
        );
        assert_eq!(
            by_key.get("max-count").map(|record| &record.value_type),
            Some(&SwitchValueType::Int)
        );
        assert!(by_key.get("hidden").is_some_and(|record| record.negatable));
        assert_eq!(
            by_key.get("file").map(|record| &record.value_type),
            Some(&SwitchValueType::Path)
        );
        assert_eq!(
            by_key.get("ignore-case").map(|record| &record.value_type),
            Some(&SwitchValueType::Bool)
        );
        assert_eq!(
            by_key.get("color").map(|record| &record.value_type),
            Some(&SwitchValueType::Enum {
                values: vec![
                    "always".to_string(),
                    "auto".to_string(),
                    "never".to_string()
                ]
            })
        );
    }

    #[test]
    fn man_parser_reads_it_fl_entries() {
        let text = "\
.Sh SYNOPSIS
.Nm tool
.Op Fl a Ar file
.Sh OPTIONS
.It Fl a Ar file , Fl Fl all Ar file
Show all lines from FILE.
.It Fl n , Fl Fl number
Number lines.
.It Fl Fl colour= Ns Oo Ar when Oc , Fl Fl color= Ns Oo Ar when Oc
When to use color: always|auto|never.
";
        let records = parse_man_text(text);
        let by_key: BTreeMap<String, SwitchRecord> = records
            .iter()
            .map(|record| (record.key(), record.clone()))
            .collect();
        assert_eq!(
            by_key.get("all").and_then(|record| record.short.clone()),
            Some("-a".to_string())
        );
        assert_eq!(
            by_key.get("all").map(|record| &record.value_type),
            Some(&SwitchValueType::Path)
        );
        assert_eq!(
            by_key.get("number").map(|record| record.takes_value),
            Some(false)
        );
        assert_eq!(
            by_key.get("color").map(|record| &record.value_type),
            Some(&SwitchValueType::Enum {
                values: vec![
                    "always".to_string(),
                    "auto".to_string(),
                    "never".to_string()
                ]
            })
        );
    }
}
