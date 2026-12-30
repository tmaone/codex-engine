//! The signed capability catalog (§37.4): descriptors from the node's own domain table.
//!
//! Host kinds: docker/podman, launchd/systemd services, brew/apt/nix, argv-allowlisted exec, fs
//! roots, GPU. Codex kinds: graph read/write/query, recall, seed/cards, fn registry, jobs, model
//! inference, artifact/storage replica, builder. Network kinds: relay, storage replica,
//! coordinator. Plus the `config.*` capabilities the part-A node gate serves.

use serde_json::{Value as JsonValue, json};

use crate::drisl::{self, Value};
use crate::error::{NetError, Result};
use crate::identity::{NodeKey, verify_signature};

/// One capability descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Descriptor {
    /// The capability id (`config.read`, `host.exec`, `codex.jobs`, `network.relay`, …).
    pub id: String,
    /// `host`, `codex` or `network`.
    pub kind: String,
    /// The scope (`node`, `graph`, `store`, `argv`, …).
    pub scope: String,
    /// The constraints (`argv-allowlist`, `roots`, `no-remote-undo`, …).
    pub constraints: Vec<String>,
    /// `declared`, `available` or `unavailable`.
    pub state: String,
}

impl Descriptor {
    fn to_value(&self) -> Value {
        Value::map(vec![
            ("id", Value::text(self.id.clone())),
            ("kind", Value::text(self.kind.clone())),
            ("scope", Value::text(self.scope.clone())),
            (
                "constraints",
                Value::Array(
                    self.constraints
                        .iter()
                        .map(|c| Value::text(c.clone()))
                        .collect(),
                ),
            ),
            ("state", Value::text(self.state.clone())),
        ])
    }

    fn from_value(value: &Value) -> Result<Self> {
        let constraints = match value.get("constraints") {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect(),
            _ => Vec::new(),
        };
        Ok(Descriptor {
            id: value
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            kind: value
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            scope: value
                .get("scope")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            constraints,
            state: value
                .get("state")
                .and_then(Value::as_str)
                .unwrap_or("declared")
                .to_string(),
        })
    }

    /// The JSON shape.
    pub fn to_json(&self) -> JsonValue {
        json!({
            "id": self.id,
            "kind": self.kind,
            "scope": self.scope,
            "constraints": self.constraints,
            "state": self.state,
        })
    }
}

/// The descriptor table (the node's own domain table for part A: static, per kind).
pub fn descriptors() -> Vec<Descriptor> {
    let entry = |id: &str, kind: &str, scope: &str, constraints: &[&str]| Descriptor {
        id: id.to_string(),
        kind: kind.to_string(),
        scope: scope.to_string(),
        constraints: constraints.iter().map(|c| (*c).to_string()).collect(),
        state: "declared".to_string(),
    };
    vec![
        entry("config.read", "codex", "store", &["grant-scoped", "roots"]),
        entry(
            "config.write",
            "codex",
            "store",
            &["grant-scoped", "roots", "no-remote-undo"],
        ),
        entry(
            "host.docker",
            "host",
            "node",
            &["container-runtime", "write-gate"],
        ),
        entry("host.services", "host", "node", &["launchd", "systemd"]),
        entry("host.pkg", "host", "node", &["brew", "apt", "nix"]),
        entry("host.exec", "host", "argv", &["argv-allowlist"]),
        entry("host.fs", "host", "roots", &["roots"]),
        entry("host.gpu", "host", "node", &["metal", "cuda"]),
        entry("codex.graph.read", "codex", "graph", &["prefix"]),
        entry(
            "codex.graph.write",
            "codex",
            "graph",
            &["prefix", "undo-class"],
        ),
        entry("codex.graph.query", "codex", "graph", &["prefix"]),
        entry("codex.recall", "codex", "graph", &["prefix"]),
        entry("codex.seed", "codex", "graph", &["prefix"]),
        entry("codex.fn", "codex", "node", &["registry"]),
        entry("codex.jobs", "codex", "node", &["job-start", "cancel"]),
        entry("codex.model.infer", "codex", "node", &["model", "part-b"]),
        entry(
            "codex.storage.replica",
            "codex",
            "node",
            &["share", "part-b"],
        ),
        entry("codex.builder", "codex", "node", &["share", "part-b"]),
        entry("network.relay", "network", "node", &["relay"]),
        entry("network.storage", "network", "node", &["replica"]),
        entry("network.coordinator", "network", "node", &["roster-sign"]),
    ]
}

/// The signed catalog of a node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    /// The node id.
    pub node: String,
    /// The network id.
    pub network: String,
    /// The descriptors.
    pub descriptors: Vec<Descriptor>,
    /// The CID of the descriptor table (the digest carried in `HELLO`).
    pub digest: String,
    /// The node's signature over the DRISL body.
    pub signature: Vec<u8>,
}

impl Catalog {
    /// Build and sign this node's catalog.
    pub fn build(key: &NodeKey, network: &str) -> Self {
        let descriptors = descriptors();
        let node_id = key.node_id();
        let body = body_value(&node_id, network, &descriptors);
        let digest = drisl::cid(&body);
        let signature = key.sign(&drisl::encode(&body)).to_vec();
        Self {
            node: key.node_id(),
            network: network.to_string(),
            descriptors,
            digest,
            signature,
        }
    }

    /// Verify the catalog's signature against its node id.
    pub fn verify(&self) -> Result<()> {
        let body = body_value(&self.node, &self.network, &self.descriptors);
        let expected = drisl::cid(&body);
        if expected != self.digest {
            return Err(NetError::Identity(
                "catalog digest does not match the descriptors".to_string(),
            ));
        }
        verify_signature(&self.node, &drisl::encode(&body), &self.signature)
    }

    /// The DRISL value.
    pub fn to_value(&self) -> Value {
        Value::map(vec![
            ("node", Value::text(self.node.clone())),
            ("network", Value::text(self.network.clone())),
            (
                "descriptors",
                Value::Array(self.descriptors.iter().map(Descriptor::to_value).collect()),
            ),
            ("digest", Value::text(self.digest.clone())),
            ("signature", Value::Bytes(self.signature.clone())),
        ])
    }

    /// Parse and verify from DRISL.
    pub fn from_value(value: &Value) -> Result<Self> {
        let descriptors = match value.get("descriptors") {
            Some(Value::Array(items)) => items
                .iter()
                .map(Descriptor::from_value)
                .collect::<Result<Vec<_>>>()?,
            _ => Vec::new(),
        };
        let catalog = Catalog {
            node: value
                .get("node")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            network: value
                .get("network")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            descriptors,
            digest: value
                .get("digest")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            signature: value
                .get("signature")
                .and_then(Value::as_bytes)
                .unwrap_or(&[])
                .to_vec(),
        };
        catalog.verify()?;
        Ok(catalog)
    }

    /// The JSON shape.
    pub fn to_json(&self) -> JsonValue {
        json!({
            "node": self.node,
            "network": self.network,
            "digest": self.digest,
            "descriptors": self.descriptors.iter().map(Descriptor::to_json).collect::<Vec<_>>(),
        })
    }
}

fn body_value(node: &str, network: &str, descriptors: &[Descriptor]) -> Value {
    Value::map(vec![
        ("node", Value::text(node.to_string())),
        ("network", Value::text(network.to_string())),
        (
            "descriptors",
            Value::Array(descriptors.iter().map(Descriptor::to_value).collect()),
        ),
    ])
}
