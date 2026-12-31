//! `net.addr.public` — the opt-in public-address probe (T184; §10.4, carried from M8.5).
//!
//! Off by default: the cell is null with the reason and no socket is opened. Opted in (config
//! `net.public_probe = true` or `CODEX_NET_PUBLIC_PROBE=1`), the probe fetches the external
//! address over plain HTTP once and caches it under the state dir (`net/public_addr.json`) for
//! a short TTL; a fresh cache entry is served (provenance marked cached) without a probe; a
//! failed probe is null with the reason, never an error.

use std::io::{Read, Write};
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The public address state of one snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PublicAddr {
    /// The probe is off (the default): no probe was made.
    #[default]
    Off,
    /// Served from the cache (age in seconds).
    Cached {
        /// The cached address.
        addr: String,
        /// The age of the cached entry in seconds.
        age_s: u64,
    },
    /// Probed now.
    Probed {
        /// The probed address.
        addr: String,
    },
    /// The probe ran and failed (the reason).
    Failed(String),
}

/// The probe configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicProbeConfig {
    /// Whether the probe is opted in (`net.public_probe = true`).
    pub enabled: bool,
    /// The probe URL (default `http://api.ipify.org`).
    pub url: String,
    /// The cache TTL in seconds (default 300).
    pub ttl_secs: u64,
    /// Where the cache lives (`<state>/net/public_addr.json`).
    pub cache_path: Option<PathBuf>,
}

impl PublicProbeConfig {
    /// The probe off.
    pub fn off() -> Self {
        Self {
            enabled: false,
            url: "http://api.ipify.org".to_string(),
            ttl_secs: 300,
            cache_path: None,
        }
    }

    /// The live configuration from the environment and the config file:
    /// `CODEX_NET_PUBLIC_PROBE=1` or `[net] public_probe = true`;
    /// `CODEX_NET_PUBLIC_PROBE_URL`; `CODEX_NET_PUBLIC_TTL_SECS`; cache under the state dir.
    pub fn from_env() -> Self {
        let mut config = Self::off();
        let env_flag = std::env::var("CODEX_NET_PUBLIC_PROBE")
            .map(|value| matches!(value.trim(), "1" | "true" | "yes" | "on"))
            .unwrap_or(false);
        config.enabled = env_flag || config_file_enables_probe();
        if let Ok(url) = std::env::var("CODEX_NET_PUBLIC_PROBE_URL")
            && !url.trim().is_empty()
        {
            config.url = url.trim().to_string();
        }
        if let Ok(ttl) = std::env::var("CODEX_NET_PUBLIC_TTL_SECS")
            && let Ok(ttl) = ttl.trim().parse::<u64>()
        {
            config.ttl_secs = ttl;
        }
        config.cache_path = state_dir().map(|dir| dir.join("net").join("public_addr.json"));
        config
    }
}

fn state_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("CODEX_STATE_DIR")
        && !dir.is_empty()
    {
        return Some(PathBuf::from(dir));
    }
    if let Ok(dir) = std::env::var("XDG_STATE_HOME")
        && !dir.is_empty()
    {
        return Some(PathBuf::from(dir).join("codex"));
    }
    std::env::var("HOME")
        .ok()
        .map(|home| PathBuf::from(home).join(".local/state/codex"))
}

fn config_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Ok(dir) = std::env::var("CODEX_CONFIG_HOME")
        && !dir.is_empty()
    {
        files.push(PathBuf::from(dir).join("config.toml"));
    }
    if let Ok(dir) = std::env::var("XDG_CONFIG_HOME")
        && !dir.is_empty()
    {
        files.push(PathBuf::from(dir).join("codex").join("config.toml"));
    }
    if let Ok(home) = std::env::var("HOME") {
        files.push(PathBuf::from(home).join(".config/codex/config.toml"));
    }
    files
}

/// Whether a config file sets `[net] public_probe = true`.
fn config_file_enables_probe() -> bool {
    for file in config_files() {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let mut in_net = false;
        for line in text.lines() {
            let line = line.trim();
            if let Some(section) = line.strip_prefix('[') {
                in_net = section.trim_end_matches(']').trim() == "net";
                continue;
            }
            if in_net
                && let Some((key, value)) = line.split_once('=')
                && key.trim() == "public_probe"
            {
                return matches!(value.trim(), "true" | "1");
            }
        }
    }
    false
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Run the probe under `config` (never errors; a failure is [`PublicAddr::Failed`]).
pub fn probe_public(config: &PublicProbeConfig) -> PublicAddr {
    if !config.enabled {
        return PublicAddr::Off;
    }
    if let Some(path) = &config.cache_path
        && let Some((addr, fetched_at)) = read_cache(path)
    {
        let age = now_secs().saturating_sub(fetched_at);
        if age < config.ttl_secs {
            return PublicAddr::Cached { addr, age_s: age };
        }
    }
    match fetch(&config.url) {
        Ok(addr) => {
            if let Some(path) = &config.cache_path {
                write_cache(path, &addr, now_secs());
            }
            PublicAddr::Probed { addr }
        }
        Err(reason) => PublicAddr::Failed(reason),
    }
}

fn read_cache(path: &PathBuf) -> Option<(String, u64)> {
    let text = std::fs::read_to_string(path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let addr = json.get("addr")?.as_str()?.to_string();
    let fetched_at = json.get("fetched_at")?.as_u64()?;
    Some((addr, fetched_at))
}

fn write_cache(path: &PathBuf, addr: &str, fetched_at: u64) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let json = serde_json::json!({"addr": addr, "fetched_at": fetched_at});
    let _ = std::fs::write(path, json.to_string());
}

/// Fetch the probe URL over plain HTTP and validate the body as an IP address.
fn fetch(url: &str) -> Result<String, String> {
    let rest = url.strip_prefix("http://").ok_or_else(|| {
        format!("probe url `{url}` is not http:// (only plain HTTP is supported)")
    })?;
    let (hostport, path) = match rest.split_once('/') {
        Some((host, tail)) => (host.to_string(), format!("/{tail}")),
        None => (rest.to_string(), "/".to_string()),
    };
    let target = if hostport.contains(':') {
        hostport.clone()
    } else {
        format!("{hostport}:80")
    };
    let socket = target
        .to_socket_addrs()
        .map_err(|error| format!("cannot resolve `{target}`: {error}"))?
        .next()
        .ok_or_else(|| format!("`{target}` resolved to no address"))?;
    let mut stream = TcpStream::connect_timeout(&socket, Duration::from_secs(2))
        .map_err(|error| format!("cannot connect to `{target}`: {error}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let request =
        format!("GET {path} HTTP/1.0\r\nHost: {hostport}\r\nUser-Agent: codex-net\r\n\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("cannot send the probe request: {error}"))?;
    let mut response = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                response.extend_from_slice(&chunk[..read]);
                if response.len() > 16 * 1024 {
                    break;
                }
            }
            Err(error) => return Err(format!("cannot read the probe response: {error}")),
        }
    }
    let text = String::from_utf8_lossy(&response);
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| "the probe response has no header/body split".to_string())?;
    let status_ok = head
        .lines()
        .next()
        .is_some_and(|line| line.contains(" 200"));
    if !status_ok {
        return Err(format!(
            "the probe answered {}",
            head.lines().next().unwrap_or("with no status line").trim()
        ));
    }
    let body = body.trim();
    if body.parse::<IpAddr>().is_err() {
        return Err(format!("the probe body `{body}` is not an IP address"));
    }
    Ok(body.to_string())
}
