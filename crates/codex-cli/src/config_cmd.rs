//! `codex config` — the section/component configuration palette (ORD-150, T154).
//!
//! Sections (alpha): `agents`, `daemon`, `elevated`, `experimental`, `jobs`, `mcp`, `models`,
//! `network`, `pkg`, `ui`. Every option belongs to a section, which maps to its owning file
//! (`config.toml` tables for daemon/experimental/jobs/models/network/pkg/ui; `elevated.toml`,
//! `mcp.toml`; `agents/<id>.toml`) and knows its type, default and one-line description.
//!
//! Resolution: the owning file → the environment override `CODEX_<SECTION>_<KEY>` → the default.
//! Defaults are omitted unless `--all`; every printed value shows its source. Output is
//! deterministic (sections alpha, keys alpha, array order preserved, no timestamps).

use std::path::{Path, PathBuf};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::{Value as JsonValue, json};

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message.into()))
}

fn type_error(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Type, message.into()))
}

/// A key's value type.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ty {
    Str,
    Int,
    Bool,
    Enum(&'static [&'static str]),
    Array,
}

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::Str => "string",
            Ty::Int => "int",
            Ty::Bool => "bool",
            Ty::Enum(_) => "enum",
            Ty::Array => "array",
        }
    }
}

struct KeySpec {
    key: &'static str,
    ty: Ty,
    /// The default as a TOML literal.
    default: &'static str,
    desc: &'static str,
}

struct SectionSpec {
    name: &'static str,
    /// Relative to the config root; `{id}` is the agent id for `agents`.
    file: &'static str,
    /// `true`: a `[section]` table of the file; `false`: top-level keys of its own file.
    table: bool,
    keys: &'static [KeySpec],
}

const SECTIONS: &[SectionSpec] = &[
    SectionSpec {
        name: "agents",
        file: "agents/{id}.toml",
        table: false,
        keys: &[
            KeySpec {
                key: "allow",
                ty: Ty::Array,
                default: "[]",
                desc: "extra argv names the agent may run (array of strings)",
            },
            KeySpec {
                key: "network",
                ty: Ty::Bool,
                default: "false",
                desc: "whether the agent may make network calls",
            },
            KeySpec {
                key: "operator",
                ty: Ty::Bool,
                default: "false",
                desc: "whether the agent acts as the operator",
            },
            KeySpec {
                key: "pinned",
                ty: Ty::Str,
                default: "\"\"",
                desc: "the pinned model slot for the agent (empty = default)",
            },
            KeySpec {
                key: "write",
                ty: Ty::Bool,
                default: "false",
                desc: "whether the agent may write cells",
            },
        ],
    },
    SectionSpec {
        name: "daemon",
        file: "config.toml",
        table: true,
        keys: &[
            KeySpec {
                key: "mode",
                ty: Ty::Enum(&["auto", "user", "system"]),
                default: "\"auto\"",
                desc: "which service scope `codex daemon` targets: auto proposes the system scope and falls back to the user scope on refusal",
            },
            KeySpec {
                key: "autostart",
                ty: Ty::Bool,
                default: "false",
                desc: "start the daemon with the user session",
            },
            KeySpec {
                key: "idle_stop_s",
                ty: Ty::Int,
                default: "0",
                desc: "stop after this many idle seconds (0 = never)",
            },
            KeySpec {
                key: "journal_flush_lines",
                ty: Ty::Int,
                default: "64",
                desc: "journal lines between flushes",
            },
            KeySpec {
                key: "socket",
                ty: Ty::Str,
                default: "\"\"",
                desc: "socket path override (empty = the §18.3 default)",
            },
        ],
    },
    SectionSpec {
        name: "elevated",
        file: "elevated.toml",
        table: false,
        keys: &[
            KeySpec {
                key: "enabled",
                ty: Ty::Bool,
                default: "false",
                desc: "whether elevated operations are allowed at all",
            },
            KeySpec {
                key: "socket_path",
                ty: Ty::Str,
                default: "\"\"",
                desc: "the elevated helper socket path",
            },
            KeySpec {
                key: "timeout_ms",
                ty: Ty::Int,
                default: "5000",
                desc: "how long an elevated operation may take before it is refused",
            },
        ],
    },
    SectionSpec {
        name: "experimental",
        file: "config.toml",
        table: true,
        keys: &[
            KeySpec {
                key: "federation",
                ty: Ty::Bool,
                default: "false",
                desc: "libp2p federation over other networks",
            },
            KeySpec {
                key: "iroh",
                ty: Ty::Bool,
                default: "false",
                desc: "the iroh transport for network peers",
            },
            KeySpec {
                key: "shares",
                ty: Ty::Bool,
                default: "false",
                desc: "codex-share manifests and mirrors",
            },
        ],
    },
    SectionSpec {
        name: "jobs",
        file: "config.toml",
        table: true,
        keys: &[
            KeySpec {
                key: "default_shell",
                ty: Ty::Str,
                default: "\"/bin/sh\"",
                desc: "the shell a job step runs under",
            },
            KeySpec {
                key: "keep_failed_s",
                ty: Ty::Int,
                default: "3600",
                desc: "how long a failed job is kept for inspection",
            },
            KeySpec {
                key: "max_parallel",
                ty: Ty::Int,
                default: "1",
                desc: "how many jobs may run at once",
            },
        ],
    },
    SectionSpec {
        name: "mcp",
        file: "mcp.toml",
        table: false,
        keys: &[
            KeySpec {
                key: "timeout_ms",
                ty: Ty::Int,
                default: "30000",
                desc: "how long one MCP tool call may take",
            },
            KeySpec {
                key: "transport",
                ty: Ty::Enum(&["stdio", "http"]),
                default: "\"stdio\"",
                desc: "the MCP transport",
            },
        ],
    },
    SectionSpec {
        name: "models",
        file: "config.toml",
        table: true,
        keys: &[
            KeySpec {
                key: "coding",
                ty: Ty::Str,
                default: "\"local\"",
                desc: "the coding slot binding (local, or node.<alias>.models.coding)",
            },
            KeySpec {
                key: "ctx_max",
                ty: Ty::Int,
                default: "32768",
                desc: "the prompt context bound passed to models",
            },
            KeySpec {
                key: "dir",
                ty: Ty::Str,
                default: "\"\"",
                desc: "the models root: where weights, adapters and the embedder live (empty = $CODEX_HOME/models, else <state root>/models; env CODEX_MODELS_DIR wins; T206)",
            },
            KeySpec {
                key: "general",
                ty: Ty::Str,
                default: "\"local\"",
                desc: "the general slot binding",
            },
            KeySpec {
                key: "oversight",
                ty: Ty::Bool,
                default: "false",
                desc: "run a second model over sensitive plans",
            },
        ],
    },
    SectionSpec {
        name: "network",
        file: "config.toml",
        table: true,
        keys: &[
            KeySpec {
                key: "name",
                ty: Ty::Str,
                default: "\"\"",
                desc: "the network name",
            },
            KeySpec {
                key: "relay",
                ty: Ty::Bool,
                default: "false",
                desc: "whether this node may host a relay",
            },
            KeySpec {
                key: "transport",
                ty: Ty::Enum(&["loopback", "iroh"]),
                default: "\"loopback\"",
                desc: "the peer transport",
            },
        ],
    },
    SectionSpec {
        name: "pkg",
        file: "config.toml",
        table: true,
        keys: &[
            KeySpec {
                key: "default_manager",
                ty: Ty::Enum(&["auto", "brew", "nix", "apt", "pacman", "apk"]),
                default: "\"auto\"",
                desc: "the package manager the ensure chain picks (auto = detect)",
            },
            KeySpec {
                key: "offline",
                ty: Ty::Bool,
                default: "false",
                desc: "refuse any package index download",
            },
        ],
    },
    SectionSpec {
        name: "ui",
        file: "config.toml",
        table: true,
        keys: &[
            KeySpec {
                key: "bars",
                ty: Ty::Bool,
                default: "false",
                desc: "show the status bar",
            },
            KeySpec {
                key: "glyphs",
                ty: Ty::Enum(&["unicode", "ascii"]),
                default: "\"unicode\"",
                desc: "the glyph set",
            },
            KeySpec {
                key: "pager",
                ty: Ty::Bool,
                default: "true",
                desc: "page long output through $PAGER",
            },
            KeySpec {
                key: "theme",
                ty: Ty::Enum(&["auto", "light", "dark"]),
                default: "\"auto\"",
                desc: "the colour theme",
            },
        ],
    },
    SectionSpec {
        name: "cli",
        file: "config.toml",
        table: true,
        keys: &[KeySpec {
            key: "mode",
            ty: Ty::Enum(&["repl", "tui", "help"]),
            default: "\"repl\"",
            desc: "the default when `codex` is run bare",
        }],
    },
];

/// The effective string value of one palette key, resolved the same way `config get` resolves
/// it: env override (`CODEX_<SECTION>_<KEY>`) → the config file → the default. Used by the
/// default-mode resolver (`cli.mode` → `CODEX_CLI_MODE`).
pub(crate) fn palette_string(section: &str, key: &str) -> Option<String> {
    let spec = find_section(section).ok()?;
    let key_spec = spec.keys.iter().find(|candidate| candidate.key == key)?;
    let root = config_root().ok()?;
    let resolved = resolve_key(&root, spec, None, key_spec);
    let table: toml::Value = toml::from_str(&format!("v = {}", resolved.literal))
        .unwrap_or(toml::Value::String(String::new()));
    table
        .get("v")
        .and_then(|value| value.as_str())
        .map(str::to_string)
}

fn config_root() -> Result<PathBuf, CodexError> {
    if let Some(root) = std::env::var_os("CODEX_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(root));
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(xdg).join("codex"));
    }
    let home = std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| validation("cannot locate the config root (HOME is unset)"))?;
    Ok(home.join(".config").join("codex"))
}

/// Write (or clear) `models.dir` in the config file through the same palette `codex config set`
/// uses — `models relocate` and its `--fallback` call this instead of editing by hand (T206).
/// Returns the config file written.
pub(crate) fn set_models_dir(dir: Option<&str>) -> Result<PathBuf, CodexError> {
    let root = config_root()?;
    let path = root.join("config.toml");
    match dir {
        Some(dir) => {
            let literal = toml_string(dir);
            set_in_file(&path, Some("models"), "dir", &literal)?;
        }
        None => {
            reset_in_file(&path, Some("models"), "dir")?;
        }
    }
    Ok(path)
}

fn find_section(name: &str) -> Result<&'static SectionSpec, CodexError> {
    SECTIONS
        .iter()
        .find(|section| section.name == name)
        .ok_or_else(|| {
            validation(format!(
                "unknown section `{name}`; sections: {}",
                SECTIONS
                    .iter()
                    .map(|section| section.name)
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        })
}

/// Split a palette path into (section, optional agent id, key).
fn parse_path(
    path: &str,
) -> Result<(&'static SectionSpec, Option<String>, Option<String>), CodexError> {
    let parts: Vec<&str> = path.split('.').collect();
    let section = find_section(parts[0])?;
    match (section.name, parts.len()) {
        ("agents", 1) => Ok((section, None, None)),
        ("agents", 2) => Ok((
            section,
            Some("default".to_string()),
            Some(parts[1].to_string()),
        )),
        ("agents", 3) => Ok((
            section,
            Some(parts[1].to_string()),
            Some(parts[2].to_string()),
        )),
        ("agents", _) => Err(validation("use `agents.<id>.<key>`")),
        (_, 1) => Ok((section, None, None)),
        (_, 2) => Ok((section, None, Some(parts[1].to_string()))),
        _ => Err(validation(format!("use `{}.<key>`", section.name))),
    }
}

fn key_spec(section: &'static SectionSpec, key: &str) -> Result<&'static KeySpec, CodexError> {
    section
        .keys
        .iter()
        .find(|spec| spec.key == key)
        .ok_or_else(|| validation(format!("unknown key `{}.{key}`", section.name)))
}

fn owning_file(root: &Path, section: &SectionSpec, id: Option<&str>) -> (PathBuf, String) {
    let relative = section
        .file
        .replace("{id}", id.unwrap_or("default"))
        .to_string();
    (root.join(&relative), relative)
}

fn env_var(section: &str, id: Option<&str>, key: &str) -> String {
    let clean = |text: &str| -> String {
        text.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_uppercase()
                } else {
                    '_'
                }
            })
            .collect()
    };
    match id {
        Some(id) if section == "agents" => {
            format!("CODEX_{}_{}_{}", clean(section), clean(id), clean(key))
        }
        _ => format!("CODEX_{}_{}", clean(section), clean(key)),
    }
}

/// Where a value came from.
#[derive(Clone, PartialEq, Eq)]
enum Source {
    File(String),
    Env(String),
    Default,
}

impl Source {
    fn label(&self) -> String {
        match self {
            Source::File(relative) => relative.clone(),
            Source::Env(name) => format!("env:{name}"),
            Source::Default => "default".to_string(),
        }
    }

    fn is_default(&self) -> bool {
        matches!(self, Source::Default)
    }
}

/// One resolved option.
struct Resolved {
    key: String,
    spec: &'static KeySpec,
    /// The TOML literal (quoted strings, arrays as TOML arrays).
    literal: String,
    source: Source,
}

fn toml_lookup(path: &Path, section: &SectionSpec, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: toml::Value = toml::from_str(&text).ok()?;
    let found = if section.table {
        value.get(section.name).and_then(|table| table.get(key))
    } else {
        value.get(key)
    }?;
    Some(found.to_string())
}

fn resolve_key(
    root: &Path,
    section: &SectionSpec,
    id: Option<&str>,
    spec: &'static KeySpec,
) -> Resolved {
    let (path, relative) = owning_file(root, section, id);
    let env_name = env_var(section.name, id, spec.key);
    let display_key = match id {
        Some(id) if section.name == "agents" => format!("{}.{id}.{}", section.name, spec.key),
        _ => format!("{}.{}", section.name, spec.key),
    };
    if let Ok(env_value) = std::env::var(&env_name)
        && !env_value.is_empty()
    {
        // environment overrides are rendered as TOML literals of the key's type
        let literal = match spec.ty {
            Ty::Str | Ty::Enum(_) => toml_string(&env_value),
            _ => env_value.clone(),
        };
        return Resolved {
            key: display_key,
            spec,
            literal,
            source: Source::Env(env_name),
        };
    }
    if let Some(literal) = toml_lookup(&path, section, spec.key) {
        return Resolved {
            key: display_key,
            spec,
            literal,
            source: Source::File(relative),
        };
    }
    Resolved {
        key: display_key,
        spec,
        literal: spec.default.to_string(),
        source: Source::Default,
    }
}

fn toml_string(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The typed JSON form of a TOML literal.
fn json_of(spec: &KeySpec, literal: &str) -> JsonValue {
    match toml::from_str::<toml::Value>(&format!("v = {literal}")) {
        Ok(table) => match table.get("v") {
            Some(toml::Value::String(text)) => json!(text),
            Some(toml::Value::Integer(n)) => json!(n),
            Some(toml::Value::Boolean(b)) => json!(b),
            Some(toml::Value::Array(items)) => {
                json!(
                    items
                        .iter()
                        .map(|item| item.as_str().map(str::to_string).unwrap_or_default())
                        .collect::<Vec<_>>()
                )
            }
            _ => json!(literal),
        },
        Err(_) => match spec.ty {
            Ty::Str | Ty::Enum(_) | Ty::Array => json!(literal),
            _ => json!(literal),
        },
    }
}

/// Parse and validate a user value into its TOML literal.
fn parse_value(spec: &KeySpec, raw: &str) -> Result<String, CodexError> {
    match spec.ty {
        Ty::Str => Ok(toml_string(raw)),
        Ty::Int => raw
            .trim()
            .parse::<i64>()
            .map(|n| n.to_string())
            .map_err(|_| type_error(format!("`{}` expects an int, got `{raw}`", spec.key))),
        Ty::Bool => match raw.trim() {
            "true" => Ok("true".to_string()),
            "false" => Ok("false".to_string()),
            other => Err(type_error(format!(
                "`{}` expects true or false, got `{other}`",
                spec.key
            ))),
        },
        Ty::Enum(values) => {
            if values.contains(&raw) {
                Ok(toml_string(raw))
            } else {
                Err(validation(format!(
                    "`{}` must be one of {}, got `{raw}`",
                    spec.key,
                    values.join(", ")
                )))
            }
        }
        Ty::Array => {
            let parsed: JsonValue = serde_json::from_str(raw).map_err(|_| {
                type_error(format!("`{}` expects a JSON array of strings", spec.key))
            })?;
            let items = parsed.as_array().ok_or_else(|| {
                type_error(format!("`{}` expects a JSON array of strings", spec.key))
            })?;
            let mut parts = Vec::new();
            for item in items {
                let text = item
                    .as_str()
                    .ok_or_else(|| type_error(format!("`{}` expects strings only", spec.key)))?;
                parts.push(toml_string(text));
            }
            Ok(format!("[{}]", parts.join(", ")))
        }
    }
}

/// Line-based edit that preserves comments: set `key = literal` in the section block (or at the
/// top level of the file).
fn set_in_file(
    path: &Path,
    table: Option<&str>,
    key: &str,
    literal: &str,
) -> Result<(), CodexError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| validation(format!("{}: {error}", parent.display())))?;
    }
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let is_key_line = |line: &str| {
        let trimmed = line.trim_start();
        trimmed.starts_with(&format!("{key} =")) || trimmed.starts_with(&format!("{key}="))
    };
    match table {
        Some(table_name) => {
            let header = format!("[{table_name}]");
            let header_index = lines.iter().position(|line| line.trim() == header);
            let Some(header_index) = header_index else {
                if !lines.is_empty() && !lines.last().is_some_and(|line| line.trim().is_empty()) {
                    lines.push(String::new());
                }
                lines.push(header);
                lines.push(format!("{key} = {literal}"));
                let content = format!("{}\n", lines.join("\n").trim_end());
                std::fs::write(path, content)
                    .map_err(|error| validation(format!("{}: {error}", path.display())))?;
                return Ok(());
            };
            let end = lines
                .iter()
                .enumerate()
                .skip(header_index + 1)
                .find(|(_, line)| line.trim_start().starts_with('['))
                .map(|(index, _)| index)
                .unwrap_or(lines.len());
            if let Some(index) = (header_index + 1..end).find(|&index| is_key_line(&lines[index])) {
                lines[index] = format!("{key} = {literal}");
            } else {
                let mut insert = end;
                while insert > header_index + 1 && lines[insert - 1].trim().is_empty() {
                    insert -= 1;
                }
                lines.insert(insert, format!("{key} = {literal}"));
            }
        }
        None => {
            let end = lines
                .iter()
                .position(|line| line.trim_start().starts_with('['))
                .unwrap_or(lines.len());
            if let Some(index) = (0..end).find(|&index| is_key_line(&lines[index])) {
                lines[index] = format!("{key} = {literal}");
            } else {
                let mut insert = end;
                while insert > 0 && lines[insert - 1].trim().is_empty() {
                    insert -= 1;
                }
                lines.insert(insert, format!("{key} = {literal}"));
            }
        }
    }
    let content = format!("{}\n", lines.join("\n").trim_end());
    std::fs::write(path, content)
        .map_err(|error| validation(format!("{}: {error}", path.display())))?;
    Ok(())
}

fn reset_in_file(path: &Path, table: Option<&str>, key: &str) -> Result<bool, CodexError> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(false);
    };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let is_key_line = |line: &str| {
        let trimmed = line.trim_start();
        trimmed.starts_with(&format!("{key} =")) || trimmed.starts_with(&format!("{key}="))
    };
    let range = match table {
        Some(table_name) => {
            let header = format!("[{table_name}]");
            match lines.iter().position(|line| line.trim() == header) {
                Some(header_index) => {
                    let end = lines
                        .iter()
                        .enumerate()
                        .skip(header_index + 1)
                        .find(|(_, line)| line.trim_start().starts_with('['))
                        .map(|(index, _)| index)
                        .unwrap_or(lines.len());
                    header_index + 1..end
                }
                None => return Ok(false),
            }
        }
        None => {
            let end = lines
                .iter()
                .position(|line| line.trim_start().starts_with('['))
                .unwrap_or(lines.len());
            0..end
        }
    };
    let Some(index) = range.into_iter().find(|&index| is_key_line(&lines[index])) else {
        return Ok(false);
    };
    lines.remove(index);
    let content = format!("{}\n", lines.join("\n").trim_end());
    std::fs::write(path, content)
        .map_err(|error| validation(format!("{}: {error}", path.display())))?;
    Ok(true)
}

fn scaffold(path: &Path, section: &SectionSpec) {
    if path.exists() {
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let content = if section.table {
        format!("# codex config — {}\n[{}]\n", section.name, section.name)
    } else {
        format!("# codex config — {}\n", section.name)
    };
    let _ = std::fs::write(path, content);
}

fn line(key: &str, literal: &str, source: &Source) -> String {
    if source.is_default() {
        format!("{key} = {literal}  # source: default (default)")
    } else {
        format!("{key} = {literal}  # source: {}", source.label())
    }
}

fn resolve_section(root: &Path, section: &SectionSpec) -> Vec<Resolved> {
    let mut keys: Vec<&'static KeySpec> = section.keys.iter().collect();
    keys.sort_by_key(|spec| spec.key);
    keys.into_iter()
        .map(|spec| resolve_key(root, section, None, spec))
        .collect()
}

/// Run `codex config …`.
pub(crate) fn run_config(cmd: crate::cli::ConfigCommand) -> Result<String, CodexError> {
    use crate::cli::ConfigCommand;
    let root = config_root()?;
    match cmd {
        ConfigCommand::Get { path, json, all } => {
            let (target, key) = match &path {
                Some(text) => {
                    let (section, id, key) = parse_path(text)?;
                    (Some((section, id)), key)
                }
                None => (None, None),
            };
            match (target, key) {
                (Some((section, id)), Some(key)) => {
                    let spec = key_spec(section, &key)?;
                    let resolved = resolve_key(&root, section, id.as_deref(), spec);
                    if json {
                        let (_, relative) = owning_file(&root, section, id.as_deref());
                        Ok(format!(
                            "{}\n",
                            serde_json::to_string_pretty(&json!({
                                "schema": "codex.config.v1",
                                "key": resolved.key,
                                "value": json_of(spec, &resolved.literal),
                                "toml": resolved.literal,
                                "source": resolved.source.label(),
                                "default": resolved.source.is_default(),
                                "file": relative,
                            }))
                            .unwrap_or_default()
                        ))
                    } else {
                        Ok(format!(
                            "{}\n",
                            line(&resolved.key, &resolved.literal, &resolved.source)
                        ))
                    }
                }
                (None, Some(_)) => Err(validation("internal: a key without a section")),
                (target, None) => {
                    let sections: Vec<&'static SectionSpec> = match target {
                        Some((section, _)) => vec![section],
                        None => SECTIONS.iter().collect(),
                    };
                    if json {
                        let mut map = serde_json::Map::new();
                        for section in &sections {
                            let (_, relative) = owning_file(&root, section, None);
                            let mut values = serde_json::Map::new();
                            for resolved in resolve_section(&root, section) {
                                if resolved.source.is_default() && !all {
                                    continue;
                                }
                                values.insert(
                                    resolved.spec.key.to_string(),
                                    json!({
                                        "value": json_of(resolved.spec, &resolved.literal),
                                        "toml": resolved.literal,
                                        "source": resolved.source.label(),
                                        "default": resolved.source.is_default(),
                                    }),
                                );
                            }
                            map.insert(
                                section.name.to_string(),
                                json!({"file": relative, "values": JsonValue::Object(values)}),
                            );
                        }
                        return Ok(format!(
                            "{}\n",
                            serde_json::to_string_pretty(&json!({
                                "schema": "codex.config.v1",
                                "sections": JsonValue::Object(map),
                            }))
                            .unwrap_or_default()
                        ));
                    }
                    let mut out = String::new();
                    for section in &sections {
                        let mut lines: Vec<String> = Vec::new();
                        for resolved in resolve_section(&root, section) {
                            if resolved.source.is_default() && !all {
                                continue;
                            }
                            lines.push(line(
                                resolved.spec.key,
                                &resolved.literal,
                                &resolved.source,
                            ));
                        }
                        if lines.is_empty() {
                            continue;
                        }
                        out.push_str(&format!("[{}]\n", section.name));
                        for entry in lines {
                            out.push_str(&entry);
                            out.push('\n');
                        }
                    }
                    if out.is_empty() {
                        out.push_str("(no values set; use --all for defaults)\n");
                    }
                    Ok(out)
                }
            }
        }
        ConfigCommand::Set { key, value, json } => {
            let (section, id, key_name) = parse_path(&key)?;
            let key_name =
                key_name.ok_or_else(|| validation("`config set` needs <section>.<key>"))?;
            let spec = key_spec(section, &key_name)?;
            let literal = parse_value(spec, &value)?;
            let (path, relative) = owning_file(&root, section, id.as_deref());
            let table = if section.table {
                Some(section.name)
            } else {
                None
            };
            set_in_file(&path, table, spec.key, &literal)?;
            if json {
                Ok(format!(
                    "{}\n",
                    json!({"schema": "codex.config.set.v1", "key": key, "toml": literal, "file": relative, "ok": true})
                ))
            } else {
                Ok(format!("{key} = {literal}  # written to {relative}\n"))
            }
        }
        ConfigCommand::List { json, all } => {
            let mut rows = Vec::new();
            for section in SECTIONS {
                for resolved in resolve_section(&root, section) {
                    if resolved.source.is_default() && !all {
                        continue;
                    }
                    rows.push(resolved);
                }
            }
            if json {
                let values: Vec<JsonValue> = rows
                    .iter()
                    .map(|resolved| {
                        json!({
                            "key": resolved.key,
                            "value": json_of(resolved.spec, &resolved.literal),
                            "toml": resolved.literal,
                            "source": resolved.source.label(),
                            "default": resolved.source.is_default(),
                        })
                    })
                    .collect();
                Ok(format!(
                    "{}\n",
                    serde_json::to_string_pretty(&json!({
                        "schema": "codex.config.list.v1",
                        "values": values,
                    }))
                    .unwrap_or_default()
                ))
            } else if rows.is_empty() {
                Ok("(no values set; use --all for defaults)\n".to_string())
            } else {
                let mut out = String::new();
                for resolved in rows {
                    out.push_str(&line(&resolved.key, &resolved.literal, &resolved.source));
                    out.push('\n');
                }
                Ok(out)
            }
        }
        ConfigCommand::Defaults { section, json } => {
            let sections: Vec<&'static SectionSpec> = match &section {
                Some(name) => vec![find_section(name)?],
                None => SECTIONS.iter().collect(),
            };
            if json {
                let mut map = serde_json::Map::new();
                for section in &sections {
                    let mut keys = serde_json::Map::new();
                    for spec in section.keys {
                        keys.insert(
                            spec.key.to_string(),
                            json!({
                                "type": spec.ty.name(),
                                "default": json_of(spec, spec.default),
                                "toml": spec.default,
                                "description": spec.desc,
                            }),
                        );
                    }
                    map.insert(
                        section.name.to_string(),
                        json!({"file": section.file, "keys": JsonValue::Object(keys)}),
                    );
                }
                return Ok(format!(
                    "{}\n",
                    serde_json::to_string_pretty(&json!({
                        "schema": "codex.config.defaults.v1",
                        "sections": JsonValue::Object(map),
                    }))
                    .unwrap_or_default()
                ));
            }
            let mut out = String::new();
            for section in &sections {
                for spec in section.keys {
                    out.push_str(&format!(
                        "{}.{} = {}  — {}\n",
                        section.name, spec.key, spec.default, spec.desc
                    ));
                }
            }
            Ok(out)
        }
        ConfigCommand::Edit { section } => {
            let sections: Vec<&'static SectionSpec> = match &section {
                Some(name) => vec![find_section(name)?],
                None => SECTIONS.iter().collect(),
            };
            let (path, relative) = owning_file(&root, sections[0], None);
            scaffold(&path, sections[0]);
            let editor = std::env::var("EDITOR")
                .or_else(|_| std::env::var("VISUAL"))
                .unwrap_or_else(|_| "vi".to_string());
            let status = std::process::Command::new(&editor)
                .arg(&path)
                .status()
                .map_err(|error| validation(format!("cannot start editor `{editor}`: {error}")))?;
            if !status.success() {
                return Err(validation(format!(
                    "editor `{editor}` exited {:?}",
                    status.code()
                )));
            }
            Ok(format!("edited {relative}\n"))
        }
        ConfigCommand::Reset { key, json } => {
            let (section, id, key_name) = parse_path(&key)?;
            let key_name =
                key_name.ok_or_else(|| validation("`config reset` needs <section>.<key>"))?;
            let spec = key_spec(section, &key_name)?;
            let (path, relative) = owning_file(&root, section, id.as_deref());
            let table = if section.table {
                Some(section.name)
            } else {
                None
            };
            let removed = reset_in_file(&path, table, spec.key)?;
            if json {
                Ok(format!(
                    "{}\n",
                    json!({"schema": "codex.config.reset.v1", "key": key, "removed": removed, "default": spec.default, "file": relative})
                ))
            } else if removed {
                Ok(format!("{key} reset: default {} applies\n", spec.default))
            } else {
                Ok(format!(
                    "{key} had no override; default {} applies\n",
                    spec.default
                ))
            }
        }
        ConfigCommand::Schema { section, json } => {
            let sections: Vec<&'static SectionSpec> = match &section {
                Some(name) => vec![find_section(name)?],
                None => SECTIONS.iter().collect(),
            };
            let mut entries = Vec::new();
            for section in &sections {
                let mut keys = Vec::new();
                for spec in section.keys {
                    let mut entry = json!({
                        "key": spec.key,
                        "type": spec.ty.name(),
                        "default": json_of(spec, spec.default),
                        "description": spec.desc,
                    });
                    if let Ty::Enum(values) = spec.ty {
                        entry["enum"] = json!(values);
                    }
                    keys.push(entry);
                }
                entries.push(json!({
                    "section": section.name,
                    "file": section.file,
                    "keys": keys,
                }));
            }
            if json {
                Ok(format!(
                    "{}\n",
                    serde_json::to_string_pretty(&json!({
                        "schema": "codex.config.schema.v1",
                        "sections": entries,
                    }))
                    .unwrap_or_default()
                ))
            } else {
                let mut out = String::new();
                for section in &sections {
                    out.push_str(&format!("[{}]  ({})\n", section.name, section.file));
                    for spec in section.keys {
                        let extra = match spec.ty {
                            Ty::Enum(values) => format!(" [{}]", values.join("|")),
                            _ => String::new(),
                        };
                        out.push_str(&format!(
                            "  {}: {}{} = {}  — {}\n",
                            spec.key,
                            spec.ty.name(),
                            extra,
                            spec.default,
                            spec.desc
                        ));
                    }
                }
                Ok(out)
            }
        }
    }
}
