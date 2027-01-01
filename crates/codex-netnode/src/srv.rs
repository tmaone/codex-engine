//! The `srv` registry — the node capability context (Plan 9 `/srv`; 2-R102 §3.2, §3.3; ORD-204 /
//! T208).
//!
//! Each entry names one service the node serves as a capability context and is the record
//! `{ name, endpoint, idl, grants, status }`. The **IDL** is a Varlink-shaped text document in our
//! format (the vendor syntax, our wire): an `interface srv.<name>`, its `type`s, `method`s with
//! in/out field lists and its `error`s — documenting the op-protocol ops (`protocol.rs`) that
//! serve the entry.
//!
//! One table, three surfaces:
//!
//! * the graph domain `srv` ([`SrvResolver`]): `codex get srv/models`, `codex get srv/models.idl`,
//!   `codex tree srv` — and the graph control filesystem's `srv/<name>` files (`codex-vfs`);
//! * the RPC ops `SRV_LIST` / `SRV_DESCRIBE` (`server.rs`), gated by the `srv.read` capability;
//! * the remote view `node.<alias>.srv.<name>` (`backend.rs`), the same ops over the transport.

use codex_graph::Resolver;
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, Facet, FacetMap, Segment, SegmentKind, Span,
};
use serde_json::{Value as JsonValue, json};

use crate::drisl::Value as DrValue;

/// One `srv` entry: the record `{ name, endpoint, idl, grants, status }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SrvEntry {
    /// The entry name (`codex get srv.<name>`).
    pub name: &'static str,
    /// Where the entry is served (`local:codexd/models`, `local:graph`, …).
    pub endpoint: &'static str,
    /// The Varlink-shaped IDL text of the service.
    pub idl: &'static str,
    /// The grant capabilities the entry's ops are covered by (the netnode gate's names).
    pub grants: &'static [&'static str],
    /// `live` (served by this build) or `placeholder` (registered, not served yet).
    pub status: &'static str,
}

/// The grant capability that covers reading the registry itself (`SRV_LIST`, `SRV_DESCRIBE`).
pub const SRV_READ: &str = "srv.read";

/// The IDL of `srv/cpu` — the compute plane: a leased PTY session on the node (ORD-207 / T211).
pub const CPU_IDL: &str = "\
# srv/cpu — the compute plane: a session on the node (ORD-207, 2-R102 §3.2: c9 `run`, back9 `fore`)
# A session is a leased job with a PTY: opened with argv, cwd, env and a lease; driven by input
# and poll; ended by close or by the lease expiry. It runs as the node's engine user inside the
# grant's roots (capability `cpu.run`), and its transcript lands as `jobs/<id>/result`.
interface srv.cpu

type Session (
  session: string,
  node: string,
  argv: []string,
  cwd: string,
  state: string,
  exit: int,
  expired: bool,
  lease_secs: int
)

method SessionOpen(argv: []string, cwd: string, env: string, lease: int) -> (session: string)
method SessionInput(session: string, data: string) -> (written: int)
method SessionPoll(session: string, all: bool) -> (output: string, done: bool)
method SessionClose(session: string) -> (transcript: string, exit: int)
method SessionList() -> (sessions: []Session)

error GrantDenied
error NotFound
";

/// The IDL of `srv/models` — the model plane (`MODEL_*` ops, §30.17).
pub const MODELS_IDL: &str = "\
# srv/models — the model plane (MODEL_CAPS, MODEL_INFER, MODEL_EMBED, MODEL_RERANK; §30.17)
interface srv.models

type Model (
  id: string,
  class: string
)

method ModelCaps() -> (models: []Model)
method ModelInfer(prompt: string, model: ?string, schema: ?string) -> (text: string)
method ModelEmbed(input: string) -> (vector: []float)
method ModelRerank(query: string, documents: []string) -> (scores: []float)

error Quota (reason: string)
error Grammar (reason: string)
";

/// The IDL of `srv/jobs` — the job plane (`JOB_*` ops, §20).
pub const JOBS_IDL: &str = "\
# srv/jobs — the job plane (JOB_START, JOB_STATUS, JOB_CANCEL; §20)
interface srv.jobs

type Job (
  id: string,
  state: string
)

method JobStart(script: string, args: []string) -> (id: string)
method JobStatus(id: string) -> (job: Job)
method JobCancel(id: string) -> (cancelled: bool)

error NoJob (id: string)
error Cancelled (id: string)
";

/// The IDL of `srv/graph` — the host graph (`GET`, `SET`, `TREE`, `STAT` with `domain: graph`).
pub const GRAPH_IDL: &str = "\
# srv/graph — the host graph (GET, SET, TREE, STAT with domain = \"graph\"; §7)
interface srv.graph

method Get(path: string) -> (value: any)
method Set(path: string, value: any) -> (ok: bool)
method Tree(prefix: string) -> (keys: []string)
method Stat(path: string) -> (exists: bool)

error GrantDenied (reason: string)
error NotFound (path: string)
";

/// The IDL of `srv/recall` — the memory plane (`codex recall`).
pub const RECALL_IDL: &str = "\
# srv/recall — the memory plane: the hindsight bank (codex recall)
interface srv.recall

type Hit (
  text: string,
  score: float,
  source: string
)

method Recall(query: string, limit: int, mode: string) -> (hits: []Hit)
";

/// The IDL of `srv/audit` — the audit chain (`codex audit`; §19.6).
pub const AUDIT_IDL: &str = "\
# srv/audit — the audit chain (codex audit --verify; §19.6)
interface srv.audit

type Record (
  seq: int,
  at: int,
  principal: string,
  capability: string,
  op: string,
  path: string,
  decision: string
)

method Audit(since: ?string, path: ?string, tail: int) -> (records: []Record)
method Verify() -> (ok: bool, broken: ?int)
";

/// The IDL of `srv/shares` — the share plane (`SHARE_GET`, `SHARE_PUT`, `ATTACH`; §37).
pub const SHARES_IDL: &str = "\
# srv/shares — the share plane (SHARE_GET, SHARE_PUT, ATTACH; §37)
interface srv.shares

type Share (
  name: string,
  roots: []string,
  read_only: bool
)

method ShareGet(name: string) -> (share: Share)
method SharePut(name: string, roots: []string, read_only: bool) -> (ok: bool)
method Attach(prefix: string, capability: string) -> (handle: string)

error GrantDenied (reason: string)
";

/// The registry: the entries in the order the order names them (`cpu` first).
pub const ENTRIES: [SrvEntry; 7] = [
    SrvEntry {
        name: "cpu",
        endpoint: "netnode:cpu",
        idl: CPU_IDL,
        grants: &["cpu.run"],
        status: "live",
    },
    SrvEntry {
        name: "models",
        endpoint: "local:codexd/models",
        idl: MODELS_IDL,
        grants: &[
            "models.caps",
            "models.infer",
            "models.embed",
            "models.rerank",
        ],
        status: "live",
    },
    SrvEntry {
        name: "jobs",
        endpoint: "local:codexd/job",
        idl: JOBS_IDL,
        grants: &["jobs.start", "jobs.status", "jobs.cancel"],
        status: "live",
    },
    SrvEntry {
        name: "graph",
        endpoint: "local:graph",
        idl: GRAPH_IDL,
        grants: &["graph.read", "graph.write"],
        status: "live",
    },
    SrvEntry {
        name: "recall",
        endpoint: "local:codexd/recall",
        idl: RECALL_IDL,
        grants: &["recall.read", "recall.write"],
        status: "live",
    },
    SrvEntry {
        name: "audit",
        endpoint: "local:codexd/audit",
        idl: AUDIT_IDL,
        grants: &["audit.read"],
        status: "live",
    },
    SrvEntry {
        name: "shares",
        endpoint: "local:netnode/share",
        idl: SHARES_IDL,
        grants: &["share.read", "share.write"],
        status: "live",
    },
];

/// Every entry, in registry order.
pub fn entries() -> &'static [SrvEntry] {
    &ENTRIES
}

/// The entry names, in registry order.
pub fn names() -> Vec<&'static str> {
    ENTRIES.iter().map(|entry| entry.name).collect()
}

/// One entry by name.
pub fn find(name: &str) -> Option<&'static SrvEntry> {
    ENTRIES.iter().find(|entry| entry.name == name)
}

/// The names a miss is answered with: names that start with or contain the query.
pub fn candidates(query: &str) -> Vec<String> {
    let lowered = query.to_ascii_lowercase();
    ENTRIES
        .iter()
        .filter(|entry| entry.name.contains(&lowered) || lowered.contains(entry.name))
        .map(|entry| entry.name.to_string())
        .collect()
}

/// The entry as JSON: `{ name, endpoint, idl, grants, status }` (keys sorted: `BTreeMap` order in
/// the `json!` literal below is `endpoint, grants, idl, name, status` — the record is read by key,
/// not by order).
pub fn entry_json(entry: &SrvEntry) -> JsonValue {
    json!({
        "name": entry.name,
        "endpoint": entry.endpoint,
        "idl": entry.idl,
        "grants": entry.grants,
        "status": entry.status,
    })
}

/// The entry as a DRISL value (the wire form of `SRV_LIST` / `SRV_DESCRIBE`).
pub fn entry_value(entry: &SrvEntry) -> DrValue {
    DrValue::from_json(&entry_json(entry))
}

/// The text `srv/<name>` reads (the control filesystem) and `codex srv describe <name>` prints:
/// the status header, the endpoint and the grants, then the IDL document.
pub fn describe_text(entry: &SrvEntry) -> String {
    format!(
        "srv/{} — {}\nendpoint: {}\ngrants: {}\n\n{}",
        entry.name,
        entry.status,
        entry.endpoint,
        entry.grants.join(", "),
        entry.idl
    )
}

// --- the graph domain `srv` ------------------------------------------------------------------

fn keys(path: &CellPath) -> Result<Vec<String>, CodexError> {
    let mut keys = Vec::new();
    for segment in &path.segments {
        match &segment.kind {
            SegmentKind::Key(key) => keys.push(key.clone()),
            _ => return Err(not_found(path, Vec::new())),
        }
    }
    Ok(keys)
}

fn not_found(path: &CellPath, candidates: Vec<String>) -> CodexError {
    CodexError::NotFound {
        path: path.to_string(),
        candidates,
    }
}

fn child_path(parent: &CellPath, name: &str) -> CellPath {
    let mut segments = parent.segments.clone();
    segments.push(Segment {
        kind: SegmentKind::Key(name.to_string()),
        optional: false,
        call: None,
        span: Span::zero(),
    });
    CellPath {
        root: parent.root.clone(),
        segments,
    }
}

fn with_desc(mut cell: Cell, desc: &str) -> Cell {
    cell.set_facet(Facet::Desc, DataValue::Str(desc.to_string()));
    cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
    cell
}

fn list_cell(path: &CellPath, names: Vec<String>, desc: &str) -> Cell {
    let cell = Cell::with_basic_facets(
        path.clone(),
        CellKind::Directory,
        DataValue::List(names.into_iter().map(DataValue::Str).collect()),
    );
    with_desc(cell, desc)
}

fn entry_cell(path: &CellPath, entry: &SrvEntry) -> Cell {
    let value = DataValue::from_json(entry_json(entry)).unwrap_or(DataValue::Null);
    let cell = Cell::with_basic_facets(path.clone(), CellKind::Configuration, value);
    with_desc(
        cell,
        &format!("srv/{} — {} ({})", entry.name, entry.status, entry.endpoint),
    )
}

fn field_cell(path: &CellPath, entry: &SrvEntry, field: &str) -> Option<Cell> {
    let (value, desc) = match field {
        "name" => (
            DataValue::Str(entry.name.to_string()),
            format!("the entry name: {}", entry.name),
        ),
        "endpoint" => (
            DataValue::Str(entry.endpoint.to_string()),
            format!("where srv/{} is served", entry.name),
        ),
        "grants" => (
            DataValue::List(
                entry
                    .grants
                    .iter()
                    .map(|grant| DataValue::Str((*grant).to_string()))
                    .collect(),
            ),
            format!("the grant capabilities that cover srv/{}", entry.name),
        ),
        "idl" => (
            DataValue::Str(entry.idl.to_string()),
            format!("the IDL document of srv/{}", entry.name),
        ),
        "status" => (
            DataValue::Str(entry.status.to_string()),
            format!("the state of srv/{}: live | placeholder", entry.name),
        ),
        _ => return None,
    };
    let cell = Cell::with_basic_facets(path.clone(), CellKind::Configuration, value);
    Some(with_desc(cell, &desc))
}

/// The fields of one entry, in listing order.
pub const FIELDS: [&str; 5] = ["endpoint", "grants", "idl", "name", "status"];

/// The `srv` graph domain resolver: `srv` (the entries), `srv.<name>` (the entry record),
/// `srv.<name>.<field>` (one field).
#[derive(Debug, Default, Clone, Copy)]
pub struct SrvResolver;

impl SrvResolver {
    /// A fresh `srv` resolver (the registry is static).
    pub fn new() -> Self {
        Self
    }
}

impl Resolver for SrvResolver {
    fn domain(&self) -> &'static str {
        "srv"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = keys(path)?;
        if keys.is_empty() {
            return Ok(list_cell(
                path,
                names().into_iter().map(str::to_string).collect(),
                "the srv registry — the node capability context (Plan 9 /srv, 2-R102 §3.2)",
            ));
        }
        let Some(entry) = find(&keys[0]) else {
            return Err(not_found(path, candidates(&keys[0])));
        };
        if keys.len() == 1 {
            return Ok(entry_cell(path, entry));
        }
        if keys.len() == 2
            && let Some(cell) = field_cell(path, entry, &keys[1])
        {
            return Ok(cell);
        }
        Err(not_found(
            path,
            FIELDS.iter().map(|field| (*field).to_string()).collect(),
        ))
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = keys(path)?;
        let mut out = Vec::new();
        match keys.as_slice() {
            [] => {
                for entry in entries() {
                    out.push(entry_cell(&child_path(path, entry.name), entry));
                }
            }
            [name] => {
                if let Some(entry) = find(name) {
                    for field in FIELDS {
                        if let Some(cell) = field_cell(&child_path(path, field), entry, field) {
                            out.push(cell);
                        }
                    }
                }
            }
            _ => {}
        }
        out.sort_by_key(|cell| cell.path.to_string());
        Ok(out)
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let cell = <Self as Resolver>::resolve(self, path)?;
        Ok(cell.facets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_has_the_seven_entries_with_a_varlink_shaped_idl_each() {
        assert_eq!(
            names(),
            [
                "cpu", "models", "jobs", "graph", "recall", "audit", "shares"
            ]
        );
        for entry in entries() {
            assert!(
                entry.idl.contains(&format!("interface srv.{}", entry.name)),
                "{}: the IDL names its interface",
                entry.name
            );
            assert!(
                entry.idl.contains("\nmethod "),
                "{}: the IDL lists its methods",
                entry.name
            );
            assert!(!entry.grants.is_empty(), "{}: grants", entry.name);
            assert!(
                entry.status == "live" || entry.status == "placeholder",
                "{}: status {}",
                entry.name,
                entry.status
            );
        }
        assert_eq!(find("cpu").expect("cpu").status, "live");
        assert!(
            find("cpu")
                .expect("cpu")
                .idl
                .contains("method SessionOpen(")
        );
        assert_eq!(find("cpu").expect("cpu").endpoint, "netnode:cpu");
        assert!(find("nope").is_none());
        assert_eq!(candidates("model"), ["models"]);
    }

    #[test]
    fn the_entry_record_is_the_five_fields_and_describe_carries_idl_and_status() {
        let entry = find("models").expect("models");
        let value = entry_json(entry);
        assert_eq!(value["name"], "models");
        assert_eq!(value["endpoint"], "local:codexd/models");
        assert_eq!(value["status"], "live");
        assert_eq!(value["grants"][0], "models.caps");
        assert!(value["idl"].as_str().expect("idl").contains("MODEL_INFER"));
        let text = describe_text(entry);
        assert!(text.starts_with("srv/models — live\nendpoint: local:codexd/models\n"));
        assert!(text.contains("interface srv.models"));
        let wire = entry_value(entry);
        assert_eq!(wire.to_json()["name"], "models");
    }

    #[test]
    fn the_srv_domain_resolves_the_registry_the_entry_and_its_fields() {
        let resolver = SrvResolver::new();
        assert_eq!(resolver.domain(), "srv");
        let root = codex_proto::parse_path("srv").expect("path");
        let cell = resolver.resolve(&root).expect("resolve srv");
        assert_eq!(cell.kind, Some(CellKind::Directory));
        let children = resolver.children(&root).expect("children");
        let names: Vec<String> = children
            .iter()
            .filter_map(|child| match &child.path.segments.last()?.kind {
                SegmentKind::Key(name) => Some(name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            names,
            [
                "audit", "cpu", "graph", "jobs", "models", "recall", "shares"
            ]
        );

        let models = codex_proto::parse_path("srv.models").expect("path");
        let cell = resolver.resolve(&models).expect("resolve srv.models");
        assert_eq!(cell.kind, Some(CellKind::Configuration));
        let value = cell.value.to_json();
        assert_eq!(value["status"], "live");
        assert!(
            value["idl"]
                .as_str()
                .expect("idl")
                .contains("interface srv.models")
        );

        let idl = codex_proto::parse_path("srv.models.idl").expect("path");
        let cell = resolver.resolve(&idl).expect("resolve srv.models.idl");
        assert!(cell.value.as_str().unwrap_or("").contains("MODEL_EMBED"));

        let fields: Vec<String> = resolver
            .children(&models)
            .expect("fields")
            .iter()
            .filter_map(|child| match &child.path.segments.last()?.kind {
                SegmentKind::Key(name) => Some(name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(fields, ["endpoint", "grants", "idl", "name", "status"]);

        let missing = codex_proto::parse_path("srv.nope").expect("path");
        let error = resolver.resolve(&missing).expect_err("missing entry");
        assert_eq!(error.code(), codex_proto::ErrorCode::NotFound);
    }
}
