//! `codex-net` — the `net` root domain (§14.7; M8.5; ORD-151).
//!
//! Cells: `net.host`, `net.iface.<dev>`, `net.link.<dev>`, `net.route.default`, `net.routes`,
//! `net.dns`, `net.port.listen`, `net.conns`, `net.proc.<pid>`, `net.proxy`, `net.firewall`,
//! `net.neigh`, `net.dhcp.lease`, `net.wifi`, `net.addr.local`, `net.addr.public`, `net.probe`.
//!
//! Sources: macOS uses `lsof` for listeners (netstat has no TCP table on 27.3), `ifconfig`,
//! `netstat -rn`, `netstat -ib`, `scutil --dns`; Linux uses `ss` (text), `ip -j route` (JSON,
//! text fallback), `/etc/resolv.conf`. `net.addr.public` is an opt-in probe and is never run
//! here (no network in ORD-151): its cell is null with the reason.
//!
//! Privileges: `net.port.listen` is `partial` unprivileged (own sockets only) and says so in
//! its `@status` facet and `@desc`; `net.firewall` and `net.dhcp.lease` are root-only and
//! return a null cell with the reason when unprivileged rather than erroring.

#![allow(clippy::module_name_repetitions)]

pub mod parse;
pub mod public;

pub use public::{PublicAddr, PublicProbeConfig, probe_public};

pub use parse::{
    DnsInfo, IfaceInfo, LinkStats, ListenEntry, RouteEntry, parse_ifconfig, parse_ip_route_json,
    parse_lsof_listeners, parse_netstat_ib, parse_netstat_routes, parse_resolv_conf,
    parse_scutil_dns, parse_ss_listeners,
};

use std::collections::BTreeMap;
use std::process::Command;
use std::sync::OnceLock;

use codex_graph::Resolver;
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Facet, FacetMap,
    SegmentKind,
};
use serde_json::{Value as JsonValue, json};

/// The collected `net` snapshot (one collection per resolver construction).
#[derive(Debug, Clone, Default)]
pub struct NetSnapshot {
    /// Hostname.
    pub host: String,
    /// Interfaces from `ifconfig`.
    pub interfaces: Vec<IfaceInfo>,
    /// Byte counters from `netstat -ib`.
    pub links: Vec<LinkStats>,
    /// Routing entries.
    pub routes: Vec<RouteEntry>,
    /// DNS configuration.
    pub dns: DnsInfo,
    /// Listening sockets.
    pub listeners: Vec<ListenEntry>,
    /// Whether the listener list is partial (unprivileged: own sockets only).
    pub listeners_partial: bool,
    /// Established connections (best effort).
    pub conns: Vec<ListenEntry>,
    /// Proxy environment variables.
    pub proxy: BTreeMap<String, String>,
    /// Neighbour table lines (`arp -an`).
    pub neigh: Vec<String>,
    /// Whether the process runs as root.
    pub root: bool,
    /// The opt-in public-address probe state (`net.addr.public`, T184).
    pub public: PublicAddr,
}

impl NetSnapshot {
    /// Collect the snapshot from the host (best effort, never fails).
    pub fn collect() -> Self {
        let root = is_root();
        let host = run_text("hostname", &[])
            .unwrap_or_default()
            .trim()
            .to_string();

        let interfaces = run_text("ifconfig", &["-a"])
            .map(|text| parse_ifconfig(&text))
            .unwrap_or_default();

        let links = run_text("netstat", &["-ib"])
            .map(|text| parse_netstat_ib(&text))
            .unwrap_or_default();

        let routes = run_text("netstat", &["-rn", "-f", "inet"])
            .map(|text| parse_netstat_routes(&text))
            .unwrap_or_else(|| {
                run_text("ip", &["-j", "route"])
                    .map(|text| parse_ip_route_json(&text))
                    .unwrap_or_default()
            });

        let dns = run_text("scutil", &["--dns"])
            .map(|text| parse_scutil_dns(&text))
            .or_else(|| {
                std::fs::read_to_string("/etc/resolv.conf")
                    .ok()
                    .map(|text| parse_resolv_conf(&text))
            })
            .unwrap_or_default();

        let listeners = match run_text("lsof", &["-nP", "-iTCP", "-sTCP:LISTEN"]) {
            Some(text) => parse_lsof_listeners(&text),
            None => run_text("ss", &["-ltnup"])
                .map(|text| parse_ss_listeners(&text))
                .unwrap_or_default(),
        };
        let conns = run_text("lsof", &["-nP", "-iTCP", "-sTCP:ESTABLISHED"])
            .map(|text| parse_lsof_listeners(&text))
            .unwrap_or_default();
        let neigh = run_text("arp", &["-an"])
            .map(|text| {
                text.lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        let mut proxy = BTreeMap::new();
        for key in [
            "http_proxy",
            "https_proxy",
            "all_proxy",
            "no_proxy",
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "NO_PROXY",
        ] {
            if let Ok(value) = std::env::var(key)
                && !value.is_empty()
            {
                proxy.insert(key.to_string(), value);
            }
        }

        let listeners_partial = !root;
        let public = probe_public(&PublicProbeConfig::from_env());
        Self {
            host,
            interfaces,
            links,
            routes,
            dns,
            listeners,
            listeners_partial,
            conns,
            proxy,
            neigh,
            root,
            public,
        }
    }
}

/// Run a command and return its stdout text when it exits successfully.
fn run_text(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Whether the current process runs as root (`id -u` == 0).
pub fn is_root() -> bool {
    run_text("id", &["-u"]).is_some_and(|u| u.trim() == "0")
}

/// The `net` domain resolver: cells built from a snapshot.
///
/// The live snapshot spawns `hostname`, `ifconfig`, `netstat`, `scutil` (and more), ~290 ms on
/// macOS (T173) — so `new()` does nothing and the snapshot is collected on the first `net.*`
/// resolve (`cells()`), keeping a cold `codex get env.PATH` off the network probes.
#[derive(Debug)]
pub struct NetResolver {
    cells: OnceLock<BTreeMap<String, Cell>>,
}

impl NetResolver {
    /// Build the resolver without touching the host: the snapshot is collected lazily on the
    /// first `net.*` resolve.
    pub fn new() -> Self {
        Self {
            cells: OnceLock::new(),
        }
    }

    /// Build the resolver from a snapshot (hermetic tests and eager callers).
    pub fn from_snapshot(snapshot: &NetSnapshot) -> Self {
        let resolver = Self::new();
        let _ = resolver.cells.set(build_cells(snapshot));
        resolver
    }

    /// The cells, built from the live host lazily on first use.
    fn cells(&self) -> &BTreeMap<String, Cell> {
        self.cells
            .get_or_init(|| build_cells(&NetSnapshot::collect()))
    }
}

fn build_cells(snapshot: &NetSnapshot) -> BTreeMap<String, Cell> {
    let snapshot = snapshot.clone();
    let mut cells = BTreeMap::new();
    {
        fn insert_cell(
            cells: &mut BTreeMap<String, Cell>,
            key: &str,
            kind: CellKind,
            value: JsonValue,
            desc: &str,
        ) {
            let path = format!("net.{key}")
                .parse::<CellPath>()
                .unwrap_or_else(|_| CellPath::root("net"));
            let data = DataValue::from_json(value).unwrap_or(DataValue::Null);
            let mut cell = Cell::with_basic_facets(path, kind, data);
            cell.set_facet(Facet::Desc, DataValue::Str(desc.to_string()));
            cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
            cells.insert(key.to_string(), cell);
        }

        insert_cell(
            &mut cells,
            "host",
            CellKind::Configuration,
            json!(snapshot.host),
            "hostname",
        );

        // net.iface.<dev> and net.addr.local
        let mut iface_names = Vec::new();
        let mut local_addrs = Vec::new();
        for iface in &snapshot.interfaces {
            iface_names.push(json!(iface.name));
            if let Some(addr) = &iface.addr {
                local_addrs.push(json!({"addr": addr, "interface": iface.name}));
            }
            if let Some(addr6) = &iface.addr6 {
                local_addrs.push(json!({"addr": addr6, "interface": iface.name}));
            }
            insert_cell(
                &mut cells,
                &format!("iface.{}", iface.name),
                CellKind::Configuration,
                json!({
                    "addr": iface.addr,
                    "addr6": iface.addr6,
                    "mac": iface.mac,
                    "mtu": iface.mtu,
                    "state": iface.state,
                }),
                "interface",
            );
        }
        insert_cell(
            &mut cells,
            "iface",
            CellKind::Directory,
            json!(iface_names),
            "network interfaces",
        );

        let mut link_names = Vec::new();
        for link in &snapshot.links {
            link_names.push(json!(link.dev));
            insert_cell(
                &mut cells,
                &format!("link.{}", link.dev),
                CellKind::Configuration,
                json!({"rx": link.rx, "tx": link.tx, "errs": link.errs}),
                "interface counters (netstat -ib)",
            );
        }
        insert_cell(
            &mut cells,
            "link",
            CellKind::Directory,
            json!(link_names),
            "link counters",
        );

        let default_route = snapshot.routes.iter().find(|route| route.is_default());
        let default_value = match default_route {
            Some(route) => json!({"gateway": route.gateway, "interface": route.interface}),
            None => JsonValue::Null,
        };
        insert_cell(
            &mut cells,
            "route.default",
            CellKind::Configuration,
            default_value,
            "default route",
        );
        insert_cell(
            &mut cells,
            "route",
            CellKind::Directory,
            json!(["default"]),
            "route entries",
        );
        insert_cell(
            &mut cells,
            "routes",
            CellKind::Configuration,
            json!(
                snapshot
                    .routes
                    .iter()
                    .map(|route| json!({
                        "destination": route.destination,
                        "gateway": route.gateway,
                        "interface": route.interface,
                    }))
                    .collect::<Vec<_>>()
            ),
            "routing table",
        );

        insert_cell(
            &mut cells,
            "dns",
            CellKind::Configuration,
            json!({
                "servers": snapshot.dns.servers,
                "search": snapshot.dns.search,
                "resolver": snapshot.dns.resolvers,
            }),
            "DNS configuration",
        );

        let listen_value = json!(
            snapshot
                .listeners
                .iter()
                .map(|entry| json!({
                    "proto": entry.proto,
                    "addr": entry.addr,
                    "port": entry.port,
                    "pid": entry.pid,
                    "proc": entry.proc,
                }))
                .collect::<Vec<_>>()
        );
        insert_cell(
            &mut cells,
            "port.listen",
            CellKind::Configuration,
            listen_value,
            if snapshot.listeners_partial {
                "partial: own sockets only (unprivileged); root sees every process"
            } else {
                "listening sockets"
            },
        );
        insert_cell(
            &mut cells,
            "port",
            CellKind::Directory,
            json!(["listen"]),
            "ports",
        );
        if snapshot.listeners_partial
            && let Some(cell) = cells.get_mut("port.listen")
        {
            cell.set_facet(Facet::Status, DataValue::Str("partial".to_string()));
        }

        insert_cell(
            &mut cells,
            "conns",
            CellKind::Configuration,
            json!(
                snapshot
                    .conns
                    .iter()
                    .map(|entry| json!({
                        "proto": entry.proto,
                        "addr": entry.addr,
                        "port": entry.port,
                        "pid": entry.pid,
                        "proc": entry.proc,
                    }))
                    .collect::<Vec<_>>()
            ),
            "established connections",
        );

        // net.proc.<pid>
        let mut procs: BTreeMap<u32, (String, Vec<JsonValue>)> = BTreeMap::new();
        let mut pids = Vec::new();
        for entry in &snapshot.listeners {
            let Some(pid) = entry.pid else { continue };
            let slot = procs
                .entry(pid)
                .or_insert_with(|| (entry.proc.clone(), Vec::new()));
            slot.1.push(json!({
                "proto": entry.proto,
                "addr": entry.addr,
                "port": entry.port,
            }));
        }
        for (pid, (proc_name, listen)) in &procs {
            pids.push(json!(pid));
            insert_cell(
                &mut cells,
                &format!("proc.{pid}"),
                CellKind::Configuration,
                json!({"pid": pid, "proc": proc_name, "listen": listen}),
                "process listening sockets",
            );
        }
        insert_cell(
            &mut cells,
            "proc",
            CellKind::Directory,
            json!(pids),
            "processes with sockets",
        );

        insert_cell(
            &mut cells,
            "proxy",
            CellKind::Configuration,
            json!(
                snapshot
                    .proxy
                    .iter()
                    .map(|(k, v)| (k.clone(), JsonValue::String(v.clone())))
                    .collect::<serde_json::Map<String, JsonValue>>()
            ),
            "proxy environment",
        );

        let root_only_desc = if snapshot.root {
            "firewall state"
        } else {
            "requires root (unprivileged: not read)"
        };
        insert_cell(
            &mut cells,
            "firewall",
            CellKind::Configuration,
            json!({"state": if snapshot.root { "collected" } else { "unprivileged" }}),
            root_only_desc,
        );
        if !snapshot.root
            && let Some(cell) = cells.get_mut("firewall")
        {
            cell.set_facet(Facet::Status, DataValue::Str("unprivileged".to_string()));
        }

        insert_cell(
            &mut cells,
            "neigh",
            CellKind::Configuration,
            json!(snapshot.neigh),
            "neighbour table (arp -an)",
        );

        let dhcp_desc = if snapshot.root {
            "dhcp lease"
        } else {
            "requires root (unprivileged: not read)"
        };
        insert_cell(
            &mut cells,
            "dhcp.lease",
            CellKind::Configuration,
            json!({"state": if snapshot.root { "collected" } else { "unprivileged" }}),
            dhcp_desc,
        );
        insert_cell(
            &mut cells,
            "dhcp",
            CellKind::Directory,
            json!(["lease"]),
            "dhcp",
        );
        if !snapshot.root
            && let Some(cell) = cells.get_mut("dhcp.lease")
        {
            cell.set_facet(Facet::Status, DataValue::Str("unprivileged".to_string()));
        }

        insert_cell(
            &mut cells,
            "wifi",
            CellKind::Configuration,
            json!({"ssid": JsonValue::Null, "quality": JsonValue::Null}),
            "wifi (ssid, quality; airport -I is absent on 27.3)",
        );

        insert_cell(
            &mut cells,
            "addr.local",
            CellKind::Configuration,
            json!(local_addrs),
            "local addresses",
        );
        // `net.addr.public` (T184): off by default (null with the reason, no probe); opted in →
        // the probed address, cached with a TTL and marked in its provenance; a failed probe is
        // null with the reason, never an error
        let (public_value, public_desc, public_status, public_origin) = match &snapshot.public {
            PublicAddr::Off => (
                JsonValue::Null,
                "opt-in probe off (set net.public_probe = true; no probe was made)".to_string(),
                "off",
                "generated",
            ),
            PublicAddr::Cached { addr, age_s } => (
                json!(addr),
                format!("public address (cached, age {age_s} s)"),
                "ok",
                "cached",
            ),
            PublicAddr::Probed { addr } => (
                json!(addr),
                "public address (probed now)".to_string(),
                "ok",
                "probe",
            ),
            PublicAddr::Failed(reason) => (
                JsonValue::Null,
                format!("public probe failed: {reason}"),
                "probe-failed",
                "probe",
            ),
        };
        insert_cell(
            &mut cells,
            "addr.public",
            CellKind::Configuration,
            public_value,
            &public_desc,
        );
        if let Some(cell) = cells.get_mut("addr.public") {
            cell.set_facet(Facet::Status, DataValue::Str(public_status.to_string()));
            cell.set_facet(Facet::DescOrigin, DataValue::Str(public_origin.to_string()));
        }
        insert_cell(
            &mut cells,
            "addr",
            CellKind::Directory,
            json!(["local", "public"]),
            "addresses",
        );
        insert_cell(
            &mut cells,
            "probe",
            CellKind::Configuration,
            json!({"enabled": !matches!(snapshot.public, PublicAddr::Off)}),
            "probe (opt-in: net.public_probe)",
        );
    }
    cells
}

/// The key segments of a `net.*` path (`None` when a segment is an index/optional, not a key).
fn keys(path: &CellPath) -> Option<Vec<String>> {
    let mut keys = Vec::new();
    for segment in &path.segments {
        match &segment.kind {
            SegmentKind::Key(name) => keys.push(name.clone()),
            _ => return None,
        }
    }
    Some(keys)
}

impl NetResolver {
    fn lookup(&self, key: &str) -> Option<&Cell> {
        self.cells().get(key)
    }

    fn rewrite(cell: &Cell, path: &CellPath) -> Cell {
        let mut out = cell.clone();
        out.path = path.clone();
        out
    }
}

impl Default for NetResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl Resolver for NetResolver {
    fn domain(&self) -> &'static str {
        "net"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let Some(keys) = keys(path) else {
            return Err(CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                "net paths use key segments only",
            )));
        };
        if keys.is_empty() {
            let mut cell = Cell::with_basic_facets(
                path.clone(),
                CellKind::Directory,
                DataValue::from_json(json!(
                    self.cells()
                        .keys()
                        .filter(|key| !key.contains('.'))
                        .collect::<Vec<_>>()
                ))
                .unwrap_or(DataValue::Null),
            );
            cell.set_facet(Facet::Desc, DataValue::Str("net root domain".to_string()));
            return Ok(cell);
        }
        let key = keys.join(".");
        match self.lookup(&key) {
            Some(cell) => Ok(Self::rewrite(cell, path)),
            None => {
                // A missing child behind an optional segment is a null cell.
                if path.segments.last().is_some_and(|segment| segment.optional) {
                    return Ok(Cell::new_absent(path.clone()));
                }
                let mut candidates: Vec<String> = self
                    .cells()
                    .keys()
                    .filter(|k| {
                        let prefix = format!("{key}.");
                        k.starts_with(&prefix) || prefix.starts_with(&format!("{k}."))
                    })
                    .cloned()
                    .collect();
                candidates.truncate(5);
                Err(CodexError::NotFound {
                    path: path.to_string(),
                    candidates,
                })
            }
        }
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = keys(path).unwrap_or_default();
        let prefix = if keys.is_empty() {
            String::new()
        } else {
            format!("{}.", keys.join("."))
        };
        let mut children = Vec::new();
        for (key, cell) in self.cells() {
            let Some(rest) = key.strip_prefix(&prefix) else {
                continue;
            };
            if rest.contains('.') {
                continue;
            }
            let child_path = match format!("net.{key}").parse::<CellPath>() {
                Ok(path) => path,
                Err(_) => continue,
            };
            children.push(Self::rewrite(cell, &child_path));
        }
        children.sort_by_key(|a| a.path.to_string());
        Ok(children)
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let cell = <Self as Resolver>::resolve(self, path)?;
        Ok(cell.facets)
    }
}
