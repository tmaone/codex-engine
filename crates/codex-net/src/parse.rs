//! Pure parsers for the `net` domain sources (§14.7): `ifconfig`, `lsof`, `ss`, `netstat`,
//! `ip -j route`, `scutil --dns`, `resolv.conf`, `netstat -ib`.
//!
//! Every parser takes the command's text and returns plain data; the resolver runs the
//! commands, the tests feed the text.

use serde::{Deserialize, Serialize};

/// One interface as reported by `ifconfig`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IfaceInfo {
    /// Interface name (`en0`, `lo0`).
    pub name: String,
    /// The IPv4 address when present.
    #[serde(default)]
    pub addr: Option<String>,
    /// The first IPv6 address when present.
    #[serde(default)]
    pub addr6: Option<String>,
    /// The MAC (`ether`) address when present.
    #[serde(default)]
    pub mac: Option<String>,
    /// MTU when present.
    #[serde(default)]
    pub mtu: Option<u64>,
    /// The state (`active`, `inactive`, from `status:`).
    #[serde(default)]
    pub state: Option<String>,
}

/// One listening socket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListenEntry {
    /// `tcp` or `udp`.
    pub proto: String,
    /// The bound address (`*`, `127.0.0.1`, `::`).
    pub addr: String,
    /// The bound port.
    pub port: u16,
    /// The owning pid when known.
    #[serde(default)]
    pub pid: Option<u32>,
    /// The owning process name.
    #[serde(default)]
    pub proc: String,
}

/// One routing-table entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteEntry {
    /// The destination (`default`, `10.0.1/24`).
    pub destination: String,
    /// The gateway (`10.0.1.1`, `link#10`).
    pub gateway: String,
    /// The interface (`en0`).
    pub interface: String,
}

impl RouteEntry {
    /// Whether this is the default route.
    pub fn is_default(&self) -> bool {
        self.destination == "default" || self.destination == "0.0.0.0/0"
    }
}

/// The DNS configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DnsInfo {
    /// Nameservers, in order.
    pub servers: Vec<String>,
    /// Search domains.
    pub search: Vec<String>,
    /// Resolver labels (`resolver #1`, `domain local`).
    pub resolvers: Vec<String>,
}

/// Interface byte counters from `netstat -ib`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkStats {
    /// Interface name.
    pub dev: String,
    /// Received bytes.
    pub rx: u64,
    /// Transmitted bytes.
    pub tx: u64,
    /// Input errors.
    pub errs: u64,
}

/// Parse `ifconfig -a` output into interfaces.
pub fn parse_ifconfig(text: &str) -> Vec<IfaceInfo> {
    let mut out: Vec<IfaceInfo> = Vec::new();
    let mut current: Option<IfaceInfo> = None;
    for line in text.lines() {
        if !line.starts_with(char::is_whitespace) && !line.trim().is_empty() {
            if let Some(iface) = current.take() {
                out.push(iface);
            }
            let name = line
                .split(':')
                .next()
                .unwrap_or("")
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string();
            let mut iface = IfaceInfo {
                name,
                ..IfaceInfo::default()
            };
            if let Some(rest) = line.split("mtu ").nth(1) {
                iface.mtu = rest.split_whitespace().next().and_then(|n| n.parse().ok());
            }
            current = Some(iface);
            continue;
        }
        let Some(iface) = current.as_mut() else {
            continue;
        };
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        match parts.next() {
            Some("ether") => {
                if iface.mac.is_none() {
                    iface.mac = parts.next().map(str::to_string);
                }
            }
            Some("inet") => {
                if iface.addr.is_none() {
                    iface.addr = parts.next().map(str::to_string);
                }
            }
            Some("inet6") => {
                if iface.addr6.is_none() {
                    iface.addr6 = parts
                        .next()
                        .map(|addr| addr.split('%').next().unwrap_or(addr).to_string());
                }
            }
            Some("status:") => {
                iface.state = parts.next().map(str::to_string);
            }
            _ => {}
        }
    }
    if let Some(iface) = current {
        out.push(iface);
    }
    out
}

/// Parse `lsof -nP -iTCP -sTCP:LISTEN` output (macOS primary source for listeners).
///
/// Rows look like `caddy   892 mds 8u IPv4 0xff9c... 0t0 TCP 127.0.0.1:2019 (LISTEN)`.
pub fn parse_lsof_listeners(text: &str) -> Vec<ListenEntry> {
    let mut out = Vec::new();
    for line in text.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.is_empty() || tokens[0] == "COMMAND" {
            continue;
        }
        if tokens.len() < 9 {
            continue;
        }
        let command = tokens[0].to_string();
        let pid = tokens[1].parse::<u32>().ok();
        // The name column is the token just before an optional `(LISTEN)`.
        let name_index = if tokens.last().is_some_and(|t| t.starts_with('(')) {
            tokens.len() - 2
        } else {
            tokens.len() - 1
        };
        let name = tokens[name_index];
        let Some((addr, port)) = name.rsplit_once(':') else {
            continue;
        };
        let port = port.parse::<u16>().unwrap_or(0);
        let proto = tokens
            .iter()
            .position(|t| *t == "TCP" || *t == "UDP")
            .map(|i| tokens[i].to_ascii_lowercase())
            .unwrap_or_else(|| "tcp".to_string());
        out.push(ListenEntry {
            proto,
            addr: addr.trim_matches(|c| c == '[' || c == ']').to_string(),
            port,
            pid,
            proc: command,
        });
    }
    out
}

/// Parse `ss -ltnup` output (Linux listener source).
///
/// Both shapes are accepted: with the netid column (`tcp LISTEN 0 4096 addr:port …`, from
/// `ss -ltnup`) and without (`LISTEN 0 4096 addr:port …`, from `ss -ltnp`).
pub fn parse_ss_listeners(text: &str) -> Vec<ListenEntry> {
    let mut out = Vec::new();
    for line in text.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(first) = tokens.first() else {
            continue;
        };
        let (proto, offset) = if matches!(*first, "tcp" | "udp" | "tcp6" | "udp6") {
            (first.trim_end_matches('6').to_string(), 1)
        } else if matches!(*first, "LISTEN" | "UNCONN" | "ESTAB") {
            ("tcp".to_string(), 0)
        } else {
            continue;
        };
        if tokens.len() < offset + 4 {
            continue;
        }
        if !matches!(tokens[offset], "LISTEN" | "UNCONN" | "ESTAB") {
            continue;
        }
        let address = tokens[offset + 3];
        let Some((addr, port)) = address.rsplit_once(':') else {
            continue;
        };
        let port = port.parse::<u16>().unwrap_or(0);
        let pid = line
            .split_once("pid=")
            .and_then(|(_, rest)| rest.split(|c: char| !c.is_ascii_digit()).next())
            .and_then(|digits| digits.parse::<u32>().ok());
        let proc = line
            .split_once("((\"")
            .and_then(|(_, rest)| rest.split('"').next())
            .unwrap_or("")
            .to_string();
        out.push(ListenEntry {
            proto,
            addr: addr.trim_matches(|c| c == '[' || c == ']').to_string(),
            port,
            pid,
            proc,
        });
    }
    out
}

/// Parse `netstat -rn -f inet` output into routing entries.
pub fn parse_netstat_routes(text: &str) -> Vec<RouteEntry> {
    let mut out = Vec::new();
    for line in text.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 4 {
            continue;
        }
        if tokens[0] == "Destination" || tokens[0] == "Routing" || tokens[0] == "Internet:" {
            continue;
        }
        // Destination Gateway Flags Netif [Expire]
        let destination = tokens[0];
        let gateway = tokens[1];
        if gateway.starts_with("link#")
            || gateway.parse::<std::net::IpAddr>().is_ok()
            || destination == "default"
        {
            out.push(RouteEntry {
                destination: destination.to_string(),
                gateway: gateway.to_string(),
                interface: tokens[3].to_string(),
            });
        }
    }
    out
}

/// Parse `ip -j route` JSON into routing entries (Linux JSON source).
pub fn parse_ip_route_json(text: &str) -> Vec<RouteEntry> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let Some(array) = value.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in array {
        let destination = entry
            .get("dst")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let gateway = entry
            .get("gateway")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let interface = entry
            .get("dev")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if !destination.is_empty() {
            out.push(RouteEntry {
                destination,
                gateway,
                interface,
            });
        }
    }
    out
}

/// Parse `scutil --dns` output (macOS DNS configuration).
pub fn parse_scutil_dns(text: &str) -> DnsInfo {
    let mut info = DnsInfo::default();
    let mut current_resolver: Option<String> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("resolver #") {
            if let Some(label) = current_resolver.take() {
                info.resolvers.push(label);
            }
            current_resolver = Some(trimmed.to_string());
            continue;
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            let key = key.trim();
            let value = value.trim().to_string();
            if key.starts_with("nameserver[") {
                if !info.servers.contains(&value) {
                    info.servers.push(value);
                }
            } else if key.starts_with("search domain[") && !info.search.contains(&value) {
                info.search.push(value);
            }
        }
    }
    if let Some(label) = current_resolver {
        info.resolvers.push(label);
    }
    info
}

/// Parse `/etc/resolv.conf` (Linux DNS configuration).
pub fn parse_resolv_conf(text: &str) -> DnsInfo {
    let mut info = DnsInfo::default();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("nameserver") => {
                if let Some(server) = parts.next() {
                    info.servers.push(server.to_string());
                }
            }
            Some("search") => {
                info.search.extend(parts.map(str::to_string));
            }
            _ => {}
        }
    }
    info
}

/// Parse `netstat -ib` output into interface byte counters (macOS).
pub fn parse_netstat_ib(text: &str) -> Vec<LinkStats> {
    let mut out = Vec::new();
    for line in text.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 10 || tokens[0] == "Name" {
            continue;
        }
        if !tokens[2].starts_with("<Link") {
            continue;
        }
        let dev = tokens[0].to_string();
        if out.iter().any(|entry: &LinkStats| entry.dev == dev) {
            continue;
        }
        let rx = tokens.get(5).and_then(|v| v.parse().ok()).unwrap_or(0);
        let errs = tokens.get(4).and_then(|v| v.parse().ok()).unwrap_or(0u64)
            + tokens.get(7).and_then(|v| v.parse().ok()).unwrap_or(0u64);
        let tx = tokens.get(8).and_then(|v| v.parse().ok()).unwrap_or(0);
        out.push(LinkStats { dev, rx, tx, errs });
    }
    out
}
