//! The [`Graph`] — the domain registry, the routing from a cell path to its resolver, and the
//! epoch counter (§7.5, §7.12, §9.2 rule 1; R1, R14).

use std::collections::BTreeMap;
use std::path::PathBuf;

use codex_proto::{Cell, CellPath, CodexError, DataValue, Epoch, EpochClock, Facet, FacetMap};

use crate::bin::BinResolver;
use crate::comp::{CompResolver, MembershipIndex};
use crate::ctx::{CtxResolver, SessionStore};
use crate::env::EnvResolver;
use crate::fs::FsResolver;
use crate::host::Host;
use crate::mount::{Mount, absent_cell};
use crate::resolver::Resolver;
use crate::shell::ShellResolver;
use crate::switches::SwitchStore;

/// The root domains registered in the graph (§7.5 + C87-22 + §7.12 `lib` + SR-10 `user`).
///
/// `Graph::host()` mounts every one of them: `env`, `fs`, `bin`, `shell` with a provider here
/// and the rest absent (R1: they exist and report `@status = "absent"`, never an error).
pub const KNOWN_DOMAINS: [&str; 19] = [
    "sys",
    "env",
    "fs",
    "bin",
    "config",
    "shell",
    "pkg",
    "comp",
    "ctx",
    "fn",
    "jobs",
    "dev",
    "container",
    "net",
    "lib",
    "user",
    "session",
    "models",
    "srv",
];

/// The domains `Graph::host()` provides a resolver for (M0 plus the M2.5 `shell`, `comp` and
/// `ctx` domains).
pub const PROVIDED_DOMAINS: [&str; 9] = [
    "env", "fs", "bin", "shell", "comp", "ctx", "sys", "config", "session",
];

/// The graph: one [`Mount`] per registered domain and the [`EpochClock`] every cell is stamped
/// with.
#[derive(Debug)]
pub struct Graph {
    mounts: BTreeMap<String, Mount>,
    clock: EpochClock,
    membership: MembershipIndex,
    home: Option<PathBuf>,
    ctx_store: Option<SessionStore>,
    switch_store: Option<SwitchStore>,
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

impl Graph {
    /// An empty graph at epoch 0. Every root is `E_UNKNOWN_DOMAIN` until mounted.
    pub fn new() -> Self {
        Self {
            mounts: BTreeMap::new(),
            clock: EpochClock::new(),
            membership: MembershipIndex::default(),
            home: None,
            ctx_store: None,
            switch_store: None,
        }
    }

    /// The graph of this machine: `env`, `fs`, `bin`, `shell`, `comp` and `ctx` resolved from
    /// the process and the host; every other registered domain mounted absent (R1).
    pub fn host() -> Self {
        let timing = std::env::var_os("CODEX_STARTUP_TIMING").is_some();
        let started = std::time::Instant::now();
        let host = Host::process();
        if timing {
            eprintln!(
                "startup: {:>28} {:>6.1} ms",
                "Host::process",
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
        Self::with_host(host)
    }

    /// The graph built from an injected [`Host`] snapshot (hermetic tests and a caller holding
    /// its own host facts): `env` (with PATH layers), `fs` over `host.home`, `bin` over
    /// `host.env.PATH`, `shell`, `comp` and `ctx`; every other registered domain mounted absent
    /// (R1).
    pub fn with_host(host: Host) -> Self {
        // T173: `CODEX_STARTUP_TIMING=1` prints where the host graph spends its time (stderr).
        let timing = std::env::var_os("CODEX_STARTUP_TIMING").is_some();
        let row = |label: &str, started: std::time::Instant| {
            if timing {
                eprintln!(
                    "startup: {:>28} {:>6.1} ms",
                    label,
                    started.elapsed().as_secs_f64() * 1000.0
                );
            }
        };
        let mut graph = Self::new();
        let path_var = host.var("PATH").unwrap_or_default().to_string();
        let home = host.home.clone();
        let started = std::time::Instant::now();
        let env = EnvResolver::from_host(&host);
        row("EnvResolver", started);
        let started = std::time::Instant::now();
        let shell = ShellResolver::new(host.clone());
        row("ShellResolver", started);
        let started = std::time::Instant::now();
        let comp = CompResolver::from_host(&host);
        row("CompResolver", started);
        let started = std::time::Instant::now();
        let ctx = CtxResolver::from_host(&host);
        row("CtxResolver", started);
        let started = std::time::Instant::now();
        let switches = SwitchStore::for_host(&host);
        row("SwitchStore", started);
        let started = std::time::Instant::now();
        graph.membership = comp.membership().clone();
        row("membership clone", started);
        graph.home = Some(home.clone());
        graph.ctx_store = Some(ctx.store().clone());
        graph.switch_store = Some(switches.clone());
        graph.mount(Box::new(env));
        graph.mount(Box::new(FsResolver::new(home.clone())));
        let started = std::time::Instant::now();
        graph.mount(Box::new(
            BinResolver::from_path_var(&path_var)
                .with_profile_bins(crate::nix::profile_bins_for(
                    std::path::Path::new("/"),
                    &home,
                ))
                .with_switches(switches),
        ));
        row("BinResolver", started);
        graph.mount(Box::new(shell));
        graph.mount(Box::new(comp));
        graph.mount(Box::new(ctx));
        graph.mount(Box::new(crate::session::SessionResolver::from_env()));
        let started = std::time::Instant::now();
        let probe = crate::nix::NixProbe::from_host(&host);
        row("NixProbe", started);
        graph.mount(Box::new(crate::nix::SysResolver::from_probe(&probe)));
        let started = std::time::Instant::now();
        graph.mount(Box::new(crate::nix::ConfigViewResolver::new()));
        row("ConfigViewResolver", started);
        let started = std::time::Instant::now();
        for domain in KNOWN_DOMAINS {
            if !PROVIDED_DOMAINS.contains(&domain) {
                graph.mount_absent(domain);
            }
        }
        row("mount_absent loop", started);
        graph
    }

    /// The component membership index used to annotate member cells (`@component`,
    /// `@component_src`; §7.9).
    pub fn component_membership(&self) -> &MembershipIndex {
        &self.membership
    }

    /// The session store used by `ctx` and the relative-resolution helper (§7.10); `None` on an
    /// unmounted/empty graph.
    pub fn ctx_store(&self) -> Option<&SessionStore> {
        self.ctx_store.as_ref()
    }

    /// The derived switch store used by `bin.*` (§8.6); `None` on an empty graph.
    pub fn switch_store(&self) -> Option<&SwitchStore> {
        self.switch_store.as_ref()
    }

    /// Mount a domain with a provider; the domain name is the resolver's own. Replaces any
    /// previous mount of the same name.
    pub fn mount(&mut self, resolver: Box<dyn Resolver>) -> &mut Self {
        let mount = Mount::provider(resolver);
        self.mounts.insert(mount.domain().to_string(), mount);
        self
    }

    /// Mount a domain as absent (R1): it exists, resolves to an absent node, never errors.
    pub fn mount_absent(&mut self, domain: impl Into<String>) -> &mut Self {
        let mount = Mount::absent(domain);
        self.mounts.insert(mount.domain().to_string(), mount);
        self
    }

    /// The domains registered, sorted by name.
    pub fn domains(&self) -> impl Iterator<Item = &str> {
        self.mounts.keys().map(String::as_str)
    }

    /// The mount registered for `domain`, when there is one.
    pub fn mount_of(&self, domain: &str) -> Option<&Mount> {
        self.mounts.get(domain)
    }

    /// The current epoch.
    pub fn epoch(&self) -> Epoch {
        self.clock.current()
    }

    /// Advance the epoch (§9.2 rule 1: a counter, not a clock). Returns the new epoch.
    pub fn bump(&mut self) -> Epoch {
        self.clock.bump()
    }

    /// Resolve a cell path: the domain root selects the mount, the resolver does the work, and
    /// the graph stamps `@epoch`.
    ///
    /// A root that is not registered is [`CodexError::UnknownDomain`]. A registered domain
    /// with no provider resolves to the absent node (R1).
    pub fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let Some(mount) = self.mounts.get(&path.root) else {
            return Err(CodexError::UnknownDomain {
                domain: path.root.clone(),
            });
        };
        let mut cell = match mount.resolver() {
            Some(resolver) => resolver.resolve(path)?,
            None => absent_cell(path),
        };
        self.stamp(&mut cell);
        self.annotate_cell(&mut cell);
        Ok(cell)
    }

    /// Parse and resolve in one step: `env.PATH`, `fs.~`, `bin.sort`.
    pub fn resolve_str(&self, text: &str) -> Result<Cell, CodexError> {
        let path = codex_proto::parse_path(text)?;
        self.resolve(&path)
    }

    /// The children of a cell path in byte-lexicographic order; an absent domain and any
    /// non-container yield an empty list.
    pub fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let Some(mount) = self.mounts.get(&path.root) else {
            return Err(CodexError::UnknownDomain {
                domain: path.root.clone(),
            });
        };
        let Some(resolver) = mount.resolver() else {
            return Ok(Vec::new());
        };
        let mut cells = resolver.children(path)?;
        for cell in &mut cells {
            self.stamp(cell);
            self.annotate_cell(cell);
        }
        Ok(cells)
    }

    /// The skeleton facets plus the `wanted` facets of a cell, `@epoch` included.
    pub fn facets(&self, path: &CellPath, wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let Some(mount) = self.mounts.get(&path.root) else {
            return Err(CodexError::UnknownDomain {
                domain: path.root.clone(),
            });
        };
        let mut facets = match mount.resolver() {
            Some(resolver) => resolver.facets(path, wanted)?,
            None => absent_cell(path).facets,
        };
        let value = facets.value(Facet::Value).cloned();
        self.membership
            .apply_facets(path, value.as_ref(), &mut facets, self.home.as_deref());
        // R10: a facet a resolver did not compute reads null with a reason, never an error
        for &facet in wanted {
            if facets.get(facet).is_none() {
                facets.set_null(
                    facet,
                    codex_proto::NullReason::new(format!(
                        "@{} is not computed for `{path}`",
                        facet.name()
                    )),
                );
            }
        }
        facets.set(Facet::Epoch, DataValue::Int(self.epoch_int()));
        Ok(facets)
    }

    fn annotate_cell(&self, cell: &mut Cell) {
        self.membership.apply_cell(cell, self.home.as_deref());
    }

    fn epoch_int(&self) -> i64 {
        i64::try_from(self.clock.current().get()).unwrap_or(i64::MAX)
    }

    fn stamp(&self, cell: &mut Cell) {
        cell.set_facet(Facet::Epoch, DataValue::Int(self.epoch_int()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(text: &str) -> CellPath {
        text.parse().expect("path")
    }

    #[test]
    fn unknown_domain_is_an_error() {
        let graph = Graph::new();
        let err = graph.resolve(&path("widget.x")).expect_err("unknown");
        assert_eq!(err.code(), codex_proto::ErrorCode::UnknownDomain);
        assert_eq!(
            graph.children(&path("widget")).expect_err("unknown").code(),
            codex_proto::ErrorCode::UnknownDomain
        );
        assert_eq!(
            graph
                .facets(&path("widget"), &[Facet::Size])
                .expect_err("unknown")
                .code(),
            codex_proto::ErrorCode::UnknownDomain
        );
        assert_eq!(
            graph.resolve_str("widget").expect_err("unknown").code(),
            codex_proto::ErrorCode::UnknownDomain
        );
    }

    #[test]
    fn an_absent_domain_exists_and_reports_absence() {
        let mut graph = Graph::new();
        graph.mount_absent("pkg");
        for p in ["pkg", "pkg.brew", "pkg.brew.installed.eza"] {
            let cell = graph.resolve(&path(p)).expect("absent is not an error");
            assert_eq!(cell.kind, None, "{p}");
            assert_eq!(cell.value, DataValue::Null, "{p}");
            assert_eq!(
                cell.facet_value(Facet::Status),
                Some(&DataValue::Str("absent".into())),
                "{p}"
            );
            assert_eq!(
                cell.facet_value(Facet::ManagedBy),
                Some(&DataValue::Str("none".into())),
                "{p}"
            );
            assert!(cell.facets.is_null(Facet::Kind), "{p}");
            assert!(
                cell.facets
                    .null_why(Facet::Kind)
                    .is_some_and(|why| why.contains("no provider")),
                "{p}"
            );
        }
        assert!(graph.children(&path("pkg")).expect("children").is_empty());
        let facets = graph.facets(&path("pkg"), &[Facet::Size]).expect("facets");
        assert_eq!(
            facets.value(Facet::Status),
            Some(&DataValue::Str("absent".into()))
        );
        assert_eq!(facets.value(Facet::Epoch), Some(&DataValue::Int(0)));
    }

    #[test]
    fn provided_domains_resolve_and_the_epoch_is_stamped() {
        let mut graph = Graph::new();
        graph.mount(Box::new(EnvResolver::from_vars([(
            "PATH".to_string(),
            "/bin:/usr/bin".to_string(),
        )])));
        let cell = graph.resolve(&path("env.PATH")).expect("resolve");
        assert_eq!(cell.facet_value(Facet::Epoch), Some(&DataValue::Int(0)));
        assert_eq!(graph.epoch(), Epoch::ZERO);

        assert_eq!(graph.bump(), Epoch::new(1));
        let again = graph.resolve(&path("env.PATH")).expect("resolve");
        assert_eq!(again.facet_value(Facet::Epoch), Some(&DataValue::Int(1)));
        // A cell already returned is not mutated by a later bump.
        assert_eq!(cell.facet_value(Facet::Epoch), Some(&DataValue::Int(0)));

        let children = graph.children(&path("env")).expect("children");
        assert_eq!(children.len(), 1);
        assert_eq!(
            children[0].facet_value(Facet::Epoch),
            Some(&DataValue::Int(1))
        );
        let facets = graph
            .facets(&path("env.PATH"), &[Facet::Type])
            .expect("facets");
        assert_eq!(facets.value(Facet::Epoch), Some(&DataValue::Int(1)));
    }

    #[test]
    fn host_graph_mounts_sixteen_domains_six_with_providers() {
        let graph = Graph::host();
        let domains: Vec<&str> = graph.domains().collect();
        assert_eq!(domains.len(), KNOWN_DOMAINS.len());
        for domain in KNOWN_DOMAINS {
            let mount = graph.mount_of(domain).expect("registered");
            if PROVIDED_DOMAINS.contains(&domain) {
                assert!(mount.is_provided(), "{domain}");
            } else {
                assert!(mount.is_absent(), "{domain}");
            }
            if !PROVIDED_DOMAINS.contains(&domain) {
                let cell = graph.resolve(&path(domain)).expect("absent");
                assert_eq!(
                    cell.facets.value(Facet::Status),
                    Some(&DataValue::Str("absent".into()))
                );
                assert_eq!(cell.kind, None);
            }
        }
        assert!(graph.mount_of("widget").is_none());
    }

    #[test]
    fn parse_errors_surface_as_parse_codes() {
        let graph = Graph::host();
        let err = graph.resolve_str("env.").expect_err("bad path");
        assert_eq!(err.code(), codex_proto::ErrorCode::Parse);
    }
}
