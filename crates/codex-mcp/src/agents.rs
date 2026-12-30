//! Agent identity and grants (§19.2): per-agent TOML configs, token files, default-deny and
//! path containment checks.

use std::fs;
use std::io::Read;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use codex_formats::{Adapter, TomlAdapter};
use codex_proto::{CodexError, DataValue, ErrorCode, ErrorPayload, parse_path};
use serde_json::{Value, json};

/// The `_meta` key carrying the agent token on every MCP request.
pub const META_AGENT_TOKEN: &str = "codex/agent_token";

/// Default `exec.max_output` when the TOML omits it.
pub(crate) const DEFAULT_MAX_OUTPUT: &str = "1MB";
/// Default `exec.timeout_ms` when the TOML omits it.
pub(crate) const DEFAULT_TIMEOUT_MS: u64 = 10_000;

/// The confirmation policy parsed from an agent config (used for writes in T129).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmPolicy {
    /// Never ask for confirmation.
    Never,
    /// Ask only when the target is outside the agent roots.
    OutsideRoots,
    /// Always ask.
    Always,
}

impl ConfirmPolicy {
    /// The TOML spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::OutsideRoots => "outside_roots",
            Self::Always => "always",
        }
    }
}

/// The `exec` grant block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecGrant {
    /// Allowed binary names (argv[0] basenames).
    pub allow: Vec<String>,
    /// Output cap spelling (validated on parse; enforced in T130).
    pub max_output: String,
    /// Timeout in milliseconds (enforced in T130).
    pub timeout_ms: u64,
}

/// One agent config from `~/.config/codex/agents/<id>.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentConfig {
    /// Agent id (must match the file stem).
    pub id: String,
    /// Token file path after `~` expansion.
    pub token_file: PathBuf,
    /// Allowed roots after `~` expansion.
    pub roots: Vec<PathBuf>,
    /// Whether writes are granted inside roots.
    pub write: bool,
    /// Optional exec grant.
    pub exec: Option<ExecGrant>,
    /// Network permission (parsed; unused until M9.0).
    pub network: bool,
    /// Confirmation policy (parsed; writes arrive in T129).
    pub confirm: ConfirmPolicy,
    /// The config file path (used in refusal hints).
    pub path: PathBuf,
}

/// The resolved request identity: either a known agent, the unknown default-deny agent, or the
/// local operator seam used by direct in-process calls.
#[derive(Debug, Clone)]
pub struct Identity {
    /// Agent id, `"unknown"`, or `"operator"` for the local direct seam.
    pub id: String,
    /// The loaded agent config, when known.
    pub agent: Option<AgentConfig>,
    /// The file to create/update for a refusal hint.
    pub config_hint: PathBuf,
    /// The `--agent` pin, when one was supplied.
    pub pinned: Option<String>,
    /// The local operator path (not grant-limited; direct `Server::call` only).
    pub operator: bool,
}

impl Identity {
    /// The unknown-agent default: no writes, no exec, no roots.
    pub fn unknown(agents_dir: &Path, pinned: Option<&str>, existing: Option<&Path>) -> Self {
        let name = pinned.unwrap_or("<name>");
        Self {
            id: "unknown".to_string(),
            agent: None,
            config_hint: existing
                .map(Path::to_path_buf)
                .unwrap_or_else(|| agents_dir.join(format!("{name}.toml"))),
            pinned: pinned.map(str::to_string),
            operator: false,
        }
    }

    /// The local operator identity used by direct `Server::call` (the user's own CLI/TUI is not
    /// grant-limited, §19.2).
    pub fn operator() -> Self {
        Self {
            id: "operator".to_string(),
            agent: None,
            config_hint: PathBuf::new(),
            pinned: None,
            operator: true,
        }
    }

    /// Whether this identity is the unknown default-deny agent.
    pub fn is_unknown(&self) -> bool {
        self.id == "unknown"
    }

    /// Whether writes are allowed (inside roots) for this identity.
    pub fn write_granted(&self) -> bool {
        self.operator || self.agent.as_ref().is_some_and(|agent| agent.write)
    }

    /// Whether any exec binary is allowed at all.
    pub fn exec_granted(&self) -> bool {
        self.operator
            || self.agent.as_ref().is_some_and(|agent| {
                agent
                    .exec
                    .as_ref()
                    .is_some_and(|exec| !exec.allow.is_empty())
            })
    }

    /// Whether a specific binary is allowed by `exec.allow`.
    pub fn exec_allows(&self, binary: &str) -> bool {
        if self.operator {
            return true;
        }
        self.agent.as_ref().is_some_and(|agent| {
            agent
                .exec
                .as_ref()
                .is_some_and(|exec| exec.allow.iter().any(|allowed| allowed == binary))
        })
    }

    /// Whether a filesystem target is inside one of the agent roots (symlink-safe).
    pub fn target_allowed(&self, target: &Path) -> bool {
        if self.operator {
            return true;
        }
        let Some(agent) = &self.agent else {
            return false;
        };
        let Some(target) = canonicalize_lenient(target) else {
            return false;
        };
        agent
            .roots
            .iter()
            .any(|root| canonicalize_lenient(root).is_some_and(|root| target.starts_with(&root)))
    }

    /// Whether a cell path is readable: under `fn.*`, or its filesystem target is inside roots.
    pub fn cell_path_allowed(&self, cell_path_text: &str, home: &Path) -> bool {
        if self.operator {
            return true;
        }
        let Ok(path) = parse_path(cell_path_text) else {
            return false;
        };
        if path.root == "fn" {
            return true;
        }
        let Some(target) = cell_path_target(&path, home) else {
            return false;
        };
        self.target_allowed(&target)
    }
}

/// Expand a leading `~` using `home`.
pub(crate) fn expand_tilde(text: &str, home: &Path) -> PathBuf {
    if text == "~" {
        return home.to_path_buf();
    }
    if let Some(rest) = text.strip_prefix("~/") {
        return home.join(rest);
    }
    PathBuf::from(text)
}

/// Resolve the config root: `CODEX_CONFIG_HOME`, else `$XDG_CONFIG_HOME/codex`, else
/// `~/.config/codex` (the T113 rule).
pub fn config_root_from_env() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("CODEX_CONFIG_HOME")
        && !value.is_empty()
    {
        return Some(PathBuf::from(value));
    }
    if let Some(value) = std::env::var_os("XDG_CONFIG_HOME")
        && !value.is_empty()
    {
        return Some(PathBuf::from(value).join("codex"));
    }
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".config").join("codex"))
}

/// Load one agent file strictly (missing/malformed/id mismatch are errors with the path).
pub fn load_agent_file(
    path: &Path,
    home: &Path,
    expected_id: Option<&str>,
) -> Result<AgentConfig, CodexError> {
    let bytes = fs::read(path).map_err(|error| {
        coded_path(
            ErrorCode::NotFound,
            format!("cannot read agent config `{}`: {error}", path.display()),
            path,
        )
    })?;
    let doc = TomlAdapter::new().parse(&bytes).map_err(|error| {
        coded_path(
            ErrorCode::Validation,
            format!("malformed agent config `{}`: {error}", path.display()),
            path,
        )
    })?;
    let root = doc.value();
    let id = match map_get(root, "id").and_then(as_str) {
        Some(id) if !id.is_empty() => id.to_string(),
        _ => {
            return Err(coded_path(
                ErrorCode::Validation,
                format!("agent config `{}` has no string `id`", path.display()),
                path,
            ));
        }
    };
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("");
    if id != stem {
        return Err(coded_path(
            ErrorCode::Validation,
            format!(
                "agent id `{id}` does not match its file name `{}`",
                path.display()
            ),
            path,
        ));
    }
    if let Some(expected) = expected_id
        && id != expected
    {
        return Err(coded_path(
            ErrorCode::Validation,
            format!(
                "agent id `{id}` does not match the requested agent `{expected}` in `{}`",
                path.display()
            ),
            path,
        ));
    }
    let token_text = map_get(root, "token_file")
        .and_then(as_str)
        .ok_or_else(|| {
            coded_path(
                ErrorCode::Validation,
                format!(
                    "agent config `{}` has no string `token_file`",
                    path.display()
                ),
                path,
            )
        })?;
    let mut token_file = expand_tilde(token_text, home);
    if token_file.is_relative() {
        token_file = path
            .parent()
            .map(|parent| parent.join(&token_file))
            .unwrap_or(token_file);
    }
    let mut roots = Vec::new();
    if let Some(value) = map_get(root, "roots") {
        let Some(items) = value.as_list() else {
            return Err(config_error(path, "`roots` must be an array of strings"));
        };
        for item in items {
            let Some(text) = as_str(item) else {
                return Err(config_error(path, "`roots` must be an array of strings"));
            };
            roots.push(expand_tilde(text, home));
        }
    }
    let write = optional_bool(root, "write", false, path)?;
    let network = optional_bool(root, "network", false, path)?;
    let confirm = match map_get(root, "confirm").and_then(as_str) {
        None => ConfirmPolicy::Always,
        Some("never") => ConfirmPolicy::Never,
        Some("outside_roots") => ConfirmPolicy::OutsideRoots,
        Some("always") => ConfirmPolicy::Always,
        Some(other) => {
            return Err(config_error(
                path,
                &format!("unsupported `confirm` policy `{other}`"),
            ));
        }
    };
    let exec = parse_exec(root, path)?;
    Ok(AgentConfig {
        id,
        token_file,
        roots,
        write,
        exec,
        network,
        confirm,
        path: path.to_path_buf(),
    })
}

fn parse_exec(root: &DataValue, path: &Path) -> Result<Option<ExecGrant>, CodexError> {
    let Some(value) = map_get(root, "exec") else {
        return Ok(None);
    };
    if matches!(value, DataValue::Bool(false) | DataValue::Null) {
        return Ok(None);
    }
    let DataValue::Map(_) = value else {
        return Err(config_error(path, "`exec` must be a table or false"));
    };
    let mut allow = Vec::new();
    if let Some(value) = map_get(value, "allow") {
        let Some(items) = value.as_list() else {
            return Err(config_error(
                path,
                "`exec.allow` must be an array of strings",
            ));
        };
        for item in items {
            let Some(name) = as_str(item) else {
                return Err(config_error(
                    path,
                    "`exec.allow` must be an array of strings",
                ));
            };
            allow.push(name.to_string());
        }
    }
    let max_output = match map_get(value, "max_output") {
        None => DEFAULT_MAX_OUTPUT.to_string(),
        Some(DataValue::Str(text)) if !text.is_empty() => {
            if parse_byte_size(text).is_none() {
                return Err(config_error(
                    path,
                    &format!("`exec.max_output` has an invalid size `{text}`"),
                ));
            }
            text.clone()
        }
        Some(_) => {
            return Err(config_error(
                path,
                "`exec.max_output` must be a size string",
            ));
        }
    };
    let timeout_ms = match map_get(value, "timeout_ms") {
        None => DEFAULT_TIMEOUT_MS,
        Some(DataValue::Int(value)) if *value > 0 => *value as u64,
        Some(_) => {
            return Err(config_error(
                path,
                "`exec.timeout_ms` must be a positive integer",
            ));
        }
    };
    Ok(Some(ExecGrant {
        allow,
        max_output,
        timeout_ms,
    }))
}

fn optional_bool(
    root: &DataValue,
    key: &str,
    default: bool,
    path: &Path,
) -> Result<bool, CodexError> {
    match map_get(root, key) {
        None => Ok(default),
        Some(DataValue::Bool(value)) => Ok(*value),
        Some(_) => Err(config_error(path, &format!("`{key}` must be a boolean"))),
    }
}

fn config_error(path: &Path, message: &str) -> CodexError {
    coded_path(
        ErrorCode::Validation,
        format!("malformed agent config `{}`: {message}", path.display()),
        path,
    )
}

fn coded(code: ErrorCode, message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(code, message))
}

fn coded_path(code: ErrorCode, message: impl Into<String>, path: &Path) -> CodexError {
    CodexError::Coded(ErrorPayload::new(code, message).with_path(path.display().to_string()))
}

fn map_get<'a>(value: &'a DataValue, key: &str) -> Option<&'a DataValue> {
    match value {
        DataValue::Map(map) => map.get(key),
        _ => None,
    }
}

fn as_str(value: &DataValue) -> Option<&str> {
    match value {
        DataValue::Str(text) => Some(text.as_str()),
        _ => None,
    }
}

trait ValueExt {
    fn as_list(&self) -> Option<&[DataValue]>;
}
impl ValueExt for DataValue {
    fn as_list(&self) -> Option<&[DataValue]> {
        match self {
            DataValue::List(items) => Some(items.as_slice()),
            _ => None,
        }
    }
}

/// Load every `*.toml` agent config in the agents directory, sorted by file name. A missing
/// directory is an empty list; malformed or mismatched files are errors naming the path.
pub fn list_agents(config_root: &Path, home: &Path) -> Result<Vec<AgentConfig>, CodexError> {
    let dir = agents_dir(config_root);
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(coded_path(
                ErrorCode::Validation,
                format!("cannot read agents directory `{}`: {error}", dir.display()),
                &dir,
            ));
        }
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"))
        })
        .collect();
    files.sort();
    let mut agents = Vec::new();
    for file in files {
        agents.push(load_agent_file(&file, home, None)?);
    }
    Ok(agents)
}

/// The agents directory under a config root.
pub fn agents_dir(config_root: &Path) -> PathBuf {
    config_root.join("agents")
}

/// Resolve an identity from an optional token and `--agent` pin.
pub fn resolve_identity(
    config_root: &Path,
    home: &Path,
    token: Option<&str>,
    pinned: Option<&str>,
) -> Result<Identity, CodexError> {
    let dir = agents_dir(config_root);
    let token_bytes = token.and_then(decode_hex32);
    if let Some(id) = pinned {
        let path = dir.join(format!("{id}.toml"));
        if !path.is_file() {
            return Ok(Identity::unknown(&dir, Some(id), None));
        }
        let agent = load_agent_file(&path, home, Some(id))?;
        if token_bytes.is_some() && token_matches(&agent, token_bytes.as_ref()) {
            return Ok(Identity {
                id: agent.id.clone(),
                config_hint: agent.path.clone(),
                agent: Some(agent),
                pinned: Some(id.to_string()),
                operator: false,
            });
        }
        return Ok(Identity::unknown(&dir, Some(id), Some(&path)));
    }
    if token_bytes.is_some() {
        let agents = list_agents(config_root, home)?;
        let mut matched: Option<AgentConfig> = None;
        for agent in &agents {
            let matches = token_matches(agent, token_bytes.as_ref());
            if matches && matched.is_none() {
                matched = Some(agent.clone());
            }
        }
        if let Some(agent) = matched {
            return Ok(Identity {
                id: agent.id.clone(),
                config_hint: agent.path.clone(),
                agent: Some(agent),
                pinned: None,
                operator: false,
            });
        }
    }
    Ok(Identity::unknown(&dir, None, None))
}

fn token_matches(agent: &AgentConfig, provided: Option<&[u8; 32]>) -> bool {
    let Some(provided) = provided else {
        return false;
    };
    let Ok(text) = fs::read_to_string(&agent.token_file) else {
        return false;
    };
    let Some(expected) = decode_hex32(text.trim()) else {
        return false;
    };
    constant_time_eq(provided, &expected)
}

fn constant_time_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for index in 0..32 {
        diff |= a[index] ^ b[index];
    }
    diff == 0
}

fn decode_hex32(text: &str) -> Option<[u8; 32]> {
    let bytes = text.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for index in 0..32 {
        let high = hex_nibble(bytes[index * 2])?;
        let low = hex_nibble(bytes[index * 2 + 1])?;
        out[index] = (high << 4) | low;
    }
    Some(out)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub(crate) fn parse_byte_size(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    let split = trimmed
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(trimmed.len());
    let number: u64 = trimmed[..split].parse().ok()?;
    let unit = trimmed[split..].trim().to_ascii_uppercase();
    let multiplier = match unit.as_str() {
        "" | "B" | "BYTE" | "BYTES" => 1,
        "KB" | "K" => 1024,
        "MB" | "M" => 1024 * 1024,
        "GB" | "G" => 1024 * 1024 * 1024,
        _ => return None,
    };
    number.checked_mul(multiplier)
}

/// A target for a cell path, for grant checks: config file path or fs target path.
fn cell_path_target(path: &codex_proto::CellPath, home: &Path) -> Option<PathBuf> {
    match path.root.as_str() {
        "config" => {
            let first = path.segments.first()?;
            let key = match &first.kind {
                codex_proto::SegmentKind::Key(key) => key,
                _ => return None,
            };
            let expanded = expand_tilde(key, home);
            Some(if expanded.is_absolute() {
                expanded
            } else {
                home.join(expanded)
            })
        }
        "fs" => {
            let mut current = PathBuf::from("/");
            for segment in &path.segments {
                match &segment.kind {
                    codex_proto::SegmentKind::Home => current = home.to_path_buf(),
                    codex_proto::SegmentKind::Key(key) => {
                        if key == "~" {
                            current = home.to_path_buf();
                        } else if let Some(rest) = key.strip_prefix("~/") {
                            current = home.join(rest);
                        } else if Path::new(key).is_absolute() {
                            current = PathBuf::from(key);
                        } else if !key.is_empty() && key != "." {
                            current.push(key);
                        }
                    }
                    _ => return None,
                }
            }
            Some(current)
        }
        _ => None,
    }
}

fn canonicalize_lenient(path: &Path) -> Option<PathBuf> {
    if let Ok(canonical) = fs::canonicalize(path) {
        return Some(canonical);
    }
    let mut missing = Vec::new();
    let mut current = path;
    loop {
        let parent = current.parent()?;
        if let Some(name) = current.file_name() {
            missing.push(name.to_os_string());
        }
        if let Ok(canonical) = fs::canonicalize(parent) {
            let mut result = canonical;
            for component in missing.iter().rev() {
                result.push(component);
            }
            return Some(result);
        }
        current = parent;
    }
}

/// Generate a 32-byte random token (hex) from `/dev/urandom`.
pub(crate) fn generate_token_hex() -> Result<String, CodexError> {
    let mut bytes = [0u8; 32];
    let mut file = fs::File::open("/dev/urandom").map_err(|error| {
        coded(
            ErrorCode::Unavailable,
            format!("cannot open /dev/urandom for a new agent token: {error}"),
        )
    })?;
    file.read_exact(&mut bytes).map_err(|error| {
        coded(
            ErrorCode::Unavailable,
            format!("cannot read /dev/urandom for a new agent token: {error}"),
        )
    })?;
    let mut out = String::with_capacity(64);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    Ok(out)
}

/// The result of `codex agents init <id>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitOutcome {
    /// The agent id.
    pub id: String,
    /// The config path.
    pub config_path: PathBuf,
    /// The token path.
    pub token_path: PathBuf,
    /// Whether the config was created now.
    pub config_created: bool,
    /// Whether the token was created now.
    pub token_created: bool,
}

/// Initialize an agent config skeleton and token without overwriting an existing token.
pub fn init_agent(config_root: &Path, _home: &Path, id: &str) -> Result<InitOutcome, CodexError> {
    if id.is_empty() || id == "." || id == ".." || id.contains('/') || id.contains('\\') {
        return Err(coded(
            ErrorCode::Validation,
            format!("invalid agent id `{id}`"),
        ));
    }
    let dir = agents_dir(config_root);
    ensure_private_dir(&dir)?;
    let config_path = dir.join(format!("{id}.toml"));
    let token_path = dir.join(format!("{id}.token"));
    let mut token_created = false;
    if !token_path.exists() {
        let token = generate_token_hex()?;
        write_private_file(&token_path, &format!("{token}\n"), true)?;
        token_created = true;
    }
    let mut config_created = false;
    if !config_path.exists() {
        let token_text = token_path.to_string_lossy().replace('\\', "\\\\");
        let body = format!(
            "# Codex agent `{id}` — default-deny skeleton (see §19.2)\nid = \"{id}\"\ntoken_file = \"{token_text}\"\nroots = []\nwrite = false\nexec = {{ allow = [], max_output = \"{DEFAULT_MAX_OUTPUT}\", timeout_ms = {DEFAULT_TIMEOUT_MS} }}\nnetwork = false\nconfirm = \"always\"\n"
        );
        write_private_file(&config_path, &body, false)?;
        config_created = true;
    }
    Ok(InitOutcome {
        id: id.to_string(),
        config_path,
        token_path,
        config_created,
        token_created,
    })
}

fn ensure_private_dir(dir: &Path) -> Result<(), CodexError> {
    fs::create_dir_all(dir).map_err(|error| {
        coded(
            ErrorCode::Validation,
            format!(
                "cannot create agents directory `{}`: {error}",
                dir.display()
            ),
        )
    })?;
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    Ok(())
}

fn write_private_file(path: &Path, contents: &str, create_new: bool) -> Result<(), CodexError> {
    let mut options = fs::OpenOptions::new();
    options
        .write(true)
        .create_new(create_new)
        .create(!create_new);
    if !create_new {
        options.truncate(true);
    }
    options.mode(0o600);
    let mut file = options.open(path).map_err(|error| {
        coded_path(
            ErrorCode::Validation,
            format!("cannot write `{}`: {error}", path.display()),
            path,
        )
    })?;
    use std::io::Write;
    file.write_all(contents.as_bytes()).map_err(|error| {
        coded(
            ErrorCode::Validation,
            format!("cannot write `{}`: {error}", path.display()),
        )
    })?;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    Ok(())
}

/// JSON summary for `codex agents list --json` (never includes the token value).
pub fn agent_list_json(agent: &AgentConfig) -> Value {
    json!({
        "id": agent.id,
        "token_file": agent.token_file.display().to_string(),
        "roots": agent.roots.iter().map(|root| root.display().to_string()).collect::<Vec<_>>(),
        "write": agent.write,
        "confirm": agent.confirm.as_str(),
        "network": agent.network,
        "config_path": agent.path.display().to_string(),
    })
}
