//! Integration tests for `codex-net` — parsers and the `net` resolver cells.

use codex_graph::Resolver;
use codex_net::{
    IfaceInfo, ListenEntry, NetResolver, NetSnapshot, PublicAddr, PublicProbeConfig,
    parse_ifconfig, parse_ip_route_json, parse_lsof_listeners, parse_netstat_ib,
    parse_netstat_routes, parse_resolv_conf, parse_scutil_dns, parse_ss_listeners, probe_public,
};
use codex_proto::Facet;

const LSOF_SAMPLE: &str = "COMMAND     PID USER   FD   TYPE             DEVICE SIZE/OFF NODE NAME
rapportd    541  mds   11u  IPv4 0x80b1d8427ad839aa      0t0  TCP *:49152 (LISTEN)
caddy       892  mds    8u  IPv4 0xff9c52f5237e878f      0t0  TCP 127.0.0.1:2019 (LISTEN)
";

const IFOCNFIG_SAMPLE: &str =
    "en0: flags=8863<UP,BROADCAST,SMART,RUNNING,SIMPLEX,MULTICAST> mtu 1500
\tether 02:00:00:00:00:00
\tinet6 fe80::45d:7cce:d3ab:c27b%en0 prefixlen 64 secured scopeid 0xa
\tinet 10.0.1.5 netmask 0xffffff00 broadcast 10.0.1.255
\tstatus: active
lo0: flags=8049<UP,LOOPBACK,RUNNING,MULTICAST> mtu 16384
\tinet 127.0.0.1 netmask 0xff000000
";

const NETSTAT_SAMPLE: &str = "Routing tables

Internet:
Destination        Gateway            Flags               Netif Expire
default            10.0.1.1           UGScg                 en0
10.0.1/24          link#10            UCS                   en0      !
";

const SCUTIL_SAMPLE: &str = "DNS configuration

resolver #1
  search domain[0] : monads.io
  nameserver[0] : 2001:2042:281e:8100::1
  nameserver[1] : 10.0.1.1
  if_index : 10 (en0)

resolver #2
  domain   : local
";

const SS_SAMPLE: &str = "State  Recv-Q Send-Q Local Address:Port Peer Address:Port Process
LISTEN 0      4096         127.0.0.1:2019      0.0.0.0:*    users:((\"caddy\",pid=892,fd=8))
LISTEN 0      4096                 *:80              *:*    users:((\"nginx\",pid=1234,fd=5))
";

#[test]
fn lsof_listeners_are_parsed() {
    let entries = parse_lsof_listeners(LSOF_SAMPLE);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].proc, "rapportd");
    assert_eq!(entries[0].proto, "tcp");
    assert_eq!(entries[0].addr, "*");
    assert_eq!(entries[0].port, 49152);
    assert_eq!(entries[0].pid, Some(541));
    assert_eq!(entries[1].addr, "127.0.0.1");
    assert_eq!(entries[1].port, 2019);
}

#[test]
fn ss_listeners_are_parsed() {
    let entries = parse_ss_listeners(SS_SAMPLE);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].proto, "tcp");
    assert_eq!(entries[0].addr, "127.0.0.1");
    assert_eq!(entries[0].port, 2019);
    assert_eq!(entries[0].pid, Some(892));
    assert_eq!(entries[0].proc, "caddy");
    assert_eq!(entries[1].port, 80);
    assert_eq!(entries[1].addr, "*");
}

#[test]
fn ifconfig_interfaces_are_parsed() {
    let interfaces = parse_ifconfig(IFOCNFIG_SAMPLE);
    assert_eq!(interfaces.len(), 2);
    let en0 = &interfaces[0];
    assert_eq!(en0.name, "en0");
    assert_eq!(en0.addr.as_deref(), Some("10.0.1.5"));
    assert_eq!(en0.addr6.as_deref(), Some("fe80::45d:7cce:d3ab:c27b"));
    assert_eq!(en0.mac.as_deref(), Some("02:00:00:00:00:00"));
    assert_eq!(en0.mtu, Some(1500));
    assert_eq!(en0.state.as_deref(), Some("active"));
    assert_eq!(interfaces[1].name, "lo0");
    assert_eq!(interfaces[1].addr.as_deref(), Some("127.0.0.1"));
}

#[test]
fn routes_are_parsed_from_netstat_and_ip_json() {
    let routes = parse_netstat_routes(NETSTAT_SAMPLE);
    let default = routes
        .iter()
        .find(|route| route.is_default())
        .expect("default");
    assert_eq!(default.gateway, "10.0.1.1");
    assert_eq!(default.interface, "en0");
    assert!(routes.iter().any(|route| route.destination == "10.0.1/24"));

    let json = r#"[{"dst":"default","gateway":"10.0.1.1","dev":"en0"},{"dst":"10.0.1.0/24","dev":"en0","scope":"link"}]"#;
    let parsed = parse_ip_route_json(json);
    assert_eq!(parsed.len(), 2);
    assert!(parsed[0].is_default());
    assert_eq!(parsed[0].gateway, "10.0.1.1");
}

#[test]
fn dns_is_parsed_from_scutil_and_resolv_conf() {
    let dns = parse_scutil_dns(SCUTIL_SAMPLE);
    assert!(dns.servers.contains(&"10.0.1.1".to_string()));
    assert!(dns.servers.contains(&"2001:2042:281e:8100::1".to_string()));
    assert_eq!(dns.search, vec!["monads.io".to_string()]);
    assert_eq!(dns.resolvers.len(), 2);

    let resolv = parse_resolv_conf("nameserver 1.1.1.1\nsearch example.org\ndomain local\n");
    assert_eq!(resolv.servers, vec!["1.1.1.1".to_string()]);
    assert_eq!(resolv.search, vec!["example.org".to_string()]);
}

#[test]
fn netstat_ib_counters_are_parsed() {
    let text = "Name       Mtu   Network       Address            Ipkts Ierrs     Ibytes    Opkts Oerrs     Obytes  Coll\nlo0        16384 <Link#1>                      23388942     0 8441703925 23388942     0 8441703925     0\n";
    let links = parse_netstat_ib(text);
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].dev, "lo0");
    assert_eq!(links[0].rx, 8441703925);
    assert_eq!(links[0].tx, 8441703925);
}

fn snapshot(partial: bool) -> NetSnapshot {
    NetSnapshot {
        host: "host.example".to_string(),
        interfaces: vec![IfaceInfo {
            name: "en0".to_string(),
            addr: Some("10.0.1.5".to_string()),
            addr6: None,
            mac: Some("02:00:00:00:00:00".to_string()),
            mtu: Some(1500),
            state: Some("active".to_string()),
        }],
        links: Vec::new(),
        routes: Vec::new(),
        dns: Default::default(),
        listeners: vec![ListenEntry {
            proto: "tcp".to_string(),
            addr: "127.0.0.1".to_string(),
            port: 2019,
            pid: Some(892),
            proc: "caddy".to_string(),
        }],
        listeners_partial: partial,
        conns: Vec::new(),
        proxy: Default::default(),
        neigh: Vec::new(),
        root: !partial,
        public: PublicAddr::Off,
    }
}

#[test]
fn port_listen_is_marked_partial_unprivileged() {
    let resolver = NetResolver::from_snapshot(&snapshot(true));
    let path = "net.port.listen".parse().expect("path");
    let cell = resolver.resolve(&path).expect("resolve");
    let status = cell.facet_value(Facet::Status).and_then(|v| v.as_str());
    assert_eq!(status, Some("partial"));
    let desc = cell
        .facet_value(Facet::Desc)
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(desc.contains("partial"), "{desc}");
    // the socket list is present
    let json = cell.value.to_json();
    assert_eq!(json.as_array().map(|a| a.len()), Some(1));
    assert_eq!(json[0]["proc"], "caddy");
    assert_eq!(json[0]["port"], 2019);
}

#[test]
fn port_listen_is_not_partial_when_root() {
    let resolver = NetResolver::from_snapshot(&snapshot(false));
    let path = "net.port.listen".parse().expect("path");
    let cell = resolver.resolve(&path).expect("resolve");
    assert!(cell.facet_value(Facet::Status).is_none());
}

#[test]
fn iface_and_tree_resolve_through_the_resolver() {
    let resolver = NetResolver::from_snapshot(&snapshot(true));
    assert_eq!(resolver.domain(), "net");
    let iface = resolver
        .resolve(&"net.iface.en0".parse().expect("path"))
        .expect("resolve");
    let value = iface.value.to_json();
    assert_eq!(value["addr"], "10.0.1.5");
    assert_eq!(value["mtu"], 1500);

    let children = resolver
        .children(&"net".parse().expect("path"))
        .expect("children");
    let names: Vec<String> = children.iter().map(|cell| cell.path.to_string()).collect();
    assert!(names.iter().any(|name| name == "net.host"));

    let missing = resolver
        .resolve(&"net.iface.nope".parse().expect("path"))
        .expect_err("missing");
    assert!(format!("{missing}").contains("net.iface"));
}

#[test]
fn public_probe_is_off_by_default_and_root_only_cells_mark_unprivileged() {
    let resolver = NetResolver::from_snapshot(&snapshot(true));
    let public = resolver
        .resolve(&"net.addr.public".parse().expect("path"))
        .expect("resolve");
    // off: null with the reason, no probe (T184)
    assert!(public.value.is_null());
    assert_eq!(
        public.facet_value(Facet::Status).and_then(|v| v.as_str()),
        Some("off")
    );
    assert!(
        public
            .facet_value(Facet::Desc)
            .and_then(|v| v.as_str())
            .is_some_and(|desc| desc.contains("opt-in probe off")),
        "the reason names the opt-in"
    );
    let firewall = resolver
        .resolve(&"net.firewall".parse().expect("path"))
        .expect("resolve");
    assert_eq!(
        firewall.facet_value(Facet::Status).and_then(|v| v.as_str()),
        Some("unprivileged")
    );
}

/// A tiny loopback HTTP server: answers every connection with `body` and counts the hits.
fn spawn_probe_server(
    body: &'static str,
) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("addr");
    let hits = std::sync::Arc::new(AtomicUsize::new(0));
    let counter = std::sync::Arc::clone(&hits);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            counter.fetch_add(1, Ordering::SeqCst);
            let mut request = [0u8; 512];
            let _ = stream.read(&mut request);
            let response = format!("HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\n{body}\n");
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        }
    });
    (format!("http://{addr}/ip"), hits)
}

#[test]
fn the_public_probe_is_opt_in_cached_with_a_ttl_and_failures_are_a_reason() {
    use std::sync::atomic::Ordering;
    let dir = std::env::temp_dir().join(format!(
        "codex-net-probe-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let cache = dir.join("net/public_addr.json");
    let (url, hits) = spawn_probe_server("203.0.113.7");

    // off: no probe at all
    let off = PublicProbeConfig {
        enabled: false,
        url: url.clone(),
        ttl_secs: 300,
        cache_path: Some(cache.clone()),
    };
    assert_eq!(probe_public(&off), PublicAddr::Off);
    assert_eq!(
        hits.load(Ordering::SeqCst),
        0,
        "no probe was made while off"
    );

    // opted in: probed once, cached, served from the cache within the TTL
    let on = PublicProbeConfig {
        enabled: true,
        url: url.clone(),
        ttl_secs: 300,
        cache_path: Some(cache.clone()),
    };
    let first = probe_public(&on);
    assert_eq!(
        first,
        PublicAddr::Probed {
            addr: "203.0.113.7".to_string()
        }
    );
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    let second = probe_public(&on);
    assert!(
        matches!(&second, PublicAddr::Cached { addr, .. } if addr == "203.0.113.7"),
        "the second read is cached: {second:?}"
    );
    assert_eq!(
        hits.load(Ordering::SeqCst),
        1,
        "no second probe within the TTL"
    );

    // TTL expiry re-probes
    let expired = PublicProbeConfig {
        ttl_secs: 0,
        ..on.clone()
    };
    let third = probe_public(&expired);
    assert!(
        matches!(third, PublicAddr::Probed { .. }),
        "the expired entry re-probes: {third:?}"
    );
    assert_eq!(hits.load(Ordering::SeqCst), 2);

    // a probe failure is a null plus the reason, never an error
    let dead = PublicProbeConfig {
        enabled: true,
        url: "http://127.0.0.1:1/ip".to_string(),
        ttl_secs: 0,
        cache_path: Some(dir.join("net/never.json")),
    };
    match probe_public(&dead) {
        PublicAddr::Failed(reason) => assert!(!reason.is_empty(), "the failure names its reason"),
        other => panic!("expected a failure, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_public_cell_carries_the_probed_value_cached_provenance_and_the_failure_reason() {
    let mut snapshot = snapshot(true);
    snapshot.public = PublicAddr::Probed {
        addr: "203.0.113.7".to_string(),
    };
    let resolver = NetResolver::from_snapshot(&snapshot);
    let cell = resolver
        .resolve(&"net.addr.public".parse().expect("path"))
        .expect("resolve");
    assert_eq!(cell.value.as_str(), Some("203.0.113.7"));
    assert_eq!(
        cell.facet_value(Facet::DescOrigin).and_then(|v| v.as_str()),
        Some("probe")
    );
    assert_eq!(
        cell.facet_value(Facet::Status).and_then(|v| v.as_str()),
        Some("ok")
    );
    snapshot.public = PublicAddr::Cached {
        addr: "203.0.113.7".to_string(),
        age_s: 12,
    };
    let resolver = NetResolver::from_snapshot(&snapshot);
    let cell = resolver
        .resolve(&"net.addr.public".parse().expect("path"))
        .expect("resolve");
    assert_eq!(
        cell.facet_value(Facet::DescOrigin).and_then(|v| v.as_str()),
        Some("cached"),
        "a cached value is marked in its provenance"
    );
    snapshot.public = PublicAddr::Failed("connection refused".to_string());
    let resolver = NetResolver::from_snapshot(&snapshot);
    let cell = resolver
        .resolve(&"net.addr.public".parse().expect("path"))
        .expect("resolve");
    assert!(cell.value.is_null());
    assert_eq!(
        cell.facet_value(Facet::Status).and_then(|v| v.as_str()),
        Some("probe-failed")
    );
    assert!(
        cell.facet_value(Facet::Desc)
            .and_then(|v| v.as_str())
            .is_some_and(|desc| desc.contains("connection refused"))
    );
}
